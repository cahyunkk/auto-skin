//! Skema JSON resep (Recipe) — kontrak antara AI (OpenAI), server, dan renderer.
//!
//! Semua enum memakai deserialisasi LEMAH: nilai tak dikenal (atau tipe salah)
//! jatuh ke default, bukan error. Field yang hilang juga diisi default
//! lewat `#[serde(default)]` di level struct.

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::fmt;

/// Default warna yang selalu valid.
pub const DEFAULT_PALETTE: [&str; 3] = ["#8ED1FF", "#4A90D9", "#2B3A67"];
pub const DEFAULT_SKIN_TONE: &str = "#E0AC69";
pub const DEFAULT_GRADIENT: [&str; 2] = ["#7FC2F5", "#2E5AAC"];

/// Definisi enum lemah: varian + teks JSON-nya + varian default.
macro_rules! lenient_enum {
    (
        $(#[$meta:meta])*
        $name:ident => $default:ident,
        { $($variant:ident => $text:expr),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl $name {
            /// Teks JSON yang mewakili varian ini.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            /// Ubah string JSON ke varian; string tak dikenal jatuh ke default.
            pub fn from_str_lenient(s: &str) -> Self {
                // Catatan: `$text` adalah pecahan `expr` sehingga TIDAK boleh
                // dipakai sebagai pola match — pakai rantai perbandingan.
                $(if s == $text {
                    return Self::$variant;
                })+
                Self::$default
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct LenientVisitor;

                impl<'de> Visitor<'de> for LenientVisitor {
                    type Value = $name;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        write!(f, "string")
                    }

                    fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                        Ok($name::from_str_lenient(v))
                    }

                    fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                        Ok($name::from_str_lenient(&v))
                    }

                    // Tipe salah (angka, bool, null, objek, dst) -> default.
                    fn visit_bool<E: de::Error>(self, _v: bool) -> Result<Self::Value, E> {
                        Ok($name::default())
                    }
                    fn visit_i64<E: de::Error>(self, _v: i64) -> Result<Self::Value, E> {
                        Ok($name::default())
                    }
                    fn visit_u64<E: de::Error>(self, _v: u64) -> Result<Self::Value, E> {
                        Ok($name::default())
                    }
                    fn visit_f64<E: de::Error>(self, _v: f64) -> Result<Self::Value, E> {
                        Ok($name::default())
                    }
                    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                        Ok($name::default())
                    }
                    fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                        Ok($name::default())
                    }
                    fn visit_some<D: Deserializer<'de>>(
                        self,
                        deserializer: D,
                    ) -> Result<Self::Value, D::Error> {
                        deserializer.deserialize_any(LenientVisitor)
                    }
                    fn visit_map<A: de::MapAccess<'de>>(
                        self,
                        _map: A,
                    ) -> Result<Self::Value, A::Error> {
                        Ok($name::default())
                    }
                    fn visit_seq<A: de::SeqAccess<'de>>(
                        self,
                        _seq: A,
                    ) -> Result<Self::Value, A::Error> {
                        Ok($name::default())
                    }
                }

                deserializer.deserialize_any(LenientVisitor)
            }
        }
    };
}

lenient_enum!(
    /// Model lengan.
    Model => Classic,
    {
        Classic => "classic",
        Slim => "slim",
    }
);

lenient_enum!(
    /// Mode dasar rendering.
    Mode => Gradient,
    {
        Gradient => "gradient",
        Split => "split",
        Camo => "camo",
        Outfit => "outfit",
        PixelArt => "pixel_art",
    }
);

lenient_enum!(
    /// Sisi mode split yang memakai `base_color` (sisi putih/polos).
    /// Dilihat dari depan: "left" = sisi x kecil (kiri layar).
    SplitSide => Left,
    {
        Left => "left",
        Right => "right",
    }
);

lenient_enum!(
    /// Pola pakaian mode outfit.
    PatternKind => None,
    {
        None => "none",
        Stripes => "stripes",
        Checker => "checker",
        Dots => "dots",
    }
);

lenient_enum!(
    /// Gaya mata (grid wajah 8x8).
    EyeStyle => Square1x2,
    {
        Square1x2 => "square_1x2",
        Square2x2 => "square_2x2",
        Line => "line",
        Sharp => "sharp",
        Sad => "sad",
        Hollow => "hollow",
    }
);

