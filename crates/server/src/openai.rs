//! Klien OpenAI: menyusun resep JSON dari deskripsi dan/atau gambar referensi.

use crate::config::Config;
use serde::{Deserialize, Serialize};
use skin_core::{sanitize, Recipe};
use std::time::Duration;

/// URL endpoint chat completions.
const ENDPOINT: &str = "https://api.openai.com/v1/chat/completions";
/// Timeout permintaan ke OpenAI.
const TIMEOUT: Duration = Duration::from_secs(60);

/// System prompt lengkap (skema + aturan + contoh).
pub const SYSTEM_PROMPT: &str = r##"Kamu perancang skin Minecraft Java Edition 64x64 yang ahli memakai LAYER LUAR (overlay). Ubah deskripsi dan/atau gambar referensi menjadi RESEP JSON sesuai skema. Jawab HANYA satu objek JSON valid, tanpa teks lain, tanpa markdown.

SKEMA JSON (semua field boleh ada, enum yang tidak dikenal diabaikan):
{
  "model": "classic" | "slim",
  "mode": "gradient" | "split" | "camo" | "outfit" | "pixel_art",
  "palette": ["#RRGGBB", ...],
  "skin_tone": "#RRGGBB",
  "gradient": { "stops": ["#RRGGBB", ...] },
  "split": { "side": "left" | "right", "base_color": "#RRGGBB", "glitch": 0-100, "zigzag": 1-3, "scatter": 0-100 },
  "outfit": { "top": "#RRGGBB", "bottom": "#RRGGBB", "shoes": "#RRGGBB", "pattern": "none" | "stripes" | "checker" | "dots" },
  "face": { "eyes": "square_1x2" | "square_2x2" | "line" | "sharp" | "sad" | "hollow", "eye_color": "#RRGGBB", "mouth": "none" | "line" | "smile" | "teeth", "mouth_color": "#RRGGBB" },
  "hair": { "style": "none" | "short" | "long" | "spiky" | "slicked" | "mohawk" | "bun", "color": "#RRGGBB", "on_overlay": true },
  "facial_hair": { "style": "none" | "stubble" | "mustache" | "beard" | "goatee", "color": "#RRGGBB" },
  "accessory": "none" | "glasses" | "sunglasses" | "hat" | "cap" | "headband" | "scarf" | "mask",
  "overlay": {
    "enabled": true,
    "alpha": 0-255,
    "parts": { "head": true, "jacket": true, "sleeve_left": true, "sleeve_right": true, "pants_left": false, "pants_right": false },
    "style": "none" | "jacket" | "hoodie" | "cloak" | "armor" | "shirt_layers" | "skirt" | "custom",
    "color": "#RRGGBB",
    "accent": "#RRGGBB"
  },
  "back_style": "follow_pattern" | "plain" | "mirror_front",
  "shading": { "enabled": true, "strength": 0-100 },
  "pixels": {
    "palette": ["#RRGGBB", ... maks 12, indeks 0 = transparan],
    "base": { "head_front": 8x8, "head_back": 8x8, "head_top": 8x8, "head_left": 8x8, "head_right": 8x8, "body_front": 8 kolom x 12 baris, "body_back": 8x12, "arm_front": 4x12, "arm_back": 4x12, "arm_side": 4x12, "leg_front": 4x12, "leg_back": 4x12, "leg_side": 4x12 },
    "overlay": { kunci sama dengan base }
  },
  "seed": integer,
  "alasan": "penjelasan 1-2 kalimat bahasa Indonesia"
}
Tiap sel grid pixels = integer indeks palet. Grid yang tidak diisi dibuat otomatis dari mode dasar. Ukuran grid harus PERSIS: baris = tinggi, kolom = lebar.

ATURAN LAYER
- Layer dasar = tubuh polos (kulit, baju dasar). Layer luar = yang menempel di atas: rambut, topi, helm, jaket, hoodie, lengan baju tambahan, celana tambahan, jenggot/kumis, kacamata, syal, armor.
- Rambut, topi, kacamata, jenggot SELALU di layer luar kepala (hair.on_overlay=true, overlay.parts.head=true).
- Pakai layer luar untuk efek ketebalan: jaket/hoodie di body overlay, lengan baju di sleeve overlay, celana tambahan di pants overlay.
- Piksel yang tidak boleh tertutup (wajah: mata dan mulut) harus transparan di layer luar, kecuali accessory 'mask'.
- Warna layer luar sedikit berbeda dari dasar (lebih gelap atau terang) agar efek 3D terlihat.
- overlay.parts mengontrol per bagian: head (rambut/topi/kacamata), jacket (badan), sleeve_left/sleeve_right (lengan), pants_left/pants_right (kaki).
- Jika memakai 'pixels', gambar overlay di pixels.overlay dan dasar di pixels.base.

