//! Test integrasi skin-core: UV, determinisme, validasi, simetri, layer luar.

use skin_core::recipe::{parse_lenient, Mode, Recipe};
use skin_core::uv::{parts_for, ArmWidth, FaceId, PartLayer};
use skin_core::{box_uv_map, export_png, render_skin, sanitize, Skin};
use std::collections::HashSet;

fn rect(face: skin_core::uv::Face) -> (i32, i32, u32, u32) {
    (face.x, face.y, face.w, face.h)
}

fn part<'a>(
    parts: &'a [skin_core::uv::PartDef],
    layer: PartLayer,
    id: &str,
) -> &'a skin_core::uv::PartDef {
    parts
        .iter()
        .find(|p| p.layer == layer && p.id == id)
        .unwrap_or_else(|| panic!("part {id:?} harus ada"))
}

/// Semua texel milik satu face.
fn face_texels(face: skin_core::uv::Face) -> HashSet<(i32, i32)> {
    let mut s = HashSet::new();
    for v in 0..face.h {
        for u in 0..face.w {
            s.insert(face.texel(u, v));
        }
    }
    s
}

fn region_texels(parts: &[skin_core::uv::PartDef], layer: PartLayer) -> HashSet<(i32, i32)> {
    let mut s = HashSet::new();
    for p in parts.iter().filter(|p| p.layer == layer) {
        for (_, f) in p.uv.faces() {
            s.extend(face_texels(f));
        }
    }
    s
}

// ---------------------------------------------------------------------------
// 1. box_uv benar untuk semua 12 bagian (dasar + luar), termasuk slim
// ---------------------------------------------------------------------------

#[test]
fn box_uv_semua_bagian_klasik() {
    let parts = parts_for(ArmWidth::Classic);
    assert_eq!(parts.len(), 12);

    let p = part(&parts, PartLayer::Base, "head");
    assert_eq!(rect(p.uv.top), (8, 0, 8, 8));
    assert_eq!(rect(p.uv.bottom), (16, 0, 8, 8));
    assert_eq!(rect(p.uv.right), (0, 8, 8, 8));
    assert_eq!(rect(p.uv.front), (8, 8, 8, 8));
    assert_eq!(rect(p.uv.left), (16, 8, 8, 8));
    assert_eq!(rect(p.uv.back), (24, 8, 8, 8));

    let p = part(&parts, PartLayer::Base, "body");
    assert_eq!(rect(p.uv.top), (20, 16, 8, 4));
    assert_eq!(rect(p.uv.bottom), (28, 16, 8, 4));
    assert_eq!(rect(p.uv.right), (16, 20, 4, 12));
    assert_eq!(rect(p.uv.front), (20, 20, 8, 12));
    assert_eq!(rect(p.uv.left), (28, 20, 4, 12));
    assert_eq!(rect(p.uv.back), (32, 20, 8, 12));

    let p = part(&parts, PartLayer::Base, "right_arm");
    assert_eq!(rect(p.uv.front), (44, 20, 4, 12));
    assert_eq!(rect(p.uv.back), (52, 20, 4, 12));
    assert_eq!(rect(p.uv.right), (40, 20, 4, 12));

    let p = part(&parts, PartLayer::Base, "left_arm");
    assert_eq!(rect(p.uv.front), (36, 52, 4, 12));
    assert_eq!(rect(p.uv.back), (44, 52, 4, 12));
    assert_eq!(rect(p.uv.right), (32, 52, 4, 12));

    let p = part(&parts, PartLayer::Base, "right_leg");
    assert_eq!(rect(p.uv.front), (4, 20, 4, 12));
    assert_eq!(rect(p.uv.back), (12, 20, 4, 12));

    let p = part(&parts, PartLayer::Base, "left_leg");
    assert_eq!(rect(p.uv.front), (20, 52, 4, 12));
    assert_eq!(rect(p.uv.back), (28, 52, 4, 12));

    // Layer luar
    let p = part(&parts, PartLayer::Overlay, "head");
    assert_eq!(rect(p.uv.top), (40, 0, 8, 8));
    assert_eq!(rect(p.uv.front), (40, 8, 8, 8));
    assert_eq!(rect(p.uv.back), (56, 8, 8, 8));
    assert_eq!(rect(p.uv.right), (32, 8, 8, 8));

    let p = part(&parts, PartLayer::Overlay, "body");
    assert_eq!(rect(p.uv.front), (20, 36, 8, 12));
    assert_eq!(rect(p.uv.back), (32, 36, 8, 12));
    assert_eq!(rect(p.uv.top), (20, 32, 8, 4));

    let p = part(&parts, PartLayer::Overlay, "right_arm");
    assert_eq!(rect(p.uv.front), (44, 36, 4, 12));
    assert_eq!(rect(p.uv.right), (40, 36, 4, 12));

    let p = part(&parts, PartLayer::Overlay, "left_arm");
    assert_eq!(rect(p.uv.front), (52, 52, 4, 12));
    assert_eq!(rect(p.uv.right), (48, 52, 4, 12));

    let p = part(&parts, PartLayer::Overlay, "right_leg");
    assert_eq!(rect(p.uv.front), (4, 36, 4, 12));
    assert_eq!(rect(p.uv.back), (12, 36, 4, 12));

    let p = part(&parts, PartLayer::Overlay, "left_leg");
    assert_eq!(rect(p.uv.front), (4, 52, 4, 12));
    assert_eq!(rect(p.uv.right), (0, 52, 4, 12));
}

