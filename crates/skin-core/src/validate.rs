//! Validasi & sanitasi resep. Tidak pernah panic: semua perbaikan di tempat.

use crate::recipe::{
    Recipe, DEFAULT_GRADIENT, DEFAULT_PALETTE, DEFAULT_SKIN_TONE, PixelGrids,
};
use std::collections::HashMap;

/// Normalisasi string warna: "#RRGGBB" valid -> uppercase, selain itu -> default.
pub fn fix_hex(value: &mut String, fallback: &str) {
    if !is_valid_hex(value) {
        *value = fallback.to_string();
    } else {
        value.make_ascii_uppercase();
    }
}

/// Apakah string berupa warna heksadesimal 6 digit dengan prefix '#'.
pub fn is_valid_hex(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7
        && b[0] == b'#'
        && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

fn clamp(v: u32, lo: u32, hi: u32) -> u32 {
    v.clamp(lo, hi)
}

/// Dimensi wajib tiap grid pixels (kunci -> (kolom, baris)).
pub fn grid_dims() -> HashMap<&'static str, (usize, usize)> {
    let mut m = HashMap::new();
    for k in [
        "head_front",
        "head_back",
        "head_top",
        "head_left",
        "head_right",
    ] {
        m.insert(k, (8usize, 8usize));
    }
    m.insert("body_front", (8, 12));
    m.insert("body_back", (8, 12));
    for k in [
        "arm_front",
        "arm_back",
        "arm_side",
        "leg_front",
        "leg_back",
        "leg_side",
    ] {
        m.insert(k, (4usize, 12usize));
    }
    m
}

fn sanitize_grids(grids: &mut PixelGrids, palette_len: usize) {
    let dims = grid_dims();
    // Buang kunci yang tidak dikenal atau dimensinya salah.
    let mut bad: Vec<String> = Vec::new();
    for (key, grid) in grids.iter_mut() {
        match dims.get(key.as_str()) {
            None => bad.push(key.clone()),
            Some(&(cols, rows)) => {
                let ok = grid.len() == rows
                    && grid.iter().all(|row| row.len() == cols)
                    && grid
                        .iter()
                        .all(|row| row.iter().all(|&c| (0..palette_len as i64).contains(&c)));
                if !ok {
                    if grid.len() == rows && grid.iter().all(|row| row.len() == cols) {
                        // Dimensi benar, hanya indeks di luar palet -> ganti 0.
                        for row in grid.iter_mut() {
                            for cell in row.iter_mut() {
                                if *cell < 0 || *cell as usize >= palette_len {
                                    *cell = 0;
                                }
                            }
                        }
                    } else {
                        // Dimensi salah -> hapus grid (diisi otomatis dari mode dasar).
                        bad.push(key.clone());
                    }
                }
            }
        }
    }
    for k in bad {
        grids.remove(&k);
    }
}

/// Buat `n` warna default valid untuk mengisi palet yang kurang.
fn pad_palette(palette: &mut Vec<String>, n: usize) {
    let all: [&str; 6] = [
        DEFAULT_PALETTE[0],
        DEFAULT_PALETTE[1],
        DEFAULT_PALETTE[2],
        DEFAULT_SKIN_TONE,
        DEFAULT_GRADIENT[0],
        DEFAULT_GRADIENT[1],
    ];
    while palette.len() < n {
        let c = all[palette.len() % all.len()];
        palette.push(c.to_string());
    }
}

