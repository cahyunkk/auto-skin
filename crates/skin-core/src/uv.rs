//! Koordinat UV kotak Minecraft (64x64) — SATU-SATUNYA sumber koordinat.
//!
//! Renderer, editor, validasi, dan preview 3D semuanya memakai fungsi
//! [`box_uv`] sehingga tidak ada koordinat UV yang ditulis manual berulang.
//!
//! Tata letak kotak Minecraft (origin = pojok kiri atas blok UV):
//!
//! ```text
//!   baris atas : [ atas (w x d) ][ bawah (w x d) ]
//!   baris bawah: [ kanan (d x h) ][ depan (w x h) ][ kiri (d x h) ][ belakang (w x h) ]
//! ```

/// Sisi sebuah kotak di peta UV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Face {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Face {
    /// Buat face baru.
    pub fn new(x: i32, y: i32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    /// Apakah piksel (px,py) berada di dalam face ini?
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x
            && py >= self.y
            && px < self.x + self.w as i32
            && py < self.y + self.h as i32
    }

    /// Posisi texel (u,v) face ini di kanvas 64x64.
    pub fn texel(&self, u: u32, v: u32) -> (i32, i32) {
        (self.x + u as i32, self.y + v as i32)
    }

    /// Apakah (u,v) berada di dalam face (untuk batas loop aman)?
    pub fn in_bounds(&self, u: u32, v: u32) -> bool {
        u < self.w && v < self.h
    }
}

/// Enam sisi sebuah kotak karakter di peta UV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxUv {
    pub top: Face,
    pub bottom: Face,
    pub right: Face,
    pub front: Face,
    pub left: Face,
    pub back: Face,
}

/// Sisi kotak (untuk iterasi dan world-mapping).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceId {
    Top,
    Bottom,
    /// Sisi "kanan" pada UV (sisi -x karakter).
    Right,
    Front,
    /// Sisi "kiri" pada UV (sisi +x karakter).
    Left,
    Back,
}

impl FaceId {
    /// Semua sisi dalam urutan tetap (atas, bawah, kanan, depan, kiri, belakang).
    pub const ALL: [FaceId; 6] = [
        FaceId::Top,
        FaceId::Bottom,
        FaceId::Right,
        FaceId::Front,
        FaceId::Left,
        FaceId::Back,
    ];
}

impl BoxUv {
    /// Ambil face berdasarkan id.
    pub fn face(&self, id: FaceId) -> Face {
        match id {
            FaceId::Top => self.top,
            FaceId::Bottom => self.bottom,
            FaceId::Right => self.right,
            FaceId::Front => self.front,
            FaceId::Left => self.left,
            FaceId::Back => self.back,
        }
    }

    /// Enam face + id-nya.
    pub fn faces(&self) -> [(FaceId, Face); 6] {
        [
            (FaceId::Top, self.top),
            (FaceId::Bottom, self.bottom),
            (FaceId::Right, self.right),
            (FaceId::Front, self.front),
            (FaceId::Left, self.left),
            (FaceId::Back, self.back),
        ]
    }

    /// Semua face sebagai rect (x,y,w,h) untuk serialisasi JSON.
    pub fn to_rects(&self) -> [([i32; 4], &'static str); 6] {
        [
            ([self.top.x, self.top.y, self.top.w as i32, self.top.h as i32], "top"),
            (
                [
                    self.bottom.x,
                    self.bottom.y,
                    self.bottom.w as i32,
                    self.bottom.h as i32,
                ],
                "bottom",
            ),
            (
                [
                    self.right.x,
                    self.right.y,
                    self.right.w as i32,
                    self.right.h as i32,
                ],
                "right",
            ),
            (
                [
                    self.front.x,
                    self.front.y,
                    self.front.w as i32,
                    self.front.h as i32,
                ],
                "front",
            ),
            (
                [
                    self.left.x,
                    self.left.y,
                    self.left.w as i32,
                    self.left.h as i32,
                ],
                "left",
            ),
            (
                [
                    self.back.x,
                    self.back.y,
                    self.back.w as i32,
                    self.back.h as i32,
                ],
                "back",
            ),
        ]
    }
}

/// Susun UV sebuah kotak berdimensi `w x h x d` dengan origin (ox, oy).
///
/// Ini satu-satunya tempat koordinat UV dihitung.
pub fn box_uv(ox: i32, oy: i32, w: u32, h: u32, d: u32) -> BoxUv {
    let (w_i, h_i, d_i) = (w as i32, h as i32, d as i32);
    BoxUv {
        top: Face::new(ox + d_i, oy, w, d),
        bottom: Face::new(ox + d_i + w_i, oy, w, d),
        right: Face::new(ox, oy + d_i, d, h),
        front: Face::new(ox + d_i, oy + d_i, w, h),
        left: Face::new(ox + d_i + w_i, oy + d_i, d, h),
        back: Face::new(ox + d_i + w_i + d_i, oy + d_i, w, h),
    }
}

/// Model lengan: classic (4 px) atau slim (3 px).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmWidth {
    Classic,
    Slim,
}