#[test]
fn box_uv_lengan_slim_lebar_3() {
    let parts = parts_for(ArmWidth::Slim);
    let p = part(&parts, PartLayer::Base, "right_arm");
    assert_eq!(p.dims[0], 3);
    assert_eq!(rect(p.uv.front), (44, 20, 3, 12));
    assert_eq!(rect(p.uv.right), (40, 20, 4, 12)); // kedalaman tetap 4
    assert_eq!(rect(p.uv.left), (47, 20, 4, 12));
    assert_eq!(rect(p.uv.back), (51, 20, 3, 12));
    assert_eq!(rect(p.uv.top), (44, 16, 3, 4));

    let p = part(&parts, PartLayer::Base, "left_arm");
    assert_eq!(rect(p.uv.front), (36, 52, 3, 12));
    assert_eq!(rect(p.uv.back), (43, 52, 3, 12));

    let p = part(&parts, PartLayer::Overlay, "right_arm");
    assert_eq!(rect(p.uv.front), (44, 36, 3, 12));
    let p = part(&parts, PartLayer::Overlay, "left_arm");
    assert_eq!(rect(p.uv.front), (52, 52, 3, 12));

    // Tidak ada face yang keluar dari kanvas 64x64.
    for p in &parts {
        for (_, f) in p.uv.faces() {
            assert!(f.x >= 0 && f.y >= 0);
            assert!(f.x + f.w as i32 <= 64 && f.y + f.h as i32 <= 64);
        }
    }
}

#[test]
fn box_uv_map_json_lengkap() {
    for model in ["classic", "slim"] {
        let v = box_uv_map(model);
        for layer in ["base", "overlay"] {
            for id in [
                "head",
                "body",
                "right_arm",
                "left_arm",
                "right_leg",
                "left_leg",
            ] {
                let faces = &v[layer][id];
                for f in ["top", "bottom", "right", "front", "left", "back"] {
                    assert!(
                        faces[f].as_array().map(|a| a.len() == 4).unwrap_or(false),
                        "{model}/{layer}/{id}/{f}"
                    );
                }
            }
        }
    }
    let slim_front_w = box_uv_map("slim")["base"]["right_arm"]["front"][2]
        .as_u64()
        .unwrap_or(0);
    assert_eq!(slim_front_w, 3);
}