/// Sanitasi menyeluruh: clamp angka, validasi warna, normalkan enum,
/// potong/pad palet, buang grid rusak, isi default field hilang.
pub fn sanitize(recipe: &mut Recipe) {
    // --- Palet utama: 3-8 warna valid ---
    for c in recipe.palette.iter_mut() {
        fix_hex(c, DEFAULT_PALETTE[0]);
    }
    if recipe.palette.is_empty() {
        pad_palette(&mut recipe.palette, 3);
    }
    if recipe.palette.len() > 8 {
        recipe.palette.truncate(8);
    }
    if recipe.palette.len() < 3 {
        let target = recipe.palette.len().max(3);
        pad_palette(&mut recipe.palette, target);
    }

    // --- Warna tunggal ---
    fix_hex(&mut recipe.skin_tone, DEFAULT_SKIN_TONE);
    fix_hex(&mut recipe.split.base_color, "#F2F2F2");
    fix_hex(&mut recipe.outfit.top, "#3A7BD5");
    fix_hex(&mut recipe.outfit.bottom, "#2B2B3A");
    fix_hex(&mut recipe.outfit.shoes, "#16161D");
    fix_hex(&mut recipe.face.eye_color, "#1B1B1B");
    fix_hex(&mut recipe.face.mouth_color, "#9C5A45");
    fix_hex(&mut recipe.hair.color, "#1A1A1A");
    fix_hex(&mut recipe.facial_hair.color, "#1A1A1A");
    fix_hex(&mut recipe.overlay.color, "#3D5A80");
    fix_hex(&mut recipe.overlay.accent, "#E76F51");

    // --- Gradient stops: 2-8 warna valid, urut atas->bawah ---
    for c in recipe.gradient.stops.iter_mut() {
        fix_hex(c, DEFAULT_GRADIENT[0]);
    }
    if recipe.gradient.stops.is_empty() {
        recipe.gradient
            .stops
            .extend(DEFAULT_GRADIENT.iter().map(|s| (*s).to_string()));
    }
    if recipe.gradient.stops.len() > 8 {
        recipe.gradient.stops.truncate(8);
    }
    while recipe.gradient.stops.len() < 2 {
        let last = recipe
            .gradient
            .stops
            .last()
            .cloned()
            .unwrap_or_else(|| DEFAULT_GRADIENT[0].to_string());
        recipe.gradient.stops.push(last);
    }

    // --- Angka ---
    recipe.split.glitch = clamp(recipe.split.glitch, 0, 100);
    recipe.split.zigzag = clamp(recipe.split.zigzag, 1, 3);
    recipe.split.scatter = clamp(recipe.split.scatter, 0, 100);
    recipe.overlay.alpha = clamp(recipe.overlay.alpha, 0, 255);
    recipe.shading.strength = clamp(recipe.shading.strength, 0, 100);

    // --- Rambut selalu di layer luar ---
    recipe.hair.on_overlay = true;

    // --- Pixels: palet maks 12 warna valid; grid divalidasi ---
    for c in recipe.pixels.palette.iter_mut() {
        fix_hex(c, "#000000");
    }
    if recipe.pixels.palette.len() > 12 {
        recipe.pixels.palette.truncate(12);
    }
    let palette_len = recipe.pixels.palette.len();
    sanitize_grids(&mut recipe.pixels.base, palette_len);
    sanitize_grids(&mut recipe.pixels.overlay, palette_len);

    // --- Mode split membutuhkan minimal 2 warna palet untuk sisi polos ---
    if recipe.palette.is_empty() {
        pad_palette(&mut recipe.palette, 3);
    }
}

