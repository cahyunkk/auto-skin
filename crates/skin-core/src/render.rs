//! Renderer skin 64x64: layer dasar -> wajah -> layer luar -> grid pixels -> shading.
//!
//! Satu kode renderer dipakai di browser (WASM) dan server (native) sehingga
//! hasilnya identik. Semua warna dihitung dari koordinat 3D karakter (x,y,z)
//! agar depan, samping, dan belakang nyambung.

use crate::prng::{hash01, hash1, hash3};
use crate::recipe::{
    BackStyle, EyeStyle, FaceCfg, Mode, MouthStyle, PatternKind, Recipe, SplitSide,
};
use crate::uv::{parts_for, world_at, ArmWidth, FaceId, PartDef, PartLayer};
use crate::validate::sanitize;
use std::collections::HashSet;

/// Lebar & tinggi kanvas skin.
pub const SKIN_SIZE: u32 = 64;

/// Hasil render: RGBA 64x64.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skin {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl Default for Skin {
    fn default() -> Self {
        Self::new()
    }
}

impl Skin {
    /// Kanvas kosong 64x64 (transparan).
    pub fn new() -> Self {
        Self {
            rgba: vec![0; (SKIN_SIZE * SKIN_SIZE * 4) as usize],
            width: SKIN_SIZE,
            height: SKIN_SIZE,
        }
    }

    /// Bungkus buffer RGBA yang sudah ada (ukuran salah -> kanvas kosong).
    pub fn from_rgba(rgba: &[u8]) -> Self {
        if rgba.len() == (SKIN_SIZE * SKIN_SIZE * 4) as usize {
            Self {
                rgba: rgba.to_vec(),
                width: SKIN_SIZE,
                height: SKIN_SIZE,
            }
        } else {
            Self::new()
        }
    }

    /// Tulis satu piksel (di luar batas diabaikan, tanpa panic).
    pub fn set(&mut self, x: i32, y: i32, px: [u8; 4]) {
        if x < 0 || y < 0 || x >= SKIN_SIZE as i32 || y >= SKIN_SIZE as i32 {
            return;
        }
        let i = ((y as usize) * (SKIN_SIZE as usize) + x as usize) * 4;
        if i + 4 <= self.rgba.len() {
            self.rgba[i] = px[0];
            self.rgba[i + 1] = px[1];
            self.rgba[i + 2] = px[2];
            self.rgba[i + 3] = px[3];
        }
    }

    /// Baca satu piksel; di luar batas -> transparan.
    pub fn get(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= SKIN_SIZE as i32 || y >= SKIN_SIZE as i32 {
            return [0, 0, 0, 0];
        }
        let i = ((y as usize) * (SKIN_SIZE as usize) + x as usize) * 4;
        match self.rgba.get(i..i + 4) {
            Some(s) => [s[0], s[1], s[2], s[3]],
            None => [0, 0, 0, 0],
        }
    }
}

/// Parse "#RRGGBB" -> RGB. Tidak valid -> hitam (tanpa panic).
pub fn parse_hex(s: &str) -> [u8; 3] {
    fn nibble(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            b'A'..=b'F' => c - b'A' + 10,
            _ => 0,
        }
    }
    let b = s.as_bytes();
    if b.len() == 7 && b[0] == b'#' {
        [
            nibble(b[1]) * 16 + nibble(b[2]),
            nibble(b[3]) * 16 + nibble(b[4]),
            nibble(b[5]) * 16 + nibble(b[6]),
        ]
    } else {
        [0, 0, 0]
    }
}

/// Interpolasi linear dua warna, t dalam [0,1].
pub fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        (f32::from(a[0]) + (f32::from(b[0]) - f32::from(a[0])) * t).round() as u8,
        (f32::from(a[1]) + (f32::from(b[1]) - f32::from(a[1])) * t).round() as u8,
        (f32::from(a[2]) + (f32::from(b[2]) - f32::from(a[2])) * t).round() as u8,
    ]
}

