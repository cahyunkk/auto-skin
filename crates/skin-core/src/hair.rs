//! Rambut dan jenggot — SELALU digambar di LAYER LUAR kepala.
//!
//! Aturan: tidak pernah menulis ke layer dasar; rambut panjang hanya boleh
//! turun ke area punggung body overlay (bagian belakang).

use crate::recipe::{FacialHairStyle, HairStyle, Recipe};
use crate::render::{front_blocked_cells, overlay_alpha, part_by, Colors, Skin};
use crate::uv::{FaceId, PartDef, PartLayer};

/// Kumpulan sel (u,v) dalam satu face.
pub(crate) type Cells = Vec<(u8, u8)>;

/// Semua sel w x h.
pub(crate) fn cells_full(w: u32, h: u32) -> Cells {
    let mut out = Vec::new();
    for v in 0..h {
        for u in 0..w {
            out.push((u as u8, v as u8));
        }
    }
    out
}

/// Semua kolom pada baris-baris tertentu.
pub(crate) fn cells_rows(w: u32, rows: &[u32]) -> Cells {
    let mut out = Vec::new();
    for &v in rows {
        for u in 0..w {
            out.push((u as u8, v as u8));
        }
    }
    out
}

/// Sel pada potongan baris x kolom (silang).
pub(crate) fn cells_grid(w: u32, rows: &[u32], cols: &[u32]) -> Cells {
    let mut out = Vec::new();
    for &v in rows {
        for &u in cols {
            if u < w {
                out.push((u as u8, v as u8));
            }
        }
    }
    out
}

/// Sel pada satu baris untuk kolom-kolom tertentu.
pub(crate) fn cells_row_cols(w: u32, row: u32, cols: &[u32]) -> Cells {
    cells_grid(w, &[row], cols)
}

/// Pola checkerboard (untuk jenggot tipis).
pub(crate) fn cells_checker(w: u32, h: u32) -> Cells {
    let mut out = Vec::new();
    for v in 0..h {
        for u in 0..w {
            if (u + v) % 2 == 0 {
                out.push((u as u8, v as u8));
            }
        }
    }
    out
}

/// Gambar sel-sel ke satu face dengan warna & alpha tertentu.
pub(crate) fn paint_cells(
    canvas: &mut Skin,
    part: &PartDef,
    id: FaceId,
    cells: &Cells,
    color: [u8; 3],
    alpha: u8,
) {
    let face = part.uv.face(id);
    for &(u, v) in cells {
        if !face.in_bounds(u as u32, v as u32) {
            continue;
        }
        let (x, y) = face.texel(u as u32, v as u32);
        canvas.set(x, y, [color[0], color[1], color[2], alpha]);
    }
}

/// Regi rambut per gaya: daftar (face, sel) pada box kepala overlay 8x8x8.
fn hair_regions(style: HairStyle) -> Vec<(FaceId, Cells)> {
    let all = cells_full(8, 8);
    match style {
        HairStyle::None => Vec::new(),
        HairStyle::Short => vec![
            (FaceId::Top, all),
            (FaceId::Front, {
                let mut c = cells_rows(8, &[0]);
                c.extend(cells_row_cols(8, 1, &[0, 7]));
                c
            }),
            (FaceId::Back, cells_rows(8, &[0, 1, 2, 3, 4, 5])),
            (FaceId::Left, cells_rows(8, &[0, 1, 2, 3, 4])),
            (FaceId::Right, cells_rows(8, &[0, 1, 2, 3, 4])),
        ],
        HairStyle::Long => vec![
            (FaceId::Top, all),
            (FaceId::Front, cells_rows(8, &[0, 1])),
            (FaceId::Back, cells_full(8, 8)),
            (FaceId::Left, cells_rows(8, &[0, 1, 2, 3, 4, 5])),
            (FaceId::Right, cells_rows(8, &[0, 1, 2, 3, 4, 5])),
        ],
        HairStyle::Spiky => vec![
            (FaceId::Top, all),
            (FaceId::Front, {
                let mut c = cells_rows(8, &[0]);
                c.extend(cells_row_cols(8, 1, &[1, 3, 5, 7]));
                c
            }),
            (FaceId::Back, {
                let mut c = cells_rows(8, &[0, 1, 2, 3]);
                c.extend(cells_row_cols(8, 4, &[0, 2, 5, 7]));
                c
            }),
            (FaceId::Left, {
                let mut c = cells_rows(8, &[0, 1, 2]);
                c.extend(cells_row_cols(8, 3, &[0, 2, 5, 7]));
                c
            }),
            (FaceId::Right, {
                let mut c = cells_rows(8, &[0, 1, 2]);
                c.extend(cells_row_cols(8, 3, &[1, 4, 6]));
                c
            }),
        ],
        HairStyle::Slicked => vec![
            (FaceId::Top, all),
            (FaceId::Front, {
                let mut c = cells_rows(8, &[0]);
                c.extend(cells_row_cols(8, 1, &[6, 7]));
                c
            }),
            (FaceId::Back, {
                let mut c = cells_rows(8, &[0, 1, 2, 3]);
                c.extend(cells_row_cols(8, 4, &[1, 2, 5, 6]));
                c
            }),
            (FaceId::Left, cells_rows(8, &[0, 1, 2])),
            (FaceId::Right, cells_rows(8, &[0, 1, 2])),
        ],
        HairStyle::Mohawk => vec![
            (
                FaceId::Top,
                cells_grid(8, &[0, 1, 2, 3, 4, 5, 6, 7], &[3, 4]),
            ),
            (FaceId::Front, cells_grid(8, &[0, 1, 2], &[3, 4])),
            (FaceId::Back, cells_grid(8, &[0, 1, 2, 3, 4], &[3, 4])),
        ],
        HairStyle::Bun => vec![
            (FaceId::Top, all),
            (FaceId::Front, {
                let mut c = cells_rows(8, &[0]);
                c.extend(cells_row_cols(8, 1, &[0, 7]));
                c
            }),
            (FaceId::Back, {
                let mut c = cells_rows(8, &[0, 1, 2, 3, 4]);
                // sanggul di bawah rambut
                c.extend(cells_grid(8, &[5, 6], &[3, 4, 5]));
                c
            }),
            (FaceId::Left, cells_rows(8, &[0, 1, 2, 3])),
            (FaceId::Right, cells_rows(8, &[0, 1, 2, 3])),
        ],
    }
}