// ---------------------------------------------------------------------------
// 2. Determinisme: seed sama -> byte identik
// ---------------------------------------------------------------------------

#[test]
fn render_deterministik() {
    let mut r = Recipe {
        seed: 987654321,
        mode: Mode::Camo,
        hair: skin_core::recipe::HairCfg {
            style: skin_core::recipe::HairStyle::Long,
            ..Default::default()
        },
        overlay: skin_core::recipe::OverlayCfg {
            style: skin_core::recipe::OverlayStyle::Hoodie,
            ..Default::default()
        },
        accessory: skin_core::recipe::Accessory::Glasses,
        ..Default::default()
    };

    let a = render_skin(&r);
    let b = render_skin(&r);
    assert_eq!(a.rgba, b.rgba, "render identik untuk resep & seed sama");
    assert_eq!(a.width, 64);
    assert_eq!(a.height, 64);
    assert_eq!(a.rgba.len(), 64 * 64 * 4);

    // Seed berbeda boleh berbeda (camo bergantung seed).
    let mut r2 = r.clone();
    r2.seed = 1;
    let c = render_skin(&r2);
    assert_ne!(a.rgba, c.rgba, "seed berbeda menghasilkan hasil berbeda");
}

// ---------------------------------------------------------------------------
// 3. Resep rusak tidak panic -> skin valid setelah sanitize
// ---------------------------------------------------------------------------

#[test]
fn resep_rusak_tidak_panic() {
    let samples = [
        // warna rusak
        r###"{"palette":["bukan-warna","##","x"],"skin_tone":"??","mode":"outfit"}"###,
        // grid salah ukuran + indeks di luar palet
        r##"{"pixels":{"palette":["#000000"],"base":{"head_front":[[1,2],[3]],"body_front":[[9,9]]}}"##,
        // enum aneh + tipe salah
        r#"{"model":"isometric","mode":"hologram","accessory":42,"shading":{"strength":"besar"}}"#,
        // seed aneh
        r#"{"seed":-99,"split":{"zigzag":0,"glitch":9999,"scatter":-5}}"#,
        // JSON kosong -> default
        r#"{}"#,
    ];
    for s in samples {
        let mut r = parse_lenient(s);
        sanitize(&mut r);
        let skin = render_skin(&r);
        assert_eq!(skin.rgba.len(), 64 * 64 * 4, "input: {s}");
        assert!(
            skin.rgba.chunks(4).any(|p| p[3] > 0),
            "harus ada piksel terlihat: {s}"
        );
        assert!(!export_png(&skin).is_empty(), "PNG valid: {s}");
    }
}

#[test]
fn parse_lenient_json_korup() {
    let r = parse_lenient("{{{{ bukan json");
    let skin = render_skin(&r);
    assert_eq!(skin.rgba.len(), 64 * 64 * 4);
}

// ---------------------------------------------------------------------------
// 4. Simetri lengan/kaki di mode gradient
// ---------------------------------------------------------------------------

