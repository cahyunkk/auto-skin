//! Layer luar: aksesori (topi, kacamata, syal, mask) dan pakaian
//! (jacket, hoodie, cloak, armor, shirt_layers, skirt, custom).
//!
//! Semua piksel di sini memakai `overlay.alpha`. Bagian yang tidak digambar
//! dibiarkan transparan (alpha 0) supaya terlihat menggelembung di preview 3D.

use crate::hair::{cells_full, cells_grid, cells_row_cols, cells_rows, paint_cells};
use crate::recipe::{Accessory, OverlayStyle, Recipe};
use crate::render::{overlay_alpha, part_by, Colors, Skin};
use crate::uv::{FaceId, PartDef, PartLayer};

/// Warna & alpha layer luar saat ini.
struct Ctx {
    base: [u8; 3],
    accent: [u8; 3],
    alpha: u8,
}

impl Ctx {
    fn new(r: &Recipe, c: &Colors) -> Self {
        Self {
            base: c.ov_color,
            accent: c.ov_accent,
            alpha: overlay_alpha(r),
        }
    }

    fn paint(
        &self,
        canvas: &mut Skin,
        part: &PartDef,
        id: FaceId,
        cells: &crate::hair::Cells,
        color: [u8; 3],
    ) {
        paint_cells(canvas, part, id, cells, color, self.alpha);
    }
}

fn head_part<'a>(parts: &'a [PartDef]) -> Option<&'a PartDef> {
    part_by(parts, PartLayer::Overlay, "head")
}

// ---------------------------------------------------------------------------
// Aksesori
// ---------------------------------------------------------------------------

/// Sel cincin di luar kotak (x,y,w,h) — dipakai bingkai kacamata.
fn ring_cells(bx: i32, by: i32, bw: i32, bh: i32) -> Vec<(u8, u8)> {
    let mut out = Vec::new();
    for v in (by - 1)..=(by + bh) {
        for u in (bx - 1)..=(bx + bw) {
            let inner = u >= bx && u < bx + bw && v >= by && v < by + bh;
            if !inner && (0..8).contains(&u) && (0..8).contains(&v) {
                out.push((u as u8, v as u8));
            }
        }
    }
    out
}

/// Kotak mata dari gaya mata (x, y, w, h) — sama dengan render::eye_boxes.
fn eye_boxes(style: crate::recipe::EyeStyle) -> [(i32, i32, i32, i32); 2] {
    let b = crate::render::eye_boxes(style);
    [
        (b[0].0, b[0].1, b[0].2 as i32, b[0].3 as i32),
        (b[1].0, b[1].1, b[1].2 as i32, b[1].3 as i32),
    ]
}

/// Bingkai kacamata: cincin di sekitar mata + jembatan di tengah.
fn glasses_cells(style: crate::recipe::EyeStyle) -> Vec<(u8, u8)> {
    let boxes = eye_boxes(style);
    let mut out = ring_cells(boxes[0].0, boxes[0].1, boxes[0].2, boxes[0].3);
    out.extend(ring_cells(boxes[1].0, boxes[1].1, boxes[1].2, boxes[1].3));
    // Jembatan di antara kedua lensa (baris tengah mata).
    let bridge_y = boxes[0].1 + boxes[0].3 / 2;
    let x0 = boxes[0].0 + boxes[0].2;
    let x1 = boxes[1].0;
    for u in x0..x1 {
        if (0..8).contains(&u) && (0..8).contains(&bridge_y) {
            out.push((u as u8, bridge_y as u8));
        }
    }
    out
}

/// Lensa tertutup (untuk sunglasses): isi kotak mata juga.
fn sunglasses_cells(style: crate::recipe::EyeStyle) -> Vec<(u8, u8)> {
    let mut out = glasses_cells(style);
    for (bx, by, bw, bh) in eye_boxes(style) {
        let rows: Vec<u32> = (by..by + bh).map(|v| v as u32).collect();
        let cols: Vec<u32> = (bx..bx + bw).map(|u| u as u32).collect();
        out.extend(cells_grid(8, &rows, &cols));
    }
    out
}