PANDUAN DESAIN
- Mode: gradasi halus -> 'gradient'; dua sisi/glitch -> 'split'; bercak -> 'camo'; karakter berpakaian -> 'outfit'; detail wajah dan rambut -> 'pixel_art'.
- Gradient stops urut dari ATAS (kepala) ke BAWAH (kaki).
- Warna harus kontras dan enak dilihat. Mata harus jelas di atas warna kepala. Gunakan 1 warna aksen.
- Wajah 8x8: mata biasanya baris ke-4 dan ke-5, hidung 1 piksel bayangan baris ke-5, mulut baris ke-6 atau ke-7, simetris kecuali ada alasan.
- Jika ada GAMBAR referensi: ambil warna dominan dan struktur besar (garis rambut, warna rambut, jenggot, kacamata, jaket), abaikan detail yang tidak muat di 64 piksel. Render 3D miring boleh dibaca; abaikan latar. Jangan mencoba mengenali identitas orang; deskripsikan hanya penampilan visual (warna, gaya, pakaian).
- Jika gambar hanya satu sisi, tebak sisi lain dengan back_style yang masuk akal.
- Jika ada RESEP SEBELUMNYA + PERINTAH UBAH: ubah HANYA yang diminta, pertahankan sisanya termasuk seed.
- Jika permintaan tidak terkait skin atau tidak pantas, kembalikan resep netral sederhana dan jelaskan di 'alasan'.
- Grid pixels: ukuran harus PERSIS sesuai skema; jika ragu, isi 0 (transparan).
- Nilai 'alasan' selalu dalam bahasa Indonesia,1-2 kalimat.

CONTOH 1
Input: 'ninja ungu dengan syal merah, mata tajam'
Output: {"model":"classic","mode":"outfit","palette":["#2B1B4A","#6B3FA0","#D7263D","#111111"],"skin_tone":"#E0AC69","gradient":{"stops":["#6B3FA0","#2B1B4A"]},"split":{"side":"left","base_color":"#F2F2F2","glitch":0,"zigzag":1,"scatter":0},"outfit":{"top":"#6B3FA0","bottom":"#2B1B4A","shoes":"#111111","pattern":"none"},"face":{"eyes":"sharp","eye_color":"#FFFFFF","mouth":"none","mouth_color":"#111111"},"hair":{"style":"none","color":"#111111","on_overlay":true},"facial_hair":{"style":"none","color":"#111111"},"accessory":"scarf","overlay":{"enabled":true,"alpha":255,"parts":{"head":true,"jacket":true,"sleeve_left":true,"sleeve_right":true,"pants_left":false,"pants_right":false},"style":"jacket","color":"#5A3390","accent":"#D7263D"},"back_style":"follow_pattern","shading":{"enabled":true,"strength":40},"seed":1207,"alasan":"Ungu gelap untuk kesan ninja, syal merah dan jaket tipis di layer luar supaya terlihat bervolume, mata putih tajam untuk kontras."}

CONTOH 2
Input: 'cowok rambut hitam pendek jenggot tipis, jaket kulit hitam, kaos putih'
Output: {"model":"classic","mode":"outfit","palette":["#F2F2F2","#1C1C1C","#1A1A1A","#C9A66B"],"skin_tone":"#D9A76C","gradient":{"stops":["#F2F2F2","#1C1C1C"]},"split":{"side":"left","base_color":"#F2F2F2","glitch":0,"zigzag":1,"scatter":0},"outfit":{"top":"#F2F2F2","bottom":"#2B2B3A","shoes":"#16161D","pattern":"none"},"face":{"eyes":"square_2x2","eye_color":"#1B1B1B","mouth":"line","mouth_color":"#8A4B38"},"hair":{"style":"short","color":"#1A1A1A","on_overlay":true},"facial_hair":{"style":"stubble","color":"#1A1A1A"},"accessory":"none","overlay":{"enabled":true,"alpha":255,"parts":{"head":true,"jacket":true,"sleeve_left":true,"sleeve_right":true,"pants_left":false,"pants_right":false},"style":"jacket","color":"#1C1C1C","accent":"#2E2E2E"},"back_style":"follow_pattern","shading":{"enabled":true,"strength":40},"seed":4821,"alasan":"Layer dasar memakai kaos putih (outfit.top), layer luar berisi rambut pendek hitam, jenggot tipis, dan jaket kulit hitam (overlay.style=jacket, parts.jacket dan sleeve kiri-kanan true) supaya terlihat berlapis dan bervolume."}