/// Kali faktor kecerahan (mis. untuk menyeimbangkan warna layer luar).
pub fn scale(c: [u8; 3], f: f32) -> [u8; 3] {
    let g = |v: u8| (f32::from(v) * f).round().clamp(0.0, 255.0) as u8;
    [g(c[0]), g(c[1]), g(c[2])]
}

/// Warna RGB dominan dari palet (paling sering muncul; seri -> yang pertama).
pub fn dominant_color(palette: &[[u8; 3]]) -> [u8; 3] {
    let mut best = palette.first().copied().unwrap_or([0, 0, 0]);
    let mut best_count = 0usize;
    for c in palette {
        let count = palette.iter().filter(|o| **o == *c).count();
        // Frekuensi tertinggi menang; seri -> yang pertama (urutan palet).
        if count > best_count {
            best_count = count;
            best = *c;
        }
    }
    best
}

/// Warna terpratinjau untuk satu resep (sudah di-sanitize).
pub(crate) struct Colors {
    pub palette: Vec<[u8; 3]>,
    pub skin: [u8; 3],
    pub stops: Vec<[u8; 3]>,
    pub split_base: [u8; 3],
    pub top: [u8; 3],
    pub bottom: [u8; 3],
    pub shoes: [u8; 3],
    pub eye: [u8; 3],
    pub mouth: [u8; 3],
    pub hair: [u8; 3],
    pub facial: [u8; 3],
    pub ov_color: [u8; 3],
    pub ov_accent: [u8; 3],
    pub px_palette: Vec<[u8; 3]>,
    pub dominant: [u8; 3],
}

impl Colors {
    pub(crate) fn from(r: &Recipe) -> Self {
        let palette: Vec<[u8; 3]> = r.palette.iter().map(|s| parse_hex(s)).collect();
        let stops: Vec<[u8; 3]> = r.gradient.stops.iter().map(|s| parse_hex(s)).collect();
        let px_palette: Vec<[u8; 3]> = r.pixels.palette.iter().map(|s| parse_hex(s)).collect();
        Self {
            dominant: dominant_color(&palette),
            palette,
            skin: parse_hex(&r.skin_tone),
            stops,
            split_base: parse_hex(&r.split.base_color),
            top: parse_hex(&r.outfit.top),
            bottom: parse_hex(&r.outfit.bottom),
            shoes: parse_hex(&r.outfit.shoes),
            eye: parse_hex(&r.face.eye_color),
            mouth: parse_hex(&r.face.mouth_color),
            hair: parse_hex(&r.hair.color),
            facial: parse_hex(&r.facial_hair.color),
            ov_color: parse_hex(&r.overlay.color),
            ov_accent: parse_hex(&r.overlay.accent),
            px_palette,
        }
    }
}

// ---------------------------------------------------------------------------
// Warna per mode (semua fungsi hanya bergantung pada koordinat 3D)
// ---------------------------------------------------------------------------

/// Gradasi linear antar stop, y di 0..=31 (atas ke bawah).
pub fn gradient_color(y: i32, stops: &[[u8; 3]]) -> [u8; 3] {
    if stops.is_empty() {
        return [0, 0, 0];
    }
    if stops.len() == 1 {
        return stops[0];
    }
    let t = (y.clamp(0, 31) as f32) / 31.0;
    let pos = t * (stops.len() - 1) as f32;
    let idx = (pos.floor() as usize).min(stops.len() - 2);
    let frac = pos - idx as f32;
    mix(stops[idx], stops[idx + 1], frac)
}

/// Batas zigzag mode split untuk baris y (bergerak ±zigzag piksel dari x=4).
pub fn split_boundary(r: &Recipe, y: i32) -> f32 {
    let amp = r.split.zigzag.clamp(1, 3) as i32;
    let span = (2 * amp + 1) as u32;
    let n = (hash1(r.seed as u32, y) % span) as i32 - amp;
    4.0 + n as f32
}