lenient_enum!(
    /// Gaya mulut (grid wajah 8x8).
    MouthStyle => Line,
    {
        None => "none",
        Line => "line",
        Smile => "smile",
        Teeth => "teeth",
    }
);

lenient_enum!(
    /// Gaya rambut (digambar di LAYER LUAR kepala).
    HairStyle => None,
    {
        None => "none",
        Short => "short",
        Long => "long",
        Spiky => "spiky",
        Slicked => "slicked",
        Mohawk => "mohawk",
        Bun => "bun",
    }
);

lenient_enum!(
    /// Gaya rambut wajah (jenggot/kumis) — layer luar kepala.
    FacialHairStyle => None,
    {
        None => "none",
        Stubble => "stubble",
        Mustache => "mustache",
        Beard => "beard",
        Goatee => "goatee",
    }
);

lenient_enum!(
    /// Aksesori kepala/syal.
    Accessory => None,
    {
        None => "none",
        Glasses => "glasses",
        Sunglasses => "sunglasses",
        Hat => "hat",
        Cap => "cap",
        Headband => "headband",
        Scarf => "scarf",
        Mask => "mask",
    }
);

lenient_enum!(
    /// Gaya pakaian pada layer luar.
    OverlayStyle => None,
    {
        None => "none",
        Jacket => "jacket",
        Hoodie => "hoodie",
        Cloak => "cloak",
        Armor => "armor",
        ShirtLayers => "shirt_layers",
        Skirt => "skirt",
        Custom => "custom",
    }
);

lenient_enum!(
    /// Perlakuan sisi belakang (punggung).
    BackStyle => FollowPattern,
    {
        FollowPattern => "follow_pattern",
        Plain => "plain",
        MirrorFront => "mirror_front",
    }
);

/// Seed boleh berupa bilangan bulat apa pun; nilai di-normalisasi ke u64.
fn de_seed<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    struct SeedVisitor;
    impl<'de> Visitor<'de> for SeedVisitor {
        type Value = u64;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "integer")
        }
        fn visit_i64<E: de::Error>(self, v: i64) -> Result<u64, E> {
            Ok(v.unsigned_abs())
        }
        fn visit_u64<E: de::Error>(self, v: u64) -> Result<u64, E> {
            Ok(v)
        }
        fn visit_f64<E: de::Error>(self, v: f64) -> Result<u64, E> {
            Ok(v.abs() as u64)
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<u64, E> {
            Ok(v.trim()
                .parse::<i64>()
                .map(|n| n.unsigned_abs())
                .unwrap_or(0))
        }
        fn visit_bool<E: de::Error>(self, v: bool) -> Result<u64, E> {
            Ok(u64::from(v))
        }
        fn visit_unit<E: de::Error>(self) -> Result<u64, E> {
            Ok(0)
        }
        fn visit_none<E: de::Error>(self) -> Result<u64, E> {
            Ok(0)
        }
        fn visit_some<D2: Deserializer<'de>>(self, d2: D2) -> Result<u64, D2::Error> {
            d2.deserialize_any(SeedVisitor)
        }
        fn visit_map<A: de::MapAccess<'de>>(self, _m: A) -> Result<u64, A::Error> {
            Ok(0)
        }
        fn visit_seq<A: de::SeqAccess<'de>>(self, _s: A) -> Result<u64, A::Error> {
            Ok(0)
        }
    }
    d.deserialize_any(SeedVisitor)
}

/// Angka bulat lemah: negatif/pecahan/tipe salah -> 0 (sanitize lalu meng-clamp).
fn de_lenient_u32<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    struct LenientU32;
    impl<'de> Visitor<'de> for LenientU32 {
        type Value = u32;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "integer")
        }
        fn visit_i64<E: de::Error>(self, v: i64) -> Result<u32, E> {
            Ok(v.clamp(0, i64::from(u32::MAX)) as u32)
        }
        fn visit_u64<E: de::Error>(self, v: u64) -> Result<u32, E> {
            Ok(v.min(u64::from(u32::MAX)) as u32)
        }
        fn visit_f64<E: de::Error>(self, v: f64) -> Result<u32, E> {
            Ok(v.round().clamp(0.0, f64::from(u32::MAX)) as u32)
        }
        fn visit_bool<E: de::Error>(self, v: bool) -> Result<u32, E> {
            Ok(u32::from(v))
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<u32, E> {
            Ok(v.trim()
                .parse::<i64>()
                .map(|n| n.clamp(0, i64::from(u32::MAX)) as u32)
                .unwrap_or(0))
        }
        fn visit_unit<E: de::Error>(self) -> Result<u32, E> {
            Ok(0)
        }
        fn visit_none<E: de::Error>(self) -> Result<u32, E> {
            Ok(0)
        }
        fn visit_some<D2: Deserializer<'de>>(self, d2: D2) -> Result<u32, D2::Error> {
            d2.deserialize_any(LenientU32)
        }
        fn visit_map<A: de::MapAccess<'de>>(self, _m: A) -> Result<u32, A::Error> {
            Ok(0)
        }
        fn visit_seq<A: de::SeqAccess<'de>>(self, _s: A) -> Result<u32, A::Error> {
            Ok(0)
        }
    }
    d.deserialize_any(LenientU32)
}


