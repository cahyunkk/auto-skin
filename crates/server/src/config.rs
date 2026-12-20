//! Konfigurasi server dari environment (.env).

use anyhow::Result;

/// Konfigurasi server. API key TIDAK PERNAH muncul di log/respons
/// (Debug ditulis manual dengan redaction).
#[derive(Clone)]
pub struct Config {
    pub openai_api_key: Option<String>,
    pub openai_model: String,
    pub allowed_origins: Vec<String>,
    pub port: u16,
    pub trust_proxy: bool,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field(
                "openai_api_key",
                &self.openai_api_key.as_ref().map(|_| "<redacted>"),
            )
            .field("openai_model", &self.openai_model)
            .field("allowed_origins", &self.allowed_origins)
            .field("port", &self.port)
            .field("trust_proxy", &self.trust_proxy)
            .finish()
    }
}

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
        .unwrap_or(false)
}

impl Config {
    /// Baca konfigurasi dari environment (memuat .env bila ada).
    pub fn from_env() -> Result<Self> {
        // dotenvy: abaikan bila .env tidak ada.
        let _ = dotenvy::dotenv();

        let key = std::env::var("OPENAI_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let model = std::env::var("OPENAI_MODEL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "gpt-4o-mini".to_string());

        let allowed_origins = std::env::var("ALLOWED_ORIGIN")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let port = std::env::var("PORT")
            .ok()
            .and_then(|s| s.trim().parse::<u16>().ok())
            .unwrap_or(8080);

        let trust_proxy = env_flag("TRUST_PROXY");

        Ok(Self {
            openai_api_key: key,
            openai_model: model,
            allowed_origins,
            port,
            trust_proxy,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_tidak_membocorkan_api_key() {
        let c = Config {
            openai_api_key: Some("sk-rahasia".to_string()),
            openai_model: "m".to_string(),
            allowed_origins: vec![],
            port: 1,
            trust_proxy: false,
        };
        let s = format!("{c:?}");
        assert!(!s.contains("sk-rahasia"));
        assert!(s.contains("<redacted>"));
    }
}