/// Apakah voxel (x,y,z) berada di sisi `split.side` (sisi putih/base_color)?
pub fn split_is_base_side(r: &Recipe, x: i32, y: i32, z: i32) -> bool {
    let b = split_boundary(r, y);
    let mut left = (x as f32) < b;
    // Piksel dekat batas dapat tercecer ke sisi lawan sesuai scatter.
    let dist = (x as f32 - b).abs();
    if r.split.scatter > 0 && dist <= 5.0 {
        let h = hash01((r.seed as u32) ^ 0x5C4A_1A81, x, y, z);
        if h * 100.0 < r.split.scatter as f32 {
            left = !left;
        }
    }
    match r.split.side {
        SplitSide::Left => left,
        SplitSide::Right => !left,
    }
}

fn split_pattern_color(r: &Recipe, c: &Colors, x: i32, y: i32, z: i32) -> [u8; 3] {
    let n = c.palette.len().max(1);
    let mut idx = (hash3(r.seed as u32, x, y, z) as usize) % n;
    let g = hash01((r.seed as u32) ^ 0x600D_D00D, x, y, z) * 100.0;
    if g < r.split.glitch as f32 {
        let extra = (hash3((r.seed as u32) ^ 7, x, y, z) % 2) as usize;
        idx = (idx + 1 + extra) % n;
    }
    c.palette[idx]
}

/// Warna dasar mode split untuk satu voxel.
pub(crate) fn split_color(r: &Recipe, c: &Colors, x: i32, y: i32, z: i32) -> [u8; 3] {
    if split_is_base_side(r, x, y, z) {
        c.split_base
    } else {
        split_pattern_color(r, c, x, y, z)
    }
}

/// Pola pakaian (stripes/checker/dots) — tergantung koordinat 3D.
pub fn outfit_pattern(
    pattern: PatternKind,
    base: [u8; 3],
    alt: [u8; 3],
    x: i32,
    y: i32,
    z: i32,
) -> [u8; 3] {
    match pattern {
        PatternKind::None => base,
        PatternKind::Stripes => {
            if y.rem_euclid(4) < 2 {
                base
            } else {
                alt
            }
        }
        PatternKind::Checker => {
            let v = x.div_euclid(2) + y.div_euclid(2) + z.div_euclid(2);
            if v.rem_euclid(2) == 0 {
                base
            } else {
                alt
            }
        }
        PatternKind::Dots => {
            let cx = x.rem_euclid(4) as f32 - 1.5;
            let cy = y.rem_euclid(4) as f32 - 1.5;
            if cx * cx + cy * cy <= 2.25 {
                alt
            } else {
                base
            }
        }
    }
}

/// Warna layer dasar per mode untuk satu voxel.
fn base_color(r: &Recipe, c: &Colors, part: &PartDef, x: i32, y: i32, z: i32) -> [u8; 3] {
    match r.mode {
        Mode::Gradient => gradient_color(y, &c.stops),
        Mode::Split => split_color(r, c, x, y, z),
        Mode::Camo => {
            let n = c.palette.len().max(1);
            let i = (hash3(
                (r.seed as u32) ^ 0xCA30_1234,
                x.div_euclid(2),
                y.div_euclid(2),
                z.div_euclid(2),
            ) as usize)
                % n;
            c.palette[i]
        }
        Mode::Outfit => match part.id {
            "head" => c.skin,
            "right_arm" | "left_arm" => {
                if y >= 19 {
                    c.skin // tangan
                } else {
                    outfit_pattern(r.outfit.pattern, c.top, c.bottom, x, y, z)
                }
            }
            _ => {
                // Kaki: 3 baris bawah = sepatu.
                if y >= 29 {
                    outfit_pattern(r.outfit.pattern, c.shoes, c.bottom, x, y, z)
                } else {
                    outfit_pattern(r.outfit.pattern, c.bottom, c.top, x, y, z)
                }
            }
        },
        Mode::PixelArt => c.skin,
    }
}

// ---------------------------------------------------------------------------
// Gambar per face
// ---------------------------------------------------------------------------