#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    pub model: Model,
    pub mode: Mode,
    /// 3-8 warna (di-sanitize).
    pub palette: Vec<String>,
    pub skin_tone: String,
    pub gradient: GradientCfg,
    pub split: SplitCfg,
    pub outfit: OutfitCfg,
    pub face: FaceCfg,
    pub hair: HairCfg,
    pub facial_hair: FacialHairCfg,
    pub accessory: Accessory,
    pub overlay: OverlayCfg,
    pub back_style: BackStyle,
    pub shading: ShadingCfg,
    pub pixels: PixelsCfg,
    #[serde(deserialize_with = "de_seed")]
    pub seed: u64,
    /// Penjelasan 1-2 kalimat bahasa Indonesia.
    pub alasan: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GradientCfg {
    /// Warna urut dari ATAS (kepala) ke BAWAH (kaki), 2-8 stop.
    pub stops: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SplitCfg {
    /// Sisi yang memakai `base_color` (sisi putih).
    pub side: SplitSide,
    pub base_color: String,
    /// 0-100.
    #[serde(deserialize_with = "de_lenient_u32")]
    pub glitch: u32,
    /// Lebar zigzag batas, 1-3 piksel.
    #[serde(deserialize_with = "de_lenient_u32")]
    pub zigzag: u32,
    /// 0-100: piksel yang tercecer ke sisi lawan dekat batas.
    #[serde(deserialize_with = "de_lenient_u32")]
    pub scatter: u32,
}

impl Default for SplitCfg {
    fn default() -> Self {
        Self {
            side: SplitSide::Left,
            base_color: "#F2F2F2".to_string(),
            glitch: 20,
            zigzag: 1,
            scatter: 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutfitCfg {
    pub top: String,
    pub bottom: String,
    pub shoes: String,
    pub pattern: PatternKind,
}

impl Default for OutfitCfg {
    fn default() -> Self {
        Self {
            top: "#3A7BD5".to_string(),
            bottom: "#2B2B3A".to_string(),
            shoes: "#16161D".to_string(),
            pattern: PatternKind::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FaceCfg {
    pub eyes: EyeStyle,
    pub eye_color: String,
    pub mouth: MouthStyle,
    pub mouth_color: String,
}

impl Default for FaceCfg {
    fn default() -> Self {
        Self {
            eyes: EyeStyle::Square1x2,
            eye_color: "#1B1B1B".to_string(),
            mouth: MouthStyle::Line,
            mouth_color: "#9C5A45".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HairCfg {
    pub style: HairStyle,
    pub color: String,
    /// Rambut SELALU di layer luar; sanitize memaksa true.
    pub on_overlay: bool,
}

impl Default for HairCfg {
    fn default() -> Self {
        Self {
            style: HairStyle::None,
            color: "#1A1A1A".to_string(),
            on_overlay: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FacialHairCfg {
    pub style: FacialHairStyle,
    pub color: String,
}

impl Default for FacialHairCfg {
    fn default() -> Self {
        Self {
            style: FacialHairStyle::None,
            color: "#1A1A1A".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartsCfg {
    pub head: bool,
    pub jacket: bool,
    pub sleeve_left: bool,
    pub sleeve_right: bool,
    pub pants_left: bool,
    pub pants_right: bool,
}

impl Default for PartsCfg {
    fn default() -> Self {
        Self {
            head: true,
            jacket: true,
            sleeve_left: true,
            sleeve_right: true,
            pants_left: false,
            pants_right: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayCfg {
    /// Sakelar utama seluruh layer luar.
    pub enabled: bool,
    /// Alpha semua piksel layer luar, 0-255.
    #[serde(deserialize_with = "de_lenient_u32")]
    pub alpha: u32,
    pub parts: PartsCfg,
    pub style: OverlayStyle,
    pub color: String,
    pub accent: String,
}

impl Default for OverlayCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            alpha: 255,
            parts: PartsCfg::default(),
            style: OverlayStyle::None,
            color: "#3D5A80".to_string(),
            accent: "#E76F51".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShadingCfg {
    pub enabled: bool,
    /// 0-100.
    #[serde(deserialize_with = "de_lenient_u32")]
    pub strength: u32,
}

impl Default for ShadingCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            strength: 40,
        }
    }
}

/// Grid piksel buatan AI: kunci = nama bagian, nilai = matriks indeks palet.
pub type PixelGrids = HashMap<String, Vec<Vec<i64>>>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PixelsCfg {
    /// Maks 12 warna; indeks 0 = transparan.
    pub palette: Vec<String>,
    pub base: PixelGrids,
    pub overlay: PixelGrids,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            model: Model::Classic,
            mode: Mode::Gradient,
            palette: DEFAULT_PALETTE.iter().map(|s| (*s).to_string()).collect(),
            skin_tone: DEFAULT_SKIN_TONE.to_string(),
            gradient: GradientCfg {
                stops: DEFAULT_GRADIENT.iter().map(|s| (*s).to_string()).collect(),
            },
            split: SplitCfg::default(),
            outfit: OutfitCfg::default(),
            face: FaceCfg::default(),
            hair: HairCfg::default(),
            facial_hair: FacialHairCfg::default(),
            accessory: Accessory::None,
            overlay: OverlayCfg::default(),
            back_style: BackStyle::FollowPattern,
            shading: ShadingCfg::default(),
            pixels: PixelsCfg::default(),
            seed: 1234,
            alasan: String::new(),
        }
    }
}

/// Parse resep dari JSON secara LEMAH: JSON rusak total -> resep default.
pub fn parse_lenient(json: &str) -> Recipe {
    serde_json::from_str::<Recipe>(json).unwrap_or_default()
}

/// Parse ketat (untuk body request server): error diteruskan ke caller.
pub fn parse_strict(json: &str) -> Result<Recipe, serde_json::Error> {
    serde_json::from_str::<Recipe>(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_tak_dikenal_jatuh_ke_default() {
        let json = r#"{"model":"isometric","mode":"hologram","accessory":"crown"}"#;
        let r = parse_lenient(json);
        assert_eq!(r.model, Model::Classic);
        assert_eq!(r.mode, Mode::Gradient);
        assert_eq!(r.accessory, Accessory::None);
    }

    #[test]
    fn field_hilang_dapat_default() {
        let r = parse_lenient(r#"{"seed":99}"#);
        assert_eq!(r.seed, 99);
        assert_eq!(r.model, Model::Classic);
        assert!(r.overlay.enabled);
        assert_eq!(r.palette.len(), 3);
    }

    #[test]
    fn seed_aneh_tidak_error() {
        assert_eq!(parse_lenient(r#"{"seed":-5}"#).seed, 5);
        assert_eq!(parse_lenient(r#"{"seed":3.7}"#).seed, 3);
        assert_eq!(parse_lenient(r#"{"seed":"abc"}"#).seed, 0);
        assert_eq!(parse_lenient(r#"{"seed":null}"#).seed, 0);
    }

    #[test]
    fn roundtrip_serde() {
        let r = Recipe {
            mode: Mode::Outfit,
            model: Model::Slim,
            seed: 77,
            ..Default::default()
        };
        let s = serde_json::to_string(&r).expect("serialize");
        let back: Recipe = serde_json::from_str(&s).expect("deserialize");
        assert_eq!(r, back);
    }

    #[test]
    fn enum_serializes_ke_teks_json() {
        assert_eq!(
            serde_json::to_string(&Mode::PixelArt).expect("ok"),
            "\"pixel_art\""
        );
        assert_eq!(
            serde_json::to_string(&EyeStyle::Square1x2).expect("ok"),
            "\"square_1x2\""
        );
        assert_eq!(
            serde_json::to_string(&BackStyle::MirrorFront).expect("ok"),
            "\"mirror_front\""
        );
    }
}