/// Ekor rambut panjang: turun ke punggung body overlay.
fn long_hair_body_regions() -> Vec<(FaceId, Cells)> {
    vec![(FaceId::Back, {
        let mut c = cells_rows(8, &[0, 1, 2, 3, 4]);
        c.extend(cells_grid(8, &[5, 6], &[0, 7]));
        c
    })]
}

/// Gambar rambut ke layer luar kepala (+ ekor panjang ke punggung badan).
pub(crate) fn draw_hair(canvas: &mut Skin, r: &Recipe, c: &Colors, parts: &[PartDef]) {
    if r.hair.style == HairStyle::None || !r.overlay.parts.head {
        return;
    }
    let alpha = overlay_alpha(r);
    let regions = hair_regions(r.hair.style);
    if let Some(head) = part_by(parts, PartLayer::Overlay, "head") {
        for (id, cells) in &regions {
            paint_cells(canvas, head, *id, cells, c.hair, alpha);
        }
    }
    if r.hair.style == HairStyle::Long {
        if let Some(body) = part_by(parts, PartLayer::Overlay, "body") {
            for (id, cells) in long_hair_body_regions() {
                paint_cells(canvas, body, id, &cells, c.hair, alpha);
            }
        }
    }
}

/// Regi jenggot per gaya pada depan + sisi kepala overlay.
fn facial_regions(
    style: FacialHairStyle,
    blocked: &std::collections::HashSet<(u8, u8)>,
) -> Vec<(FaceId, Cells)> {
    let keep =
        |cells: Cells| -> Cells { cells.into_iter().filter(|p| !blocked.contains(p)).collect() };
    match style {
        FacialHairStyle::None => Vec::new(),
        FacialHairStyle::Stubble => vec![
            (
                FaceId::Front,
                keep(
                    cells_checker(8, 8)
                        .into_iter()
                        .filter(|(_, v)| (5..=7).contains(v))
                        .collect(),
                ),
            ),
            (
                FaceId::Left,
                cells_grid(8, &[4, 5, 6], &[0, 1, 2, 3, 4, 5, 6, 7])
                    .into_iter()
                    .filter(|(u, v)| (u + v) % 2 == 0)
                    .collect(),
            ),
            (
                FaceId::Right,
                cells_grid(8, &[4, 5, 6], &[0, 1, 2, 3, 4, 5, 6, 7])
                    .into_iter()
                    .filter(|(u, v)| (u + v) % 2 == 0)
                    .collect(),
            ),
        ],
        FacialHairStyle::Mustache => {
            vec![(FaceId::Front, keep(cells_row_cols(8, 5, &[2, 3, 4, 5])))]
        }
        FacialHairStyle::Beard => vec![
            (FaceId::Front, keep(cells_rows(8, &[6, 7]))),
            (FaceId::Left, cells_rows(8, &[4, 5, 6, 7])),
            (FaceId::Right, cells_rows(8, &[4, 5, 6, 7])),
        ],
        FacialHairStyle::Goatee => vec![(
            FaceId::Front,
            keep({
                let mut c = cells_row_cols(8, 7, &[2, 3, 4, 5]);
                c.extend(cells_row_cols(8, 6, &[2, 5]));
                c
            }),
        )],
    }
}

/// Gambar jenggot/kumis ke layer luar kepala (tidak pernah menutup mata/mulut).
pub(crate) fn draw_facial_hair(canvas: &mut Skin, r: &Recipe, c: &Colors, parts: &[PartDef]) {
    if r.facial_hair.style == FacialHairStyle::None || !r.overlay.parts.head {
        return;
    }
    let blocked = front_blocked_cells(&r.face);
    let regions = facial_regions(r.facial_hair.style, &blocked);
    if let Some(head) = part_by(parts, PartLayer::Overlay, "head") {
        for (id, cells) in &regions {
            paint_cells(canvas, head, *id, cells, c.facial, overlay_alpha(r));
        }
    }
}