/// Regi aksesori per jenis: (part_id, face, sel, warna).
fn accessory_regions(
    r: &Recipe,
    c: &Ctx,
) -> Vec<(&'static str, FaceId, crate::hair::Cells, [u8; 3])> {
    let mut out: Vec<(&'static str, FaceId, crate::hair::Cells, [u8; 3])> = Vec::new();
    match r.accessory {
        Accessory::None => {}
        Accessory::Glasses => {
            out.push(("head", FaceId::Front, glasses_cells(r.face.eyes), c.accent));
            // Engsel di sisi kanan/kiri (baris mata).
            let y = eye_boxes(r.face.eyes)[0].1 + 1;
            out.push((
                "head",
                FaceId::Left,
                cells_row_cols(8, y as u32, &[0, 1]),
                c.accent,
            ));
            out.push((
                "head",
                FaceId::Right,
                cells_row_cols(8, y as u32, &[6, 7]),
                c.accent,
            ));
        }
        Accessory::Sunglasses => {
            out.push((
                "head",
                FaceId::Front,
                sunglasses_cells(r.face.eyes),
                c.accent,
            ));
            let y = eye_boxes(r.face.eyes)[0].1 + 1;
            out.push((
                "head",
                FaceId::Left,
                cells_row_cols(8, y as u32, &[0, 1]),
                c.accent,
            ));
            out.push((
                "head",
                FaceId::Right,
                cells_row_cols(8, y as u32, &[6, 7]),
                c.accent,
            ));
        }
        Accessory::Hat => {
            // Mahkota + pinggiran (brim) keliling.
            out.push(("head", FaceId::Top, cells_full(8, 8), c.base));
            for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                out.push(("head", id, cells_rows(8, &[0, 1]), c.base));
                out.push((
                    "head",
                    id,
                    cells_row_cols(8, 2, &[0, 1, 2, 3, 4, 5, 6, 7]),
                    c.accent,
                ));
            }
        }
        Accessory::Cap => {
            out.push(("head", FaceId::Top, cells_full(8, 8), c.base));
            out.push(("head", FaceId::Front, cells_rows(8, &[0, 1]), c.base));
            out.push(("head", FaceId::Back, cells_rows(8, &[0]), c.base));
            out.push(("head", FaceId::Left, cells_rows(8, &[0]), c.base));
            out.push(("head", FaceId::Right, cells_rows(8, &[0]), c.base));
            // Visor (bilah) di depan.
            out.push((
                "head",
                FaceId::Front,
                cells_row_cols(8, 2, &[0, 1, 2, 3, 4, 5, 6, 7]),
                c.accent,
            ));
        }
        Accessory::Headband => {
            for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                out.push(("head", id, cells_rows(8, &[2, 3]), c.accent));
            }
        }
        Accessory::Scarf => {
            // Syal melingkar di leher (body overlay).
            for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                out.push(("body", id, cells_rows(12, &[0]), c.base));
                out.push(("body", id, cells_rows(12, &[1]), c.accent));
            }
            // Simpul di depan.
            out.push((
                "body",
                FaceId::Front,
                cells_grid(8, &[2], &[3, 4]),
                c.accent,
            ));
        }
        Accessory::Mask => {
            // Masker MENUTUP mulut (diizinkan).
            out.push(("head", FaceId::Front, cells_rows(8, &[6, 7]), c.base));
            out.push(("head", FaceId::Left, cells_rows(8, &[5, 6, 7]), c.base));
            out.push(("head", FaceId::Right, cells_rows(8, &[5, 6, 7]), c.base));
            out.push((
                "head",
                FaceId::Front,
                cells_row_cols(8, 6, &[0, 7]),
                c.accent,
            ));
        }
    }
    out
}

/// Gambar aksesori ke layer luar.
pub fn draw_accessories(canvas: &mut Skin, r: &Recipe, c: &Colors, parts: &[PartDef]) {
    if r.accessory == Accessory::None {
        return;
    }
    let ctx = Ctx::new(r, c);
    // Syal memakai gate body (jacket); sisanya gate kepala.
    if r.accessory == Accessory::Scarf {
        if !r.overlay.parts.jacket {
            return;
        }
    } else if !r.overlay.parts.head {
        return;
    }
    for (pid, id, cells, color) in accessory_regions(r, &ctx) {
        let Some(part) = part_by(parts, PartLayer::Overlay, pid) else {
            continue;
        };
        ctx.paint(canvas, part, id, &cells, color);
    }
}

// ---------------------------------------------------------------------------
// Pakaian (jacket, hoodie, cloak, armor, shirt_layers, skirt, custom)
// ---------------------------------------------------------------------------

/// Lengan overlay sesuai sisi.
fn sleeve_part<'a>(parts: &'a [PartDef], left: bool) -> Option<&'a PartDef> {
    let id = if left { "left_arm" } else { "right_arm" };
    part_by(parts, PartLayer::Overlay, id)
}

/// Kaki overlay sesuai sisi.
fn pants_part<'a>(parts: &'a [PartDef], left: bool) -> Option<&'a PartDef> {
    let id = if left { "left_leg" } else { "right_leg" };
    part_by(parts, PartLayer::Overlay, id)
}