CONTOH 3 (revisi)
Input: RESEP SEBELUMNYA = {"model":"classic","mode":"outfit","palette":["#2B1B4A","#6B3FA0","#D7263D","#111111"],"skin_tone":"#E0AC69","gradient":{"stops":["#6B3FA0","#2B1B4A"]},"split":{"side":"left","base_color":"#F2F2F2","glitch":0,"zigzag":1,"scatter":0},"outfit":{"top":"#6B3FA0","bottom":"#2B1B4A","shoes":"#111111","pattern":"none"},"face":{"eyes":"sharp","eye_color":"#FFFFFF","mouth":"none","mouth_color":"#111111"},"hair":{"style":"none","color":"#111111","on_overlay":true},"facial_hair":{"style":"none","color":"#111111"},"accessory":"scarf","overlay":{"enabled":true,"alpha":255,"parts":{"head":true,"jacket":true,"sleeve_left":true,"sleeve_right":true,"pants_left":false,"pants_right":false},"style":"jacket","color":"#5A3390","accent":"#D7263D"},"back_style":"follow_pattern","shading":{"enabled":true,"strength":40},"seed":1207,"alasan":"Ungu gelap untuk kesan ninja, syal merah dan jaket tipis di layer luar supaya terlihat bervolume, mata putih tajam untuk kontras."}
PERINTAH UBAH: 'ganti syalnya jadi biru dan tambah kacamata'
Output: {"model":"classic","mode":"outfit","palette":["#2B1B4A","#6B3FA0","#D7263D","#111111"],"skin_tone":"#E0AC69","gradient":{"stops":["#6B3FA0","#2B1B4A"]},"split":{"side":"left","base_color":"#F2F2F2","glitch":0,"zigzag":1,"scatter":0},"outfit":{"top":"#6B3FA0","bottom":"#2B1B4A","shoes":"#111111","pattern":"none"},"face":{"eyes":"sharp","eye_color":"#FFFFFF","mouth":"none","mouth_color":"#111111"},"hair":{"style":"none","color":"#111111","on_overlay":true},"facial_hair":{"style":"none","color":"#111111"},"accessory":"glasses","overlay":{"enabled":true,"alpha":255,"parts":{"head":true,"jacket":true,"sleeve_left":true,"sleeve_right":true,"pants_left":false,"pants_right":false},"style":"jacket","color":"#5A3390","accent":"#2E86DE"},"back_style":"follow_pattern","shading":{"enabled":true,"strength":40},"seed":1207,"alasan":"Hanya dua perubahan: warna aksen syal diganti biru #2E86DE dan accessory diganti glasses; seed, warna lain, dan seluruh bagian resep dipertahankan."}
"##;

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum OpenAiError {
    Network(String),
    Status(u16),
    Parse,
    NoKey,
}

impl std::fmt::Display for OpenAiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenAiError::Network(msg) => write!(f, "jaringan: {msg}"),
            OpenAiError::Status(code) => write!(f, "status HTTP {code}"),
            OpenAiError::Parse => f.write_str("respons bukan JSON resep yang valid"),
            OpenAiError::NoKey => f.write_str("API key belum diatur"),
        }
    }
}

impl std::error::Error for OpenAiError {}