/// Gambar satu face; closure menerima (u, v, koordinat dunia) -> warna opsional.
pub(crate) fn draw_face<F>(canvas: &mut Skin, part: &PartDef, id: FaceId, mut f: F)
where
    F: FnMut(u32, u32, [i32; 3]) -> Option<[u8; 4]>,
{
    let face = part.uv.face(id);
    for v in 0..face.h {
        for u in 0..face.w {
            let w = world_at(part, id, u, v);
            if let Some(px) = f(u, v, w) {
                let (x, y) = face.texel(u, v);
                canvas.set(x, y, px);
            }
        }
    }
}

/// Cari bagian berdasarkan layer + id.
pub(crate) fn part_by<'a>(parts: &'a [PartDef], layer: PartLayer, id: &str) -> Option<&'a PartDef> {
    parts.iter().find(|p| p.layer == layer && p.id == id)
}

fn render_base(canvas: &mut Skin, r: &Recipe, c: &Colors, parts: &[PartDef]) {
    for part in parts.iter().filter(|p| p.layer == PartLayer::Base) {
        for (id, _face) in part.uv.faces() {
            draw_face(canvas, part, id, |u, v, w| {
                let world = match (r.back_style, id) {
                    (BackStyle::Plain, FaceId::Back) => {
                        return Some([c.dominant[0], c.dominant[1], c.dominant[2], 255]);
                    }
                    (BackStyle::MirrorFront, FaceId::Back) => {
                        // Cermin dari depan: kolom x yang sama dengan texel depan.
                        let [ox, oy, oz] = part.world;
                        let [pw, _, pd] = [
                            part.dims[0] as i32,
                            part.dims[1] as i32,
                            part.dims[2] as i32,
                        ];
                        [ox + pw - 1 - u as i32, oy + v as i32, oz + pd - 1]
                    }
                    _ => w,
                };
                let col = base_color(r, c, part, world[0], world[1], world[2]);
                Some([col[0], col[1], col[2], 255])
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Wajah (mata + mulut) di depan kepala layer dasar
// ---------------------------------------------------------------------------

/// Kotak mata (x, y, w, h) dalam grid wajah 8x8 untuk kedua mata.
pub fn eye_boxes(style: EyeStyle) -> [(i32, i32, u32, u32); 2] {
    match style {
        EyeStyle::Square1x2 => [(1, 4, 1, 2), (6, 4, 1, 2)],
        EyeStyle::Square2x2 => [(1, 4, 2, 2), (5, 4, 2, 2)],
        EyeStyle::Line => [(1, 4, 2, 1), (5, 4, 2, 1)],
        EyeStyle::Sharp | EyeStyle::Sad => [(1, 4, 2, 2), (5, 4, 2, 2)],
        EyeStyle::Hollow => [(1, 3, 3, 3), (4, 3, 3, 3)],
    }
}

/// Sel (u,v) isi mata sesuai gaya.
pub fn eye_cells(style: EyeStyle) -> Vec<(u8, u8)> {
    let offsets: &[(i32, i32)] = match style {
        EyeStyle::Square1x2 => &[(0, 0), (0, 1)],
        EyeStyle::Square2x2 => &[(0, 0), (1, 0), (0, 1), (1, 1)],
        EyeStyle::Line => &[(0, 0), (1, 0)],
        EyeStyle::Sharp => &[(0, 0), (1, 0), (1, 1)],
        EyeStyle::Sad => &[(0, 0), (1, 0), (0, 1)],
        EyeStyle::Hollow => &[
            (0, 0),
            (1, 0),
            (2, 0),
            (0, 1),
            (2, 1),
            (0, 2),
            (1, 2),
            (2, 2),
        ],
    };
    let mut out = Vec::new();
    for (bx, by, _, _) in eye_boxes(style) {
        for (du, dv) in offsets {
            let (u, v) = (bx + du, by + dv);
            if (0..8).contains(&u) && (0..8).contains(&v) {
                out.push((u as u8, v as u8));
            }
        }
    }
    out
}

/// Kumpulan sel (u,v) dalam satu face.
pub type CellList = Vec<(u8, u8)>;

/// Sel (u,v) mulut: (warna_mulut, warna_gigi).
pub fn mouth_cells(style: MouthStyle) -> (CellList, CellList) {
    match style {
        MouthStyle::None => (Vec::new(), Vec::new()),
        MouthStyle::Line => (vec![(3, 6), (4, 6)], Vec::new()),
        MouthStyle::Smile => (vec![(2, 6), (5, 6), (3, 7), (4, 7)], Vec::new()),
        MouthStyle::Teeth => (vec![(3, 7), (4, 7)], vec![(2, 6), (3, 6), (4, 6), (5, 6)]),
    }
}

/// Sel wajah yang tidak boleh ditutup layer luar (mata + mulut).
pub(crate) fn front_blocked_cells(face: &FaceCfg) -> HashSet<(u8, u8)> {
    let mut s: HashSet<(u8, u8)> = eye_cells(face.eyes).into_iter().collect();
    let (m, t) = mouth_cells(face.mouth);
    s.extend(m);
    s.extend(t);
    s
}

fn render_face(canvas: &mut Skin, r: &Recipe, c: &Colors, parts: &[PartDef]) {
    let Some(head) = part_by(parts, PartLayer::Base, "head") else {
        return;
    };
    let is_split = r.mode == Mode::Split;
    let dark_eye = scale(c.eye, 0.55);
    let eyes = eye_cells(r.face.eyes);
    let (mouth, teeth) = mouth_cells(r.face.mouth);

    draw_face(canvas, head, FaceId::Front, |u, v, w| {
        let key = (u as u8, v as u8);
        let in_eye = eyes.contains(&key);
        let in_mouth = mouth.contains(&key);
        let in_teeth = teeth.contains(&key);

        if in_eye {
            if is_split && split_is_base_side(r, w[0], w[1], w[2]) {
                // Di sisi putih: hanya outline (tampak kosong).
                let ring = is_eye_ring(r.face.eyes, u as i32, v as i32);
                if ring {
                    return Some([dark_eye[0], dark_eye[1], dark_eye[2], 255]);
                }
                return None; // biarkan warna dasar (putih) tampil
            }
            return Some([c.eye[0], c.eye[1], c.eye[2], 255]);
        }
        if in_teeth {
            return Some([245, 245, 245, 255]);
        }
        if in_mouth {
            return Some([c.mouth[0], c.mouth[1], c.mouth[2], 255]);
        }
        None
    });
}

/// Apakah (u,v) berada di cincin outline di sekitar kotak mata?
/// (Dipakai juga oleh test integrasi untuk melewati area wajah.)
pub fn is_eye_ring(style: EyeStyle, u: i32, v: i32) -> bool {
    for (bx, by, bw, bh) in eye_boxes(style) {
        let x0 = bx - 1;
        let y0 = by - 1;
        let x1 = bx + bw as i32;
        let y1 = by + bh as i32;
        let inside_outer = u >= x0 && u <= x1 && v >= y0 && v <= y1;
        let inside_inner = u >= bx && u < bx + bw as i32 && v >= by && v < by + bh as i32;
        if inside_outer && !inside_inner {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Grid pixels (base lalu overlay) di atas segalanya
// ---------------------------------------------------------------------------

/// Petakan kunci grid -> (id bagian, daftar face).
fn grid_targets(key: &str) -> Option<(Vec<&'static str>, Vec<FaceId>)> {
    let (part, faces): (&str, &[FaceId]) = match key {
        "head_front" => ("head", &[FaceId::Front]),
        "head_back" => ("head", &[FaceId::Back]),
        "head_top" => ("head", &[FaceId::Top]),
        "head_left" => ("head", &[FaceId::Left]),
        "head_right" => ("head", &[FaceId::Right]),
        "body_front" => ("body", &[FaceId::Front]),
        "body_back" => ("body", &[FaceId::Back]),
        "arm_front" => ("arms", &[FaceId::Front]),
        "arm_back" => ("arms", &[FaceId::Back]),
        "arm_side" => ("arms", &[FaceId::Left, FaceId::Right]),
        "leg_front" => ("legs", &[FaceId::Front]),
        "leg_back" => ("legs", &[FaceId::Back]),
        "leg_side" => ("legs", &[FaceId::Left, FaceId::Right]),
        _ => return None,
    };
    let ids: Vec<&'static str> = match part {
        "arms" => vec!["right_arm", "left_arm"],
        "legs" => vec!["right_leg", "left_leg"],
        other => vec![other],
    };
    Some((ids, faces.to_vec()))
}

fn render_grids(canvas: &mut Skin, r: &Recipe, c: &Colors, parts: &[PartDef], layer: PartLayer) {
    let (grids, alpha) = match layer {
        PartLayer::Base => (&r.pixels.base, 255u8),
        PartLayer::Overlay => {
            if !r.overlay.enabled {
                return;
            }
            (&r.pixels.overlay, r.overlay.alpha.clamp(0, 255) as u8)
        }
    };
    for (key, grid) in grids.iter() {
        let Some((part_ids, faces)) = grid_targets(key) else {
            continue;
        };
        for pid in &part_ids {
            let Some(part) = part_by(parts, layer, pid) else {
                continue;
            };
            for id in &faces {
                let face = part.uv.face(*id);
                for (row, line) in grid.iter().enumerate() {
                    for (col, &cell) in line.iter().enumerate() {
                        let (u, v) = (col as u32, row as u32);
                        if !face.in_bounds(u, v) {
                            continue; // grid lebih lebar dari face (mis. slim) -> potong
                        }
                        if cell <= 0 {
                            continue; // indeks 0 = transparan
                        }
                        let idx = cell as usize;
                        if idx >= c.px_palette.len() {
                            continue;
                        }
                        let col3 = c.px_palette[idx];
                        let (x, y) = face.texel(u, v);
                        canvas.set(x, y, [col3[0], col3[1], col3[2], alpha]);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Shading: atas terang, samping/bawah gelap, tepi sedikit gelap
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct TexelInfo {
    face: u8,
    edge: bool,
}

fn face_index(id: FaceId) -> u8 {
    match id {
        FaceId::Top => 0,
        FaceId::Bottom => 1,
        FaceId::Right => 2,
        FaceId::Front => 3,
        FaceId::Left => 4,
        FaceId::Back => 5,
    }
}

fn apply_shading(canvas: &mut Skin, r: &Recipe, parts: &[PartDef]) {
    if !r.shading.enabled {
        return;
    }
    let s = (r.shading.strength.min(100) as f32) / 100.0;
    let mut info: Vec<Option<TexelInfo>> = vec![None; (SKIN_SIZE * SKIN_SIZE) as usize];
    for part in parts {
        for (id, face) in part.uv.faces() {
            for v in 0..face.h {
                for u in 0..face.w {
                    let (x, y) = face.texel(u, v);
                    if x < 0 || y < 0 || x >= SKIN_SIZE as i32 || y >= SKIN_SIZE as i32 {
                        continue;
                    }
                    let edge = u == 0 || v == 0 || u == face.w - 1 || v == face.h - 1;
                    let idx = (y as usize) * (SKIN_SIZE as usize) + x as usize;
                    info[idx] = Some(TexelInfo {
                        face: face_index(id),
                        edge,
                    });
                }
            }
        }
    }

    let factors = [
        1.0 + 0.22 * s, // atas
        1.0 - 0.35 * s, // bawah
        1.0 - 0.18 * s, // kanan (-x)
        1.0,            // depan
        1.0 - 0.10 * s, // kiri (+x)
        1.0 - 0.12 * s, // belakang
    ];

    for y in 0..SKIN_SIZE as i32 {
        for x in 0..SKIN_SIZE as i32 {
            let idx = (y as usize) * (SKIN_SIZE as usize) + x as usize;
            let Some(t) = info[idx] else { continue };
            let i = idx * 4;
            if i + 4 > canvas.rgba.len() || canvas.rgba[i + 3] == 0 {
                continue;
            }
            let mut f = factors[t.face as usize];
            if t.edge {
                f *= 1.0 - 0.08 * s;
            }
            for ch in 0..3 {
                let v = f32::from(canvas.rgba[i + ch]) * f;
                canvas.rgba[i + ch] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// API publik
// ---------------------------------------------------------------------------

/// Render resep menjadi skin RGBA 64x64.
///
/// Resep di-sanitize dulu di dalam fungsi ini sehingga resep rusak dari AI
/// tidak pernah membuat renderer panic.
pub fn render_skin(recipe: &Recipe) -> Skin {
    let mut r = recipe.clone();
    sanitize(&mut r);

    let arm = match r.model {
        crate::recipe::Model::Slim => ArmWidth::Slim,
        crate::recipe::Model::Classic => ArmWidth::Classic,
    };
    let parts = parts_for(arm);
    let c = Colors::from(&r);

    let mut canvas = Skin::new();
    // (1) layer dasar sesuai mode
    render_base(&mut canvas, &r, &c, &parts);
    // (2) wajah
    render_face(&mut canvas, &r, &c, &parts);
    // (3) layer luar: rambut, jenggot, aksesori, jaket/hoodie/dll
    if r.overlay.enabled {
        crate::hair::draw_hair(&mut canvas, &r, &c, &parts);
        crate::hair::draw_facial_hair(&mut canvas, &r, &c, &parts);
        crate::overlay::draw_accessories(&mut canvas, &r, &c, &parts);
        crate::overlay::draw_clothing(&mut canvas, &r, &c, &parts);
    }
    // (4) grid pixels: base lalu overlay
    render_grids(&mut canvas, &r, &c, &parts, PartLayer::Base);
    render_grids(&mut canvas, &r, &c, &parts, PartLayer::Overlay);
    // (5) shading
    apply_shading(&mut canvas, &r, &parts);

    canvas
}

/// Ekspor PNG 64x64 (RGBA) dari skin. Kosong = gagal encoding (tak pernah panic).
pub fn export_png(skin: &Skin) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, skin.width, skin.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let Ok(mut writer) = encoder.write_header() else {
            return Vec::new();
        };
        if writer.write_image_data(&skin.rgba).is_err() {
            return Vec::new();
        }
        // writer & encoder drop di sini sehingga pinjaman `buf` selesai.
    }
    buf
}

/// Alpha semua piksel layer luar (0-255).
pub(crate) fn overlay_alpha(r: &Recipe) -> u8 {
    r.overlay.alpha.clamp(0, 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_dari_atas_ke_bawah() {
        let stops = [[255u8, 0, 0], [0, 0, 255]];
        let top = gradient_color(0, &stops);
        let bottom = gradient_color(31, &stops);
        assert_eq!(top, [255, 0, 0]);
        assert_eq!(bottom, [0, 0, 255]);
        let mid = gradient_color(15, &stops);
        assert!(
            mid[0] > 100 && mid[2] > 100,
            "tengah harus campuran: {mid:?}"
        );
    }

    #[test]
    fn parse_hex_amankan() {
        assert_eq!(parse_hex("#0A1020"), [10, 16, 32]);
        assert_eq!(parse_hex("#0a1020"), [10, 16, 32]);
        assert_eq!(parse_hex("rusak"), [0, 0, 0]);
    }

    #[test]
    fn skin_set_get_ammansahkan_batas() {
        let mut s = Skin::new();
        s.set(0, 0, [1, 2, 3, 255]);
        s.set(-1, 0, [9, 9, 9, 255]);
        s.set(64, 0, [9, 9, 9, 255]);
        assert_eq!(s.get(0, 0), [1, 2, 3, 255]);
        assert_eq!(s.get(63, 63), [0, 0, 0, 0]);
    }
}