/// Gambar satu face penuh baris [row_from..=row_to] (kepala/badan memakai w=8).
fn paint_rows(
    ctx: &Ctx,
    canvas: &mut Skin,
    part: &PartDef,
    id: FaceId,
    w: u32,
    row_from: u32,
    row_to: u32,
    color: [u8; 3],
) {
    let rows: Vec<u32> = (row_from..=row_to).collect();
    ctx.paint(canvas, part, id, &cells_rows(w, &rows), color);
}

fn draw_sleeves(
    ctx: &Ctx,
    canvas: &mut Skin,
    r: &Recipe,
    parts: &[PartDef],
    plain_end: u32,
    accent_row: Option<u32>,
) {
    for (enabled, left) in [
        (r.overlay.parts.sleeve_right, false),
        (r.overlay.parts.sleeve_left, true),
    ] {
        if !enabled {
            continue;
        }
        let Some(part) = sleeve_part(parts, left) else {
            continue;
        };
        let w = part.dims[0];
        for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
            paint_rows(ctx, canvas, part, id, w, 0, plain_end, ctx.base);
            if let Some(row) = accent_row {
                if row <= 11 {
                    paint_rows(ctx, canvas, part, id, w, row, row, ctx.accent);
                }
            }
        }
    }
}

fn draw_plain_pants(ctx: &Ctx, canvas: &mut Skin, r: &Recipe, parts: &[PartDef]) {
    for (enabled, left) in [
        (r.overlay.parts.pants_right, false),
        (r.overlay.parts.pants_left, true),
    ] {
        if !enabled {
            continue;
        }
        let Some(part) = pants_part(parts, left) else {
            continue;
        };
        let w = part.dims[0];
        for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
            paint_rows(ctx, canvas, part, id, w, 0, 10, ctx.base);
            paint_rows(ctx, canvas, part, id, w, 0, 0, ctx.accent);
        }
    }
}