#[test]
fn simetri_lengan_kaki_gradient() {
    let r = Recipe::default();
    let skin = render_skin(&r);
    let parts = parts_for(ArmWidth::Classic);

    for (right_id, left_id) in [("right_arm", "left_arm"), ("right_leg", "left_leg")] {
        let pr = part(&parts, PartLayer::Base, right_id);
        let pl = part(&parts, PartLayer::Base, left_id);
        for fid in [FaceId::Front, FaceId::Back] {
            let fr = pr.uv.face(fid);
            let fl = pl.uv.face(fid);
            assert_eq!(fr.w, fl.w, "lebar face harus sama");
            for v in 0..fr.h {
                for u in 0..fr.w {
                    let a = fr.texel(u, v);
                    let b = fl.texel(fl.w - 1 - u, v);
                    assert_eq!(
                        skin.get(a.0, a.1),
                        skin.get(b.0, b.1),
                        "{right_id}/{left_id}/{fid:?} v={v} u={u}"
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Mode split: depan & belakang konsisten
// ---------------------------------------------------------------------------

#[test]
fn split_depan_belakang_konsisten() {
    let mut r = parse_lenient(
        r##"{"mode":"split","shading":{"enabled":false},
            "palette":["#FF0000","#00FF00","#0000FF"],
            "split":{"side":"left","base_color":"#FFFFFF","glitch":0,"zigzag":2,"scatter":0}}"##,
    );
    sanitize(&mut r);
    let skin = render_skin(&r);
    let parts = parts_for(ArmWidth::Classic);
    let white = [255u8, 255, 255, 255];
    let pattern: [[u8; 3]; 3] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
    // Area wajah (mata/mulut/cincin outline) dikecualikan karena memang
    // ditulis oleh langkah wajah setelah layer dasar.
    let eyes: Vec<(u8, u8)> = skin_core::render::eye_cells(r.face.eyes);
    let (mouth, teeth) = skin_core::render::mouth_cells(r.face.mouth);
    let is_face_cell = |u: u32, v: u32| -> bool {
        eyes.contains(&(u as u8, v as u8))
            || mouth.contains(&(u as u8, v as u8))
            || teeth.contains(&(u as u8, v as u8))
            || skin_core::render::is_eye_ring(r.face.eyes, u as i32, v as i32)
    };

    for p in parts.iter().filter(|p| p.layer == PartLayer::Base) {
        for (fid, face) in p.uv.faces() {
            for v in 0..face.h {
                for u in 0..face.w {
                    if p.id == "head" && fid == FaceId::Front && is_face_cell(u, v) {
                        continue;
                    }
                    let (x, y) = face.texel(u, v);
                    let w = skin_core::uv::world_at(p, fid, u, v);
                    let expect_base = skin_core::render::split_is_base_side(&r, w[0], w[1], w[2]);
                    let px = skin.get(x, y);
                    if expect_base {
                        assert_eq!(px, white, "{} {fid:?} ({u},{v})", p.id);
                    } else {
                        assert!(
                            pattern.contains(&[px[0], px[1], px[2]]),
                            "{} {fid:?} ({u},{v}) -> {px:?}",
                            p.id
                        );
                    }
                }
            }
        }
        // Konsistensi depan-belakang: kolom x yang sama -> sisi yang sama.
        let back = p.uv.face(FaceId::Back);
        for v in 0..back.h {
            for u in 0..back.w {
                let wb = skin_core::uv::world_at(p, FaceId::Back, u, v);
                let wf = skin_core::uv::world_at(p, FaceId::Front, back.w - 1 - u, v);
                assert_eq!(
                    skin_core::render::split_is_base_side(&r, wb[0], wb[1], wb[2]),
                    skin_core::render::split_is_base_side(&r, wf[0], wf[1], wf[2]),
                    "{} depan-belakang x sama",
                    p.id
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Piksel layer luar yang transparan tetap alpha 0
// ---------------------------------------------------------------------------

#[test]
fn overlay_transparan_tetap_alpha_0() {
    let mut r = parse_lenient(r#"{"overlay":{"enabled":true,"style":"jacket"}}"#);
    sanitize(&mut r);
    let skin = render_skin(&r);

    // Area di luar semua box (pojok kiri atas) tetap transparan.
    assert_eq!(skin.get(0, 0)[3], 0);
    // Body overlay front (20,36,8,12): baris bawah jaket (v=11) transparan.
    assert_eq!(skin.get(24, 47)[3], 0);
    // Baris atas jaket terisi dengar alpha penuh.
    assert_eq!(skin.get(24, 36)[3], 255);

    // Overlay dimatikan -> seluruh area layer luar transparan.
    let mut r2 = r.clone();
    r2.overlay.enabled = false;
    let skin2 = render_skin(&r2);
    let parts = parts_for(ArmWidth::Classic);
    let ov = region_texels(&parts, PartLayer::Overlay);
    for (x, y) in ov {
        assert_eq!(skin2.get(x, y)[3], 0, "overlay mati ({x},{y})");
    }

    // Alpha overlay dihormati.
    let mut r3 = r.clone();
    r3.overlay.alpha = 128;
    let skin3 = render_skin(&r3);
    assert_eq!(skin3.get(24, 36)[3], 128);
}

// ---------------------------------------------------------------------------
// 7. Rambut & jenggot hanya menulis ke area overlay kepala
// ---------------------------------------------------------------------------

#[test]
fn rambut_dan_jenggot_hanya_overlay_kepala() {
    let base = parse_lenient(r#"{"hair":{"style":"none"},"facial_hair":{"style":"none"}}"#);
    let parts = parts_for(ArmWidth::Classic);
    let head_ov = region_texels(&parts, PartLayer::Overlay)
        .into_iter()
        .filter(|(x, y)| {
            // hanya rect kepala overlay
            let p = part(&parts, PartLayer::Overlay, "head");
            p.uv.faces().iter().any(|(_, f)| f.contains(*x, *y))
        })
        .collect::<HashSet<_>>();
    let base_all = region_texels(&parts, PartLayer::Base);

    for style in [
        skin_core::recipe::HairStyle::Short,
        skin_core::recipe::HairStyle::Spiky,
        skin_core::recipe::HairStyle::Slicked,
        skin_core::recipe::HairStyle::Mohawk,
        skin_core::recipe::HairStyle::Bun,
        skin_core::recipe::HairStyle::Long,
    ] {
        for fstyle in [
            skin_core::recipe::FacialHairStyle::Stubble,
            skin_core::recipe::FacialHairStyle::Mustache,
            skin_core::recipe::FacialHairStyle::Beard,
            skin_core::recipe::FacialHairStyle::Goatee,
        ] {
            let mut a = base.clone();
            a.hair.style = style;
            a.facial_hair.style = fstyle;
            let sa = render_skin(&a);
            let sb = render_skin(&base);
            let mut changed = HashSet::new();
            for y in 0..64 {
                for x in 0..64 {
                    if sa.get(x, y) != sb.get(x, y) {
                        changed.insert((x, y));
                    }
                }
            }
            assert!(!changed.is_empty(), "harus ada piksel yang berubah");
            for t in &changed {
                assert!(
                    !base_all.contains(t),
                    "{style:?}/{fstyle:?} menulis ke layer dasar: {t:?}"
                );
            }
            if style != skin_core::recipe::HairStyle::Long {
                for t in &changed {
                    assert!(
                        head_ov.contains(t),
                        "{style:?}/{fstyle:?} di luar area overlay kepala: {t:?}"
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Ekspor & util lain
// ---------------------------------------------------------------------------

#[test]
fn export_png_header_valid() {
    let skin = render_skin(&Recipe::default());
    let png = export_png(&skin);
    assert!(png.len() > 8);
    assert_eq!(
        &png[0..8],
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
    );
}

#[test]
fn skin_from_rgba_menolak_ukuran_salah() {
    let s = Skin::from_rgba(&[0u8; 10]);
    assert_eq!(s.rgba.len(), 64 * 64 * 4);
    let good = vec![1u8; 64 * 64 * 4];
    let s2 = Skin::from_rgba(&good);
    assert_eq!(s2.rgba.len(), 64 * 64 * 4);
    assert_eq!(s2.rgba[0], 1);
}

#[test]
fn warnings_tidak_panic() {
    let r = Recipe {
        accessory: skin_core::recipe::Accessory::Mask,
        ..Default::default()
    };
    let w = skin_core::warnings_json(&r);
    assert!(w.contains("menutupi"));
    let w2 = skin_core::warnings_json(&Recipe::default());
    assert!(w2.starts_with('['));
}