impl ArmWidth {
    pub fn px(self) -> u32 {
        match self {
            ArmWidth::Classic => 4,
            ArmWidth::Slim => 3,
        }
    }
}

/// Satu bagian karakter: kotak UV + posisi/dimensi dunia 3D.
///
/// Posisi dunia (satuan piksel):
/// - x: makin ke kanan layar saat melihat dari depan; karakter kanan = x kecil
/// - y: 0 di puncak kepala, 31 di ujung kaki (kepala 0-7, badan 8-19, kaki 20-31)
/// - z: 0 = belakang, d-1 = depan
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartDef {
    pub id: &'static str,
    pub layer: PartLayer,
    pub uv: BoxUv,
    /// Origin kotak di dunia 3D.
    pub world: [i32; 3],
    /// Dimensi kotak (w, h, d) dalam piksel.
    pub dims: [u32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartLayer {
    Base,
    Overlay,
}

/// Daftar bagian karakter sesuai model lengan (classic/slim).
///
/// Urutan tetap: kepala, badan, lengan kanan, lengan kiri, kaki kanan, kaki kiri.
pub fn parts_for(arm: ArmWidth) -> Vec<PartDef> {
    let aw = arm.px();
    vec![
        // ---- LAYER DASAR ----
        PartDef {
            id: "head",
            layer: PartLayer::Base,
            uv: box_uv(0, 0, 8, 8, 8),
            world: [0, 0, 0],
            dims: [8, 8, 8],
        },
        PartDef {
            id: "body",
            layer: PartLayer::Base,
            uv: box_uv(16, 16, 8, 12, 4),
            world: [0, 8, 0],
            dims: [8, 12, 4],
        },
        PartDef {
            id: "right_arm",
            layer: PartLayer::Base,
            uv: box_uv(40, 16, aw, 12, 4),
            world: [-4, 8, 0],
            dims: [aw, 12, 4],
        },
        PartDef {
            id: "left_arm",
            layer: PartLayer::Base,
            uv: box_uv(32, 48, aw, 12, 4),
            world: [8, 8, 0],
            dims: [aw, 12, 4],
        },
        PartDef {
            id: "right_leg",
            layer: PartLayer::Base,
            uv: box_uv(0, 16, 4, 12, 4),
            world: [0, 20, 0],
            dims: [4, 12, 4],
        },
        PartDef {
            id: "left_leg",
            layer: PartLayer::Base,
            uv: box_uv(16, 48, 4, 12, 4),
            world: [4, 20, 0],
            dims: [4, 12, 4],
        },
        // ---- LAYER LUAR (OVERLAY) ----
        PartDef {
            id: "head",
            layer: PartLayer::Overlay,
            uv: box_uv(32, 0, 8, 8, 8),
            world: [0, 0, 0],
            dims: [8, 8, 8],
        },
        PartDef {
            id: "body",
            layer: PartLayer::Overlay,
            uv: box_uv(16, 32, 8, 12, 4),
            world: [0, 8, 0],
            dims: [8, 12, 4],
        },
        PartDef {
            id: "right_arm",
            layer: PartLayer::Overlay,
            uv: box_uv(40, 32, aw, 12, 4),
            world: [-4, 8, 0],
            dims: [aw, 12, 4],
        },
        PartDef {
            id: "left_arm",
            layer: PartLayer::Overlay,
            uv: box_uv(48, 48, aw, 12, 4),
            world: [8, 8, 0],
            dims: [aw, 12, 4],
        },
        PartDef {
            id: "right_leg",
            layer: PartLayer::Overlay,
            uv: box_uv(0, 32, 4, 12, 4),
            world: [0, 20, 0],
            dims: [4, 12, 4],
        },
        PartDef {
            id: "left_leg",
            layer: PartLayer::Overlay,
            uv: box_uv(0, 48, 4, 12, 4),
            world: [4, 20, 0],
            dims: [4, 12, 4],
        },
    ]
}

/// Posisi texel (u,v) pada face `id` dalam koordinat dunia 3D.
///
/// Pemetaan ini yang membuat gradasi/split nyambung antar sisi.
pub fn world_at(part: &PartDef, id: FaceId, u: u32, v: u32) -> [i32; 3] {
    let [ox, oy, oz] = part.world;
    let [w, h, d] = [part.dims[0] as i32, part.dims[1] as i32, part.dims[2] as i32];
    let (u, v) = (u as i32, v as i32);
    match id {
        // Depan menghadap +z (z terbesar).
        FaceId::Front => [ox + u, oy + v, oz + d - 1],
        // Belakang menghadap -z; dilihat dari belakang u berlawanan arah x.
        FaceId::Back => [ox + w - 1 - u, oy + v, oz],
        // Sisi UV "kanan" = sisi -x karakter; u menyusur +z.
        FaceId::Right => [ox, oy + v, oz + u],
        // Sisi UV "kiri" = sisi +x karakter; u menyusur -z.
        FaceId::Left => [ox + w - 1, oy + v, oz + d - 1 - u],
        // Atas: u menyusur +x, v menyusur +z.
        FaceId::Top => [ox + u, oy, oz + v],
        // Bawah: u menyusur -x, v menyusur +z.
        FaceId::Bottom => [ox + w - 1 - u, oy + h - 1, oz + v],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects(b: &BoxUv) -> Vec<([i32; 4], &'static str)> {
        b.to_rects()
            .iter()
            .map(|(r, n)| (*r, *n))
            .collect()
    }

    #[test]
    fn box_uv_head_klasik() {
        let b = box_uv(0, 0, 8, 8, 8);
        assert_eq!(b.top, Face::new(8, 0, 8, 8));
        assert_eq!(b.bottom, Face::new(16, 0, 8, 8));
        assert_eq!(b.right, Face::new(0, 8, 8, 8));
        assert_eq!(b.front, Face::new(8, 8, 8, 8));
        assert_eq!(b.left, Face::new(16, 8, 8, 8));
        assert_eq!(b.back, Face::new(24, 8, 8, 8));
    }

    #[test]
    fn box_uv_tanpa_tumpang_tindih Antar_face() {
        let b = box_uv(16, 16, 8, 12, 4);
        let mut cells: Vec<(i32, i32)> = Vec::new();
        for (_, f) in b.faces() {
            for v in 0..f.h {
                for u in 0..f.w {
                    cells.push(f.texel(u, v));
                }
            }
        }
        let before = cells.len();
        cells.sort();
        cells.dedup();
        assert_eq!(before, cells.len(), "face tidak boleh tumpang tindih");
        assert_eq!(before, 2 * (8 * 4 + 8 * 12 + 4 * 12) - (8 * 4) * 0 + 0 - 0);
        // total texel kotak = 2*(wd + wh + dh) = 2*(32 + 96 + 48) = 352
        assert_eq!(before, 2 * (8 * 4 + 8 * 12 + 4 * 12));
    }

    #[test]
    fn face_rects_dalam_batas_64() {
        for arm in [ArmWidth::Classic, ArmWidth::Slim] {
            for p in parts_for(arm) {
                for (f, name) in p.uv.to_rects().iter().map(|(r, n)| (r, *n)) {
                    let [x, y, w, h] = *f;
                    assert!(x >= 0 && y >= 0, "{}/{}", p.id, name);
                    assert!(x + w <= 64 && y + h <= 64, "{}/{}", p.id, name);
                }
            }
        }
    }

    #[test]
    fn world_at_sisi_depan_belakang() {
        let parts = parts_for(ArmWidth::Classic);
        let head = &parts[0];
        assert_eq!(world_at(head, FaceId::Front, 0, 0), [0, 0, 7]);
        assert_eq!(world_at(head, FaceId::Back, 0, 0), [7, 0, 0]);
        assert_eq!(world_at(head, FaceId::Right, 0, 0), [0, 0, 0]);
        assert_eq!(world_at(head, FaceId::Left, 7, 0), [7, 0, 0]);
        assert_eq!(world_at(head, FaceId::Top, 0, 0), [0, 0, 0]);
        assert_eq!(world_at(head, FaceId::Bottom, 0, 7), [7, 7, 0]);
    }

    #[test]
    fn rects_helper_konsisten() {
        let b = box_uv(32, 0, 8, 8, 8);
        assert_eq!(rects(&b).len(), 6);
    }
}