impl OpenAiError {
    /// Pesan aman untuk klien (tidak membocorkan detail mentah OpenAI).
    pub fn user_message(&self) -> &'static str {
        match self {
            OpenAiError::NoKey => {
                "Fitur AI belum dikonfigurasi di server (OPENAI_API_KEY kosong). \
                 Hubungi pengelola layanan."
            }
            OpenAiError::Status(429) => {
                "Layanan AI sedang membatasi permintaan (rate limit). Coba lagi beberapa menit lagi."
            }
            OpenAiError::Status(401) | OpenAiError::Status(403) => {
                "Kredensial layanan AI tidak valid. Hubungi pengelola layanan."
            }
            OpenAiError::Status(_) | OpenAiError::Network(_) => {
                "Gagal menghubungi layanan AI. Coba lagi sebentar lagi."
            }
            OpenAiError::Parse => {
                "Layanan AI mengembalikan hasil yang tidak bisa dibaca. Coba lagi dengan \
                 deskripsi yang sedikit berbeda."
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Protokol JSON chat completions
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    response_format: ResponseFormat,
    temperature: f32,
}

#[derive(Serialize)]
struct ResponseFormat {
    #[serde(rename = "type")]
    kind: &'static str,
}

#[derive(Serialize)]
#[serde(untagged)]
enum ChatMessage {
    System {
        role: &'static str,
        content: String,
    },
    User {
        role: &'static str,
        content: Vec<ContentPart>,
    },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ContentPart {
    Text { text: String },
    ImageUrl { image_url: ImageUrl },
}

#[derive(Serialize)]
struct ImageUrl {
    url: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Deserialize)]
struct ChoiceMessage {
    content: Option<String>,
}

// ---------------------------------------------------------------------------
// Parameter generasi
// ---------------------------------------------------------------------------

/// Parameter satu kali generate.
pub struct GenParams<'a> {
    /// Deskripsi permintaan user (maks 500 karakter, divalidasi caller).
    pub description: &'a str,
    /// "classic" | "slim".
    pub model_kind: &'a str,
    /// Resep sebelumnya (mode revisi, temperature lebih rendah).
    pub previous: Option<&'a Recipe>,
    /// Gambar referensi sebagai data URL (data:image/...;base64,...).
    pub image_data_url: Option<String>,
    /// Variasi ke-N dari total M (None = bukan variasi).
    pub variation: Option<(u8, u8)>,
}

fn build_user_text(p: &GenParams<'_>) -> String {
    let mut t = String::new();
    t.push_str(p.description);
    t.push('\n');
    if let Some(prev) = p.previous {
        let json = serde_json::to_string(prev).unwrap_or_else(|_| "{}".to_string());
        t.push_str("RESEP SEBELUMNYA:\n");
        t.push_str(&json);
        t.push_str("\nPERINTAH UBAH: ");
        t.push_str(p.description);
        t.push('\n');
    }
    t.push_str("Model lengan: ");
    t.push_str(p.model_kind);
    t.push('\n');
    if let Some((k, n)) = p.variation {
        t.push_str(&format!(
            "Ini VARIASI nomor {k} dari {n}: buat variasi visual yang berbeda dari \
             variasi lain tetapi tetap sesuai deskripsi.\n"
        ));
    }
    t
}

/// Buang pembungkus ```json ... ``` bila model tetap mengirimnya.
fn strip_fences(s: &str) -> &str {
    let t = s.trim();
    let t = if let Some(rest) = t.strip_prefix("```") {
        let rest = rest.strip_prefix("json").unwrap_or(rest);
        let rest = rest.trim_start_matches('\n');
        match rest.rfind("```") {
            Some(end) => rest[..end].trim(),
            None => rest.trim(),
        }
    } else {
        t
    };
    t
}

// ---------------------------------------------------------------------------
// Klien
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct OpenAiClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
}

impl std::fmt::Debug for OpenAiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAiClient")
            .field("api_key", &"<redacted>")
            .field("model", &self.model)
            .finish()
    }
}

impl OpenAiClient {
    /// Buat klien; `None` bila API key belum diatur.
    pub fn new(cfg: &Config) -> Option<Self> {
        let api_key = cfg.openai_api_key.clone()?;
        if api_key.is_empty() {
            return None;
        }
        let http = reqwest::Client::builder()
            .user_agent("skinlab-ai/0.1")
            .build()
            .ok()?;
        Some(Self {
            http,
            api_key,
            model: cfg.openai_model.clone(),
        })
    }

    /// Susun resep dari deskripsi/gambar. Retry1x pada jaringan/5xx,
    /// ulangi sekali bila JSON tidak valid.
    pub async fn generate(&self, p: &GenParams<'_>) -> Result<Recipe, OpenAiError> {
        if self.api_key.is_empty() {
            return Err(OpenAiError::NoKey);
        }
        let temperature = if p.previous.is_some() { 0.3 } else { 0.8 };
        let user_text = build_user_text(p);

        let mut last_parse_err = None;
        for json_attempt in 0..2 {
            let mut text = user_text.clone();
            if json_attempt == 1 {
                text.push_str("\nJSON sebelumnya tidak valid, kirim ulang hanya JSON valid.");
            }
            let mut content = vec![ContentPart::Text { text }];
            if let Some(url) = &p.image_data_url {
                content.push(ContentPart::ImageUrl {
                    image_url: ImageUrl { url: url.clone() },
                });
            }
            let body = ChatRequest {
                model: self.model.clone(),
                messages: vec![
                    ChatMessage::System {
                        role: "system",
                        content: SYSTEM_PROMPT.to_string(),
                    },
                    ChatMessage::User {
                        role: "user",
                        content,
                    },
                ],
                response_format: ResponseFormat {
                    kind: "json_object",
                },
                temperature,
            };

            let response = self.send(&body).await?;
            let raw = response
                .choices
                .first()
                .and_then(|c| c.message.content.as_deref())
                .ok_or(OpenAiError::Parse)?;
            let cleaned = strip_fences(raw);
            match serde_json::from_str::<Recipe>(cleaned) {
                Ok(mut recipe) => {
                    sanitize(&mut recipe);
                    return Ok(recipe);
                }
                Err(e) => {
                    tracing::warn!(
                        "JSON resep dari OpenAI tidak valid (percobaan {json_attempt}): {e}"
                    );
                    last_parse_err = Some(e);
                }
            }
        }
        tracing::warn!(
            error = ?last_parse_err.map(|e| e.to_string()),
            "gagal parse resep setelah2 percobaan"
        );
        Err(OpenAiError::Parse)
    }