/// Gambar pakaian sesuai `overlay.style` + `overlay.parts`.
pub fn draw_clothing(canvas: &mut Skin, r: &Recipe, c: &Colors, parts: &[PartDef]) {
    if r.overlay.style == OverlayStyle::None {
        return;
    }
    let ctx = Ctx::new(r, c);
    let body = part_by(parts, PartLayer::Overlay, "body");
    let jacket_gate = r.overlay.parts.jacket;

    match r.overlay.style {
        OverlayStyle::None => {}
        OverlayStyle::Jacket => {
            if jacket_gate {
                if let Some(b) = body {
                    for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, b, id, 8, 0, 9, ctx.base);
                    }
                    // Kerah, resleting, kantong.
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_row_cols(8, 0, &[1, 2, 3, 4, 5, 6]),
                        ctx.accent,
                    );
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_grid(8, &(0u32..=9).collect::<Vec<_>>(), &[3, 4]),
                        ctx.accent,
                    );
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_grid(8, &[7], &[1, 2, 5, 6]),
                        ctx.accent,
                    );
                }
            }
            draw_sleeves(&ctx, canvas, r, parts, 10, Some(10));
            if r.overlay.parts.pants_left || r.overlay.parts.pants_right {
                draw_plain_pants(&ctx, canvas, r, parts);
            }
        }
        OverlayStyle::Hoodie => {
            if jacket_gate {
                if let Some(b) = body {
                    for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, b, id, 8, 0, 10, ctx.base);
                    }
                    // Tali hoodie.
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_grid(8, &[1, 2, 3], &[3, 4]),
                        ctx.accent,
                    );
                    // Kantong kanguru.
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_grid(8, &[7, 8], &[2, 3, 4, 5]),
                        ctx.accent,
                    );
                }
            }
            // Hood (tudung) menumpuk di punggung kepala.
            if r.overlay.parts.head {
                if let Some(h) = head_part(parts) {
                    ctx.paint(
                        canvas,
                        h,
                        FaceId::Back,
                        &cells_grid(8, &[2, 3, 4, 5, 6], &[1, 2, 3, 4, 5, 6]),
                        ctx.base,
                    );
                    ctx.paint(
                        canvas,
                        h,
                        FaceId::Left,
                        &cells_grid(8, &[2, 3], &[6, 7]),
                        ctx.base,
                    );
                    ctx.paint(
                        canvas,
                        h,
                        FaceId::Right,
                        &cells_grid(8, &[2, 3], &[0, 1]),
                        ctx.base,
                    );
                }
            }
            draw_sleeves(&ctx, canvas, r, parts, 10, None);
            if r.overlay.parts.pants_left || r.overlay.parts.pants_right {
                draw_plain_pants(&ctx, canvas, r, parts);
            }
        }
        OverlayStyle::Cloak => {
            if jacket_gate {
                if let Some(b) = body {
                    // Depan lebih pendek, belakang & sisi penuh.
                    paint_rows(&ctx, canvas, b, FaceId::Front, 8, 0, 7, ctx.base);
                    for id in [FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, b, id, 8, 0, 11, ctx.base);
                    }
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_grid(8, &[0], &[3, 4]),
                        ctx.accent,
                    );
                }
            }
            draw_sleeves(&ctx, canvas, r, parts, 11, None);
            if r.overlay.parts.pants_left || r.overlay.parts.pants_right {
                draw_plain_pants(&ctx, canvas, r, parts);
            }
        }
        OverlayStyle::Armor => {
            if jacket_gate {
                if let Some(b) = body {
                    for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, b, id, 8, 0, 11, ctx.base);
                    }
                    ctx.paint(canvas, b, FaceId::Top, &cells_full(8, 4), ctx.base);
                    // Dada + sabuk.
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_grid(8, &[2, 3, 4, 5], &[2, 3, 4, 5]),
                        ctx.accent,
                    );
                    ctx.paint(canvas, b, FaceId::Front, &cells_rows(8, &[6]), ctx.accent);
                }
            }
            // Bahu (pauldron) di lengan.
            for (enabled, left) in [
                (r.overlay.parts.sleeve_right, false),
                (r.overlay.parts.sleeve_left, true),
            ] {
                if !enabled {
                    continue;
                }
                if let Some(part) = sleeve_part(parts, left) {
                    let w = part.dims[0];
                    for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, part, id, w, 0, 4, ctx.base);
                        paint_rows(&ctx, canvas, part, id, w, 5, 5, ctx.accent);
                    }
                }
            }
            // Greaves + sepatu bot di kaki.
            for (enabled, left) in [
                (r.overlay.parts.pants_right, false),
                (r.overlay.parts.pants_left, true),
            ] {
                if !enabled {
                    continue;
                }
                if let Some(part) = pants_part(parts, left) {
                    for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, part, id, 4, 4, 11, ctx.base);
                        paint_rows(&ctx, canvas, part, id, 4, 7, 7, ctx.accent);
                    }
                }
            }
        }
        OverlayStyle::ShirtLayers => {
            if jacket_gate {
                if let Some(b) = body {
                    // Kemeja terbuka: strip kiri-kanan di depan, punggung & sisi penuh.
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_grid(8, &(0u32..=9).collect::<Vec<_>>(), &[0, 1, 6, 7]),
                        ctx.base,
                    );
                    for id in [FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, b, id, 8, 0, 9, ctx.base);
                    }
                    ctx.paint(
                        canvas,
                        b,
                        FaceId::Front,
                        &cells_grid(8, &(0u32..=9).collect::<Vec<_>>(), &[1, 6]),
                        ctx.accent,
                    );
                }
            }
            draw_sleeves(&ctx, canvas, r, parts, 4, Some(5));
            if r.overlay.parts.pants_left || r.overlay.parts.pants_right {
                draw_plain_pants(&ctx, canvas, r, parts);
            }
        }
        OverlayStyle::Skirt => {
            if jacket_gate {
                if let Some(b) = body {
                    for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, b, id, 8, 4, 11, ctx.base);
                        paint_rows(&ctx, canvas, b, id, 8, 4, 4, ctx.accent);
                    }
                }
            }
            if r.overlay.parts.pants_left || r.overlay.parts.pants_right {
                draw_plain_pants(&ctx, canvas, r, parts);
            }
        }
        OverlayStyle::Custom => {
            if jacket_gate {
                if let Some(b) = body {
                    for id in [FaceId::Front, FaceId::Back, FaceId::Left, FaceId::Right] {
                        paint_rows(&ctx, canvas, b, id, 8, 0, 9, ctx.base);
                        paint_rows(&ctx, canvas, b, id, 8, 0, 0, ctx.accent);
                    }
                }
            }
            draw_sleeves(&ctx, canvas, r, parts, 9, Some(10));
            if r.overlay.parts.pants_left || r.overlay.parts.pants_right {
                draw_plain_pants(&ctx, canvas, r, parts);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::parse_lenient;
    use crate::render::render_skin;

    #[test]
    fn jacket_meninggalkan_bawah_transparan() {
        let mut r = parse_lenient(r#"{"overlay":{"style":"jacket","enabled":true}}"#);
        crate::validate::sanitize(&mut r);
        let skin = render_skin(&r);
        // Body overlay front = (20, 36, 8, 12); baris terakhir (v=11) -> y=47.
        let px = skin.get(24, 47);
        assert_eq!(px[3], 0, "bagian bawah jaket harus transparan");
        // Baris atas (v=0 -> y=36) harus terisi.
        assert_eq!(skin.get(24, 36)[3], 255);
    }
}