/// Peringatan validasi (mis. sebelum ekspor).
pub fn warnings(recipe: &Recipe) -> Vec<String> {
    let mut out = Vec::new();
    let r = recipe;

    // Layer luar yang menutupi area wajah (mata/mulut) di depan kepala.
    let face_covered = match r.accessory {
        crate::recipe::Accessory::Mask => true,
        crate::recipe::Accessory::Sunglasses => true,
        _ => false,
    };
    if face_covered && r.overlay.enabled && r.overlay.parts.head {
        out.push(
            "Aksesori menutupi area wajah (mata/mulut) pada layer luar — \
             pastikan itu memang disengaja."
                .to_string(),
        );
    }
    if r.overlay.alpha == 0 && r.overlay.enabled {
        out.push("Alpha layer luar = 0: seluruh layer luar tidak akan terlihat.".to_string());
    }
    if r.mode == crate::recipe::Mode::Split && r.split.glitch >= 80 {
        out.push("Glitch split sangat tinggi (>=80): warna sisi polos bisa tertutup noise."
            .to_string());
    }
    if r.pixels.base.is_empty() && r.pixels.overlay.is_empty() && r.mode == crate::recipe::Mode::PixelArt
    {
        out.push(
            "Mode pixel_art tanpa grid pixels: hasil akan berupa kulit polos + wajah."
                .to_string(),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::{parse_lenient, Mode, Model};

    #[test]
    fn hex_valid_dan_tidak() {
        assert!(is_valid_hex("#AABBCC"));
        assert!(is_valid_hex("#aabbcc"));
        assert!(!is_valid_hex("AABBCC"));
        assert!(!is_valid_hex("#ABC"));
        assert!(!is_valid_hex("#GGGGGG"));
        let mut s = "rusak".to_string();
        fix_hex(&mut s, "#112233");
        assert_eq!(s, "#112233");
        let mut ok = "#aabbcc".to_string();
        fix_hex(&mut ok, "#000000");
        assert_eq!(ok, "#AABBCC");
    }

    #[test]
    fn sanitize_menumangkan_palet() {
        let mut r = parse_lenient(r#"{"palette":["#111111"]}"#);
        sanitize(&mut r);
        assert!((3..=8).contains(&r.palette.len()));

        let mut r2 = parse_lenient(
            r#"{"palette":["#111111","#222222","#333333","#444444","#555555","#666666","#777777","#888888","#999999","#AAAAAA"]}"#,
        );
        sanitize(&mut r2);
        assert_eq!(r2.palette.len(), 8);
    }

    #[test]
    fn sanitize_buang_grid_rusak() {
        let mut r = parse_lenient(
            r#"{"pixels":{"palette":["#000000","#FFFFFF"],
               "base":{"head_front":[[0,1],[1,0]]},
               "overlay":{}}}"#,
        );
        sanitize(&mut r);
        // Dimensi salah (2x2 bukan 8x8) -> dihapus.
        assert!(r.pixels.base.is_empty());

        // Indeks di luar palet -> diganti 0, grid tetap ada.
        let mut r2 = parse_lenient(
            r#"{"pixels":{"palette":["#000000","#FFFFFF"],
               "base":{"body_front":[[999,-1,0,1,0,1,0,1]]}}}"#,
        );
        sanitize(&mut r2);
        // baris cuma 1 (harus 12) -> dihapus juga
        assert!(r2.pixels.base.is_empty());

        let rows: Vec<Vec<i64>> = (0..12)
            .map(|_| vec![0i64, 1, 999, 0, 1, 0, 1, 0])
            .collect();
        let mut grid = HashMap::new();
        grid.insert("body_front".to_string(), rows);
        let mut r3 = parse_lenient(r#"{"pixels":{"palette":["#000000","#FFFFFF"]}}"#);
        r3.pixels.base = grid;
        sanitize(&mut r3);
        let g = r3.pixels.base.get("body_front").expect("grid ada");
        assert_eq!(g[0][2], 0, "indeks di luar palet jadi 0");
    }

    #[test]
    fn sanitize_angka_dan_enum() {
        let mut r = parse_lenient(
            r#"{"model":"slim","mode":"camo","split":{"glitch":500,"zigzag":0,"scatter":-3},
               "overlay":{"alpha":999},"shading":{"strength":123}}"#,
        );
        sanitize(&mut r);
        assert_eq!(r.model, Model::Slim);
        assert_eq!(r.mode, Mode::Camo);
        assert_eq!(r.split.glitch, 100);
        assert_eq!(r.split.zigzag, 1);
        assert_eq!(r.split.scatter, 0);
        assert_eq!(r.overlay.alpha, 255);
        assert_eq!(r.shading.strength, 100);
        assert!(r.hair.on_overlay, "rambut selalu layer luar");
    }

    #[test]
    fn sanitize_tidak_panic_untuk_resep_rusak() {
        let mut r = parse_lenient(
            r#"{"palette":["bukan-warna","##","#"],"skin_tone":"","gradient":{"stops":[]},
               "hair":{"style":"mohawk","color":"???"},"seed":-1}"#,
        );
        sanitize(&mut r);
        for c in &r.palette {
            assert!(is_valid_hex(c));
        }
        assert!(is_valid_hex(&r.skin_tone));
        assert!(r.gradient.stops.len() >= 2);
        assert!(is_valid_hex(&r.hair.color));
    }
}