    /// Kirim permintaan; retry1x untuk error jaringan atau status 5xx.
    /// 4xx tidak di-retry.
    async fn send(&self, body: &ChatRequest) -> Result<ChatResponse, OpenAiError> {
        let mut attempt = 0u8;
        loop {
            attempt += 1;
            let result = self
                .http
                .post(ENDPOINT)
                .bearer_auth(&self.api_key)
                .json(body)
                .timeout(TIMEOUT)
                .send()
                .await;

            match result {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if status >= 500 && attempt < 2 {
                        tracing::warn!(status, "OpenAI5xx, mencoba ulang");
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        continue;
                    }
                    if !resp.status().is_success() {
                        // Detail mentah hanya untuk log (dipotong), TIDAK ke klien.
                        let text = resp.text().await.unwrap_or_default();
                        let snippet: String = text.chars().take(300).collect();
                        tracing::warn!(status, snippet, "OpenAI menolak permintaan");
                        return Err(OpenAiError::Status(status));
                    }
                    return resp.json::<ChatResponse>().await.map_err(|e| {
                        tracing::warn!("respons OpenAI bukan JSON: {e}");
                        OpenAiError::Parse
                    });
                }
                Err(e) => {
                    tracing::warn!(attempt, "error jaringan ke OpenAI: {e}");
                    if attempt < 2 {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        continue;
                    }
                    return Err(OpenAiError::Network(e.to_string()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_prompt_memuat_skema_dan_contoh() {
        assert!(SYSTEM_PROMPT.contains("\"overlay\""));
        assert!(SYSTEM_PROMPT.contains("CONTOH 1"));
        assert!(SYSTEM_PROMPT.contains("CONTOH 2"));
        assert!(SYSTEM_PROMPT.contains("CONTOH 3"));
        assert!(SYSTEM_PROMPT.contains("square_1x2"));
        // Contoh harus JSON valid (dipotong dari baris Output:)
        for line in SYSTEM_PROMPT.lines() {
            if let Some(json) = line.strip_prefix("Output: ") {
                let v: serde_json::Value =
                    serde_json::from_str(json).expect("contoh harus JSON valid");
                assert!(v.is_object());
            }
        }
    }

    #[test]
    fn user_text_revisi_mengandung_resep_sebelumnya() {
        let prev = Recipe::default();
        let p = GenParams {
            description: "tambah topi",
            model_kind: "slim",
            previous: Some(&prev),
            image_data_url: None,
            variation: None,
        };
        let t = build_user_text(&p);
        assert!(t.contains("RESEP SEBELUMNYA"));
        assert!(t.contains("PERINTAH UBAH: tambah topi"));
        assert!(t.contains("Model lengan: slim"));
        assert!(!t.contains("VARIASI"));
    }

    #[test]
    fn user_text_variasi() {
        let p = GenParams {
            description: "petani",
            model_kind: "classic",
            previous: None,
            image_data_url: None,
            variation: Some((2, 4)),
        };
        let t = build_user_text(&p);
        assert!(t.contains("VARIASI nomor 2 dari 4"));
        assert!(t.starts_with("petani"));
    }

    #[test]
    fn strip_fences_bekerja() {
        assert_eq!(strip_fences("{\"a\":1}"), "{\"a\":1}");
        assert_eq!(strip_fences("```json\n{\"a\":1}\n```"), "{\"a\":1}");
        assert_eq!(strip_fences("```\n{\"a\":1}\n```"), "{\"a\":1}");
    }

    #[test]
    fn pesan_error_aman() {
        for e in [
            OpenAiError::NoKey,
            OpenAiError::Status(429),
            OpenAiError::Status(500),
            OpenAiError::Parse,
            OpenAiError::Network("x".into()),
        ] {
            let m = e.user_message();
            assert!(!m.contains("sk-"));
            assert!(!m.is_empty());
        }
    }
}
