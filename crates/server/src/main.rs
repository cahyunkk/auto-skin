//! Server SkinLab AI 3D Layer.
//!
//! Satu binary melayani: API generate (OpenAI), health check, dan
//! folder `web/` (frontend + WASM).

#![forbid(unsafe_code)]

mod config;
mod openai;
mod ratelimit;

use anyhow::{Context, Result};
use axum::extract::{ConnectInfo, DefaultBodyLimit, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine as _;
use openai::{GenParams, OpenAiClient, OpenAiError};
use ratelimit::RateLimiter;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

/// Batas body total (6 MB) dan batas gambar terdekod (4 MB).
const BODY_LIMIT: usize = 6 * 1024 * 1024;
const IMAGE_LIMIT: usize = 4 * 1024 * 1024;
/// Batas panjang deskripsi.
const MAX_DESCRIPTION: usize = 500;

#[derive(Clone)]
struct AppState {
    openai: Option<OpenAiClient>,
    limiter: Arc<RateLimiter>,
    trust_proxy: bool,
}

// ---------------------------------------------------------------------------
// Request / response
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct GenerateRequest {
    #[serde(default)]
    description: String,
    #[serde(default)]
    image_base64: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    previous_recipe: Option<skin_core::Recipe>,
    #[serde(default)]
    variations: Option<u8>,
}

#[derive(Debug, Serialize)]
struct GenerateResponse {
    recipe: skin_core::Recipe,
    variations: Vec<skin_core::Recipe>,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

/// Error API dengan pesan aman berbahasa Indonesia.
enum ApiError {
    BadRequest(String),
    RateLimited,
    NotConfigured,
    Ai(OpenAiError),
}

impl From<OpenAiError> for ApiError {
    fn from(e: OpenAiError) -> Self {
        ApiError::Ai(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, msg) = match &self {
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, m.clone()),
            ApiError::RateLimited => (
                StatusCode::TOO_MANY_REQUESTS,
                "Terlalu banyak permintaan dari IP Anda. Coba lagi dalam satu jam.".to_string(),
            ),
            ApiError::NotConfigured => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Fitur AI belum dikonfigurasi di server (OPENAI_API_KEY kosong).".to_string(),
            ),
            ApiError::Ai(e) => {
                tracing::error!(error = %e, "generate gagal");
                (StatusCode::BAD_GATEWAY, e.user_message().to_string())
            }
        };
        (status, Json(ErrorBody { error: msg })).into_response()
    }
}

// ---------------------------------------------------------------------------
// Util gambar
// ---------------------------------------------------------------------------

/// Validasi & normalisasi gambar base64 -> data URL JPEG/PNG.
/// Hanya menerima JPEG/PNG (dicek lewat magic bytes), maks4 MB.
fn prepare_image(raw: &str) -> Result<String, String> {
    let (declared_mime, payload) = match raw.strip_prefix("data:") {
        Some(rest) => {
            let (head, data) = rest
                .split_once(',')
                .ok_or_else(|| "Format gambar tidak valid.".to_string())?;
            let mime = head.split(';').next().unwrap_or("").to_string();
            if mime != "image/jpeg" && mime != "image/png" {
                return Err("Gambar harus berformat JPEG atau PNG.".to_string());
            }
            (Some(mime), data.to_string())
        }
        None => (None, raw.to_string()),
    };

    let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(cleaned.as_bytes())
        .map_err(|_| "Gambar bukan base64 yang valid.".to_string())?;

    if bytes.len() > IMAGE_LIMIT {
        return Err(format!(
            "Gambar terlalu besar (maks {} MB setelah decode).",
            IMAGE_LIMIT / (1024 * 1024)
        ));
    }

    let detected = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else {
        return Err("Format gambar harus JPEG atau PNG.".to_string());
    };

    if let Some(m) = declared_mime {
        if m != detected {
            return Err("Tipe gambar (MIME) tidak cocok dengan isinya.".to_string());
        }
    }

    Ok(format!(
        "data:{detected};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}

/// IP klien: X-Forwarded-For hanya dipercaya bila TRUST_PROXY=true.
fn client_ip(addr: SocketAddr, headers: &HeaderMap, trust_proxy: bool) -> IpAddr {
    if trust_proxy {
        if let Some(v) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = v.split(',').next() {
                if let Ok(ip) = first.trim().parse::<IpAddr>() {
                    return ip;
                }
            }
        }
    }
    addr.ip()
}

// ---------------------------------------------------------------------------
// Handler
// ---------------------------------------------------------------------------

async fn healthz() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn generate(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<GenerateRequest>,
) -> Result<Json<GenerateResponse>, ApiError> {
    // 1. Validasi input.
    if req.description.chars().count() > MAX_DESCRIPTION {
        return Err(ApiError::BadRequest(format!(
            "Deskripsi maksimal {MAX_DESCRIPTION} karakter."
        )));
    }
    if req.description.trim().is_empty() && req.image_base64.is_none() {
        return Err(ApiError::BadRequest(
            "Isi deskripsi atau unggah gambar referensi.".to_string(),
        ));
    }

    let image_data_url = match &req.image_base64 {
        Some(raw) if !raw.trim().is_empty() => {
            Some(prepare_image(raw).map_err(ApiError::BadRequest)?)
        }
        _ => None,
    };

    let model_kind = match req.model.as_deref() {
        Some("slim") => "slim",
        _ => "classic",
    };

    let n_variations = req.variations.map(|v| v.clamp(1, 4)).unwrap_or(0);

    // 2. Rate limit per IP.
    let ip = client_ip(addr, &headers, state.trust_proxy);
    if !state.limiter.allow(ip) {
        tracing::warn!(%ip, "rate limit tercapai");
        return Err(ApiError::RateLimited);
    }

    // 3. Klien OpenAI.
    let client = state.openai.as_ref().ok_or(ApiError::NotConfigured)?;

    // 4. Susun parameter utama + variasi, jalankan paralel.
    let description = req.description.as_str();
    let previous = req.previous_recipe.as_ref();

    let mut params_list = Vec::with_capacity(n_variations as usize + 1);
    params_list.push(GenParams {
        description,
        model_kind,
        previous,
        image_data_url: image_data_url.clone(),
        variation: None,
    });
    for k in 1..=n_variations {
        params_list.push(GenParams {
            description,
            model_kind,
            previous,
            image_data_url: image_data_url.clone(),
            variation: Some((k, n_variations)),
        });
    }

    let futures_vec: Vec<_> = params_list.iter().map(|p| client.generate(p)).collect();
    let results = futures::future::join_all(futures_vec).await;

    let mut iter = results.into_iter();
    let recipe = iter.next().unwrap_or(Err(OpenAiError::Parse))?;
    let variations: Vec<skin_core::Recipe> = iter.filter_map(|r| r.ok()).collect();

    Ok(Json(GenerateResponse { recipe, variations }))
}

// ---------------------------------------------------------------------------
// CORS
// ---------------------------------------------------------------------------

fn build_cors(origins: &[String]) -> CorsLayer {
    let mut values: Vec<HeaderValue> = Vec::new();
    for o in origins {
        match o.parse::<HeaderValue>() {
            Ok(v) => values.push(v),
            Err(_) => tracing::warn!(origin = %o, "ALLOWED_ORIGIN tidak valid, diabaikan"),
        }
    }
    let mut layer = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE]);
    if !values.is_empty() {
        // CORS hanya untuk daftar ALLOWED_ORIGIN.
        layer = layer.allow_origin(values);
    }
    layer
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

async fn shutdown_signal() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info")),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cfg = config::Config::from_env()?;
    tracing::info!(?cfg, "konfigurasi dimuat");

    if cfg.openai_api_key.is_none() {
        tracing::warn!("OPENAI_API_KEY kosong: /api/generate akan membalas503");
    }
    if !std::path::Path::new("web/index.html").exists() {
        tracing::warn!("web/index.html tidak ditemukan; jalankan wasm-pack build dulu");
    }

    let openai = OpenAiClient::new(&cfg);
    let state = AppState {
        openai,
        limiter: Arc::new(RateLimiter::new()),
        trust_proxy: cfg.trust_proxy,
    };

    let cors = build_cors(&cfg.allowed_origins);

    let api = Router::new()
        .route("/healthz", get(healthz))
        .route(
            "/api/generate",
            post(generate)
                .layer(DefaultBodyLimit::max(BODY_LIMIT))
                .layer(RequestBodyLimitLayer::new(BODY_LIMIT)),
        )
        .with_state(state);

    let app = Router::new()
        .merge(api)
        // Satu binary melayani frontend statis + WASM dari folder web/.
        .fallback_service(ServeDir::new("web").append_index_html_on_directories(true))
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("gagal bind {addr}"))?;
    tracing::info!(%addr, "server SkinLab berjalan");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("server berhenti dengan error")?;

    Ok(())
}
