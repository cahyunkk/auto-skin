//! # skin-core
//!
//! Library renderer skin Minecraft Java Edition 64x64 dengan DUKUNGAN PENUH
//! layer luar (overlay) 3D. Satu kode dipakai di browser (WASM) dan server
//! (native) sehingga hasil render identik.
//!
//! - [`recipe::Recipe`] — skema JSON resep (kontrak AI <-> renderer)
//! - [`validate::sanitize`] — perbaikan resep rusak tanpa panic
//! - [`render::render_skin`] — render resep -> RGBA 64x64
//! - [`uv::box_uv`] — SATU-SATUNYA sumber koordinat UV
//! - [`render::export_png`] — ekspor PNG tanpa dependensi native
//! - [`export_pillow_script`] — script Python Pillow setara

#![forbid(unsafe_code)]

pub mod hair;
pub mod overlay;
pub mod prng;
pub mod recipe;
pub mod render;
pub mod uv;
pub mod validate;

pub use recipe::Recipe;
pub use render::{export_png, render_skin, Skin};
pub use validate::sanitize;

use serde_json::{json, Value};
use uv::{parts_for, ArmWidth, PartLayer};

/// Error library (thiserror).
#[derive(Debug, thiserror::Error)]
pub enum SkinError {
    #[error("JSON resep tidak valid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("encoding PNG gagal")]
    Png,
}

/// Peta UV semua bagian (dasar + overlay) sebagai JSON — dipakai preview 3D
/// dan tab UV di frontend. Hanya koordinat dari [`uv::box_uv`].
pub fn box_uv_map(model: &str) -> Value {
    let arm = if model == "slim" {
        ArmWidth::Slim
    } else {
        ArmWidth::Classic
    };
    let mut base = serde_json::Map::new();
    let mut overlay = serde_json::Map::new();
    for part in parts_for(arm) {
        let mut faces = serde_json::Map::new();
        for (rect, name) in part.uv.to_rects() {
            faces.insert(
                name.to_string(),
                json!([rect[0], rect[1], rect[2], rect[3]]),
            );
        }
        let target = if part.layer == PartLayer::Base {
            &mut base
        } else {
            &mut overlay
        };
        target.insert(part.id.to_string(), Value::Object(faces));
    }
    json!({ "base": base, "overlay": overlay })
}

/// Peringatan validasi sebagai JSON array of string.
pub fn warnings_json(recipe: &Recipe) -> String {
    let mut r = recipe.clone();
    sanitize(&mut r);
    let list: Vec<String> = validate::warnings(&r);
    json!(list).to_string()
}

// ---------------------------------------------------------------------------
// Export script Python/Pillow setara
// ---------------------------------------------------------------------------

/// Generate script Python (Pillow) yang MEREPRODUKSI skin yang sama persis
/// dari resep yang sama: `python3 script.py [out.png]`.
pub fn export_pillow_script(recipe: &Recipe) -> String {
    let mut r = recipe.clone();
    sanitize(&mut r);
    let json = serde_json::to_string(&r).unwrap_or_else(|_| "{}".to_string());
    PILLAR_TEMPLATE.replace("__RECIPE_JSON__", &json)
}

const PILLAR_TEMPLATE: &str = r##"#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""SkinLab AI - renderer setara (Python/Pillow) untuk skin 64x64.

Script ini dihasilkan dari resep JSON dan mereproduksi hasil render
crate Rust `skin-core` secara identik (mode, wajah, rambut, aksesori,
pakaian layer luar, grid pixels, shading).

Pakai:
    pip install pillow
    python3 skinlab_export.py [output.png]
"""
import json
import sys

from PIL import Image

RECIPE = json.loads(r'''__RECIPE_JSON__''')
SIZE = 64
M32 = 0xFFFFFFFF
FACES = ["top", "bottom", "right", "front", "left", "back"]

# ---------------------------------------------------------------- util warna
def hexc(s, fb=(0, 0, 0)):
    s = str(s)
    if len(s) == 7 and s[0] == "#" and all(c in "0123456789abcdefABCDEF" for c in s[1:]):
        return (int(s[1:3], 16), int(s[3:5], 16), int(s[5:7], 16))
    return fb


def mix(a, b, t):
    t = 0.0 if t < 0 else (1.0 if t > 1 else t)
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def scale(c, f):
    return tuple(max(0, min(255, round(v * f))) for v in c)


def dominant(pal):
    if not pal:
        return (0, 0, 0)
    best, best_count = pal[0], 0
    for c in pal:
        count = sum(1 for o in pal if o == c)
        if count > best_count:
            best, best_count = c, count
    return best

# ------------------------------------------------------------------- hash
def hash3(seed, x, y, z):
    h = (0x811C9DC5 ^ (seed & M32)) & M32
    for v in (x, y, z):
        for byte in (v & M32).to_bytes(4, "little"):
            h ^= byte
            h = (h * 0x01000193) & M32
        h ^= ((h << 7) | (h >> 25)) & M32
        h = (h * 0x85EBCA6B) & M32
    h ^= h >> 16
    h = (h * 0x7FEB352D) & M32
    h ^= h >> 15
    h = (h * 0x846CA68B) & M32
    h ^= h >> 16
    return h


def hash1(seed, y):
    return hash3(seed, y, 0x51ED2701, 0)


def hash01(seed, x, y, z):
    return (hash3(seed, x, y, z) >> 8) / float(1 << 24)

# --------------------------------------------------------------------- uv
def box_uv(ox, oy, w, h, d):
    return {
        "top": (ox + d, oy, w, d),
        "bottom": (ox + d + w, oy, w, d),
        "right": (ox, oy + d, d, h),
        "front": (ox + d, oy + d, w, h),
        "left": (ox + d + w, oy + d, d, h),
        "back": (ox + 2 * d + w, oy + d, w, h),
    }


def parts_for(model):
    aw = 3 if model == "slim" else 4
    return [
        dict(id="head", layer="base", uv=box_uv(0, 0, 8, 8, 8), world=(0, 0, 0), dims=(8, 8, 8)),
        dict(id="body", layer="base", uv=box_uv(16, 16, 8, 12, 4), world=(0, 8, 0), dims=(8, 12, 4)),
        dict(id="right_arm", layer="base", uv=box_uv(40, 16, aw, 12, 4), world=(-4, 8, 0), dims=(aw, 12, 4)),
        dict(id="left_arm", layer="base", uv=box_uv(32, 48, aw, 12, 4), world=(8, 8, 0), dims=(aw, 12, 4)),
        dict(id="right_leg", layer="base", uv=box_uv(0, 16, 4, 12, 4), world=(0, 20, 0), dims=(4, 12, 4)),
        dict(id="left_leg", layer="base", uv=box_uv(16, 48, 4, 12, 4), world=(4, 20, 0), dims=(4, 12, 4)),
        dict(id="head", layer="overlay", uv=box_uv(32, 0, 8, 8, 8), world=(0, 0, 0), dims=(8, 8, 8)),
        dict(id="body", layer="overlay", uv=box_uv(16, 32, 8, 12, 4), world=(0, 8, 0), dims=(8, 12, 4)),
        dict(id="right_arm", layer="overlay", uv=box_uv(40, 32, aw, 12, 4), world=(-4, 8, 0), dims=(aw, 12, 4)),
        dict(id="left_arm", layer="overlay", uv=box_uv(48, 48, aw, 12, 4), world=(8, 8, 0), dims=(aw, 12, 4)),
        dict(id="right_leg", layer="overlay", uv=box_uv(0, 32, 4, 12, 4), world=(0, 20, 0), dims=(4, 12, 4)),
        dict(id="left_leg", layer="overlay", uv=box_uv(0, 48, 4, 12, 4), world=(4, 20, 0), dims=(4, 12, 4)),
    ]


def world_at(part, fid, u, v):
    ox, oy, oz = part["world"]
    w, h, d = part["dims"]
    if fid == "front":
        return (ox + u, oy + v, oz + d - 1)
    if fid == "back":
        return (ox + w - 1 - u, oy + v, oz)
    if fid == "right":
        return (ox, oy + v, oz + u)
    if fid == "left":
        return (ox + w - 1, oy + v, oz + d - 1 - u)
    if fid == "top":
        return (ox + u, oy, oz + v)
    return (ox + w - 1 - u, oy + h - 1, oz + v)

# --------------------------------------------------------- sel / regi cells
def cells_full(w, h):
    return [(u, v) for v in range(h) for u in range(w)]


def cells_rows(w, rows):
    return [(u, v) for v in rows for u in range(w)]


def cells_grid(w, rows, cols):
    return [(u, v) for v in rows for u in cols if u < w]


def cells_row_cols(w, row, cols):
    return cells_grid(w, [row], cols)


def cells_checker(w, h):
    return [(u, v) for v in range(h) for u in range(w) if (u + v) % 2 == 0]

# ------------------------------------------------------------ warna & mode
def gradient_color(y, stops):
    if not stops:
        return (0, 0, 0)
    if len(stops) == 1:
        return stops[0]
    t = max(0, min(31, y)) / 31.0
    pos = t * (len(stops) - 1)
    idx = min(int(pos // 1), len(stops) - 2)
    return mix(stops[idx], stops[idx + 1], pos - idx)


def split_boundary(r, y):
    amp = max(1, min(3, int(r["split"]["zigzag"])))
    n = hash1(r["seed"], y) % (2 * amp + 1) - amp
    return 4.0 + n


def split_is_base_side(r, x, y, z):
    b = split_boundary(r, y)
    left = float(x) < b
    if int(r["split"]["scatter"]) > 0 and abs(float(x) - b) <= 5.0:
        if hash01(r["seed"] ^ 0x5C4A1A81, x, y, z) * 100.0 < float(r["split"]["scatter"]):
            left = not left
    return left if r["split"]["side"] == "left" else (not left)


def split_pattern_color(r, c, x, y, z):
    pal = c["palette"] or [(0, 0, 0)]
    idx = hash3(r["seed"], x, y, z) % len(pal)
    if hash01(r["seed"] ^ 0x600DD00D, x, y, z) * 100.0 < float(r["split"]["glitch"]):
        extra = hash3(r["seed"] ^ 7, x, y, z) % 2
        idx = (idx + 1 + extra) % len(pal)
    return pal[idx]


def split_color(r, c, x, y, z):
    if split_is_base_side(r, x, y, z):
        return c["split_base"]
    return split_pattern_color(r, c, x, y, z)


def outfit_pattern(pattern, base, alt, x, y, z):
    if pattern == "stripes":
        return base if y % 4 < 2 else alt
    if pattern == "checker":
        return base if (x // 2 + y // 2 + z // 2) % 2 == 0 else alt
    if pattern == "dots":
        cx = (x % 4) - 1.5
        cy = (y % 4) - 1.5
        return alt if cx * cx + cy * cy <= 2.25 else base
    return base


def base_color(r, c, part, x, y, z):
    mode = r["mode"]
    if mode == "gradient":
        return gradient_color(y, c["stops"])
    if mode == "split":
        return split_color(r, c, x, y, z)
    if mode == "camo":
        pal = c["palette"] or [(0, 0, 0)]
        return pal[hash3(r["seed"] ^ 0xCA301234, x // 2, y // 2, z // 2) % len(pal)]
    if mode == "outfit":
        if part["id"] == "head":
            return c["skin"]
        if part["id"] in ("right_arm", "left_arm"):
            if y >= 19:
                return c["skin"]
            return outfit_pattern(r["outfit"]["pattern"], c["top"], c["bottom"], x, y, z)
        if y >= 29:
            return outfit_pattern(r["outfit"]["pattern"], c["shoes"], c["bottom"], x, y, z)
        return outfit_pattern(r["outfit"]["pattern"], c["bottom"], c["top"], x, y, z)
    return c["skin"]  # pixel_art

# ------------------------------------------------------------------ wajah
def eye_boxes(style):
    return {
        "square_1x2": [(1, 4, 1, 2), (6, 4, 1, 2)],
        "square_2x2": [(1, 4, 2, 2), (5, 4, 2, 2)],
        "line": [(1, 4, 2, 1), (5, 4, 2, 1)],
        "sharp": [(1, 4, 2, 2), (5, 4, 2, 2)],
        "sad": [(1, 4, 2, 2), (5, 4, 2, 2)],
        "hollow": [(1, 3, 3, 3), (4, 3, 3, 3)],
    }.get(style, [(1, 4, 1, 2), (6, 4, 1, 2)])


def eye_cells(style):
    offs = {
        "square_1x2": [(0, 0), (0, 1)],
        "square_2x2": [(0, 0), (1, 0), (0, 1), (1, 1)],
        "line": [(0, 0), (1, 0)],
        "sharp": [(0, 0), (1, 0), (1, 1)],
        "sad": [(0, 0), (1, 0), (0, 1)],
        "hollow": [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)],
    }.get(style, [(0, 0), (0, 1)])
    out = []
    for bx, by, _bw, _bh in eye_boxes(style):
        for du, dv in offs:
            u, v = bx + du, by + dv
            if 0 <= u < 8 and 0 <= v < 8:
                out.append((u, v))
    return out


def mouth_cells(style):
    if style == "line":
        return [(3, 6), (4, 6)], []
    if style == "smile":
        return [(2, 6), (5, 6), (3, 7), (4, 7)], []
    if style == "teeth":
        return [(3, 7), (4, 7)], [(2, 6), (3, 6), (4, 6), (5, 6)]
    return [], []


def front_blocked(face_cfg):
    s = set(eye_cells(face_cfg["eyes"]))
    m, t = mouth_cells(face_cfg["mouth"])
    s.update(m)
    s.update(t)
    return s


def is_eye_ring(style, u, v):
    for bx, by, bw, bh in eye_boxes(style):
        x0, y0, x1, y1 = bx - 1, by - 1, bx + bw, by + bh
        inside_outer = x0 <= u <= x1 and y0 <= v <= y1
        inside_inner = bx <= u < bx + bw and by <= v < by + bh
        if inside_outer and not inside_inner:
            return True
    return False

# ------------------------------------------------------------------ rambut
def hair_regions(style):
    allc = cells_full(8, 8)
    if style == "short":
        return [
            ("top", allc),
            ("front", cells_rows(8, [0]) + cells_row_cols(8, 1, [0, 7])),
            ("back", cells_rows(8, [0, 1, 2, 3, 4, 5])),
            ("left", cells_rows(8, [0, 1, 2, 3, 4])),
            ("right", cells_rows(8, [0, 1, 2, 3, 4])),
        ]
    if style == "long":
        return [
            ("top", allc),
            ("front", cells_rows(8, [0, 1])),
            ("back", cells_full(8, 8)),
            ("left", cells_rows(8, [0, 1, 2, 3, 4, 5])),
            ("right", cells_rows(8, [0, 1, 2, 3, 4, 5])),
        ]
    if style == "spiky":
        return [
            ("top", allc),
            ("front", cells_rows(8, [0]) + cells_row_cols(8, 1, [1, 3, 5, 7])),
            ("back", cells_rows(8, [0, 1, 2, 3]) + cells_row_cols(8, 4, [0, 2, 5, 7])),
            ("left", cells_rows(8, [0, 1, 2]) + cells_row_cols(8, 3, [0, 2, 5, 7])),
            ("right", cells_rows(8, [0, 1, 2]) + cells_row_cols(8, 3, [1, 4, 6])),
        ]
    if style == "slicked":
        return [
            ("top", allc),
            ("front", cells_rows(8, [0]) + cells_row_cols(8, 1, [6, 7])),
            ("back", cells_rows(8, [0, 1, 2, 3]) + cells_row_cols(8, 4, [1, 2, 5, 6])),
            ("left", cells_rows(8, [0, 1, 2])),
            ("right", cells_rows(8, [0, 1, 2])),
        ]
    if style == "mohawk":
        return [
            ("top", cells_grid(8, list(range(8)), [3, 4])),
            ("front", cells_grid(8, [0, 1, 2], [3, 4])),
            ("back", cells_grid(8, [0, 1, 2, 3, 4], [3, 4])),
        ]
    if style == "bun":
        return [
            ("top", allc),
            ("front", cells_rows(8, [0]) + cells_row_cols(8, 1, [0, 7])),
            ("back", cells_rows(8, [0, 1, 2, 3, 4]) + cells_grid(8, [5, 6], [3, 4, 5])),
            ("left", cells_rows(8, [0, 1, 2, 3])),
            ("right", cells_rows(8, [0, 1, 2, 3])),
        ]
    return []


def facial_regions(style, blocked):
    def keep(cells):
        return [p for p in cells if p not in blocked]

    if style == "stubble":
        front = [p for p in cells_checker(8, 8) if p[1] >= 5]
        sides = [p for p in cells_grid(8, [4, 5, 6], list(range(8))) if (p[0] + p[1]) % 2 == 0]
        return [("front", keep(front)), ("left", sides), ("right", list(sides))]
    if style == "mustache":
        return [("front", keep(cells_row_cols(8, 5, [2, 3, 4, 5])))]
    if style == "beard":
        return [
            ("front", keep(cells_rows(8, [6, 7]))),
            ("left", cells_rows(8, [4, 5, 6, 7])),
            ("right", cells_rows(8, [4, 5, 6, 7])),
        ]
    if style == "goatee":
        return [
            ("front", keep(cells_row_cols(8, 7, [2, 3, 4, 5]) + cells_row_cols(8, 6, [2, 5])))
        ]
    return []

# -------------------------------------------------------------- aksesori
def ring_cells(bx, by, bw, bh):
    out = []
    for v in range(by - 1, by + bh + 1):
        for u in range(bx - 1, bx + bw + 1):
            inner = bx <= u < bx + bw and by <= v < by + bh
            if not inner and 0 <= u < 8 and 0 <= v < 8:
                out.append((u, v))
    return out


def glasses_cells(style):
    boxes = eye_boxes(style)
    out = ring_cells(*boxes[0]) + ring_cells(*boxes[1])
    bridge_y = boxes[0][1] + boxes[0][3] // 2
    for u in range(boxes[0][0] + boxes[0][2], boxes[1][0]):
        if 0 <= u < 8 and 0 <= bridge_y < 8:
            out.append((u, bridge_y))
    return out


def sunglasses_cells(style):
    out = glasses_cells(style)
    for bx, by, bw, bh in eye_boxes(style):
        out += cells_grid(8, list(range(by, by + bh)), list(range(bx, bx + bw)))
    return out


def accessory_regions(r, ctx):
    out = []
    acc = r["accessory"]
    base, accent = ctx["base"], ctx["accent"]
    if acc == "glasses" or acc == "sunglasses":
        cells = glasses_cells(r["face"]["eyes"]) if acc == "glasses" else sunglasses_cells(r["face"]["eyes"])
        y = eye_boxes(r["face"]["eyes"])[0][1] + 1
        out += [
            ("head", "front", cells, accent),
            ("head", "left", cells_row_cols(8, y, [0, 1]), accent),
            ("head", "right", cells_row_cols(8, y, [6, 7]), accent),
        ]
    elif acc == "hat":
        out.append(("head", "top", cells_full(8, 8), base))
        for f in ("front", "back", "left", "right"):
            out.append(("head", f, cells_rows(8, [0, 1]), base))
            out.append(("head", f, cells_rows(8, [2]), accent))
    elif acc == "cap":
        out.append(("head", "top", cells_full(8, 8), base))
        out.append(("head", "front", cells_rows(8, [0, 1]), base))
        out.append(("head", "back", cells_rows(8, [0]), base))
        out.append(("head", "left", cells_rows(8, [0]), base))
        out.append(("head", "right", cells_rows(8, [0]), base))
        out.append(("head", "front", cells_rows(8, [2]), accent))
    elif acc == "headband":
        for f in ("front", "back", "left", "right"):
            out.append(("head", f, cells_rows(8, [2, 3]), accent))
    elif acc == "scarf":
        for f in ("front", "back", "left", "right"):
            out.append(("body", f, cells_rows(12, [0]), base))
            out.append(("body", f, cells_rows(12, [1]), accent))
        out.append(("body", "front", cells_grid(8, [2], [3, 4]), accent))
    elif acc == "mask":
        out += [
            ("head", "front", cells_rows(8, [6, 7]), base),
            ("head", "left", cells_rows(8, [5, 6, 7]), base),
            ("head", "right", cells_rows(8, [5, 6, 7]), base),
            ("head", "front", cells_row_cols(8, 6, [0, 7]), accent),
        ]
    return out

# ---------------------------------------------------------------- pakaian
def paint_rows(out, part, fid, w, r0, r1, color):
    for v in range(r0, r1 + 1):
        for u in range(w):
            out.append((part, fid, u, v, color))


def draw_sleeves(out, r, parts, plain_end, accent_row):
    for enabled, left in ((r["overlay"]["parts"]["sleeve_right"], False),
                          (r["overlay"]["parts"]["sleeve_left"], True)):
        if not enabled:
            continue
        pid = "left_arm" if left else "right_arm"
        part = next((p for p in parts if p["layer"] == "overlay" and p["id"] == pid), None)
        if part is None:
            continue
        w = part["dims"][0]
        for f in ("front", "back", "left", "right"):
            paint_rows(out, part, f, w, 0, plain_end, ctx_base)
            if accent_row is not None and accent_row <= 11:
                paint_rows(out, part, f, w, accent_row, accent_row, ctx_accent)


def draw_plain_pants(out, r, parts):
    for enabled, left in ((r["overlay"]["parts"]["pants_right"], False),
                          (r["overlay"]["parts"]["pants_left"], True)):
        if not enabled:
            continue
        pid = "left_leg" if left else "right_leg"
        part = next((p for p in parts if p["layer"] == "overlay" and p["id"] == pid), None)
        if part is None:
            continue
        for f in ("front", "back", "left", "right"):
            paint_rows(out, part, f, 4, 0, 10, ctx_base)
            paint_rows(out, part, f, 4, 0, 0, ctx_accent)


ctx_base = (0, 0, 0)
ctx_accent = (0, 0, 0)


def draw_clothing(out, r, parts):
    global ctx_base, ctx_accent
    style = r["overlay"]["style"]
    if style == "none":
        return
    ctx_base = hexc(r["overlay"]["color"])
    ctx_accent = hexc(r["overlay"]["accent"])
    body = next((p for p in parts if p["layer"] == "overlay" and p["id"] == "body"), None)
    jacket_gate = r["overlay"]["parts"]["jacket"]

    def body_faces(rows, color, faces=("front", "back", "left", "right")):
        if body is None:
            return
        for f in faces:
            paint_rows(out, body, f, 8, rows[0], rows[1], color)

    if style == "jacket":
        if jacket_gate:
            body_faces((0, 9), ctx_base)
            if body is not None:
                out += [(body, "front", u, 0, ctx_accent) for u in range(1, 7)]
                out += [(body, "front", u, v, ctx_accent) for v in range(0, 10) for u in (3, 4)]
                out += [(body, "front", u, 7, ctx_accent) for u in (1, 2, 5, 6)]
        draw_sleeves(out, r, parts, 9, 10)
        if r["overlay"]["parts"]["pants_left"] or r["overlay"]["parts"]["pants_right"]:
            draw_plain_pants(out, r, parts)
    elif style == "hoodie":
        if jacket_gate:
            body_faces((0, 10), ctx_base)
            if body is not None:
                out += [(body, "front", u, v, ctx_accent) for v in (1, 2, 3) for u in (3, 4)]
                out += [(body, "front", u, v, ctx_accent) for v in (7, 8) for u in (2, 3, 4, 5)]
        if r["overlay"]["parts"]["head"]:
            head = next((p for p in parts if p["layer"] == "overlay" and p["id"] == "head"), None)
            if head is not None:
                out += [(head, "back", u, v, ctx_base) for v in range(2, 7) for u in range(1, 7)]
                out += [(head, "left", u, v, ctx_base) for v in (2, 3) for u in (6, 7)]
                out += [(head, "right", u, v, ctx_base) for v in (2, 3) for u in (0, 1)]
        draw_sleeves(out, r, parts, 10, None)
        if r["overlay"]["parts"]["pants_left"] or r["overlay"]["parts"]["pants_right"]:
            draw_plain_pants(out, r, parts)
    elif style == "cloak":
        if jacket_gate:
            if body is not None:
                paint_rows(out, body, "front", 8, 0, 7, ctx_base)
            body_faces((0, 11), ctx_base, ("back", "left", "right"))
            if body is not None:
                out += [(body, "front", u, 0, ctx_accent) for u in (3, 4)]
        draw_sleeves(out, r, parts, 11, None)
        if r["overlay"]["parts"]["pants_left"] or r["overlay"]["parts"]["pants_right"]:
            draw_plain_pants(out, r, parts)
    elif style == "armor":
        if jacket_gate:
            body_faces((0, 11), ctx_base)
            if body is not None:
                out += [(body, "top", u, v, ctx_base) for v in range(4) for u in range(8)]
                out += [(body, "front", u, v, ctx_accent) for v in range(2, 6) for u in range(2, 6)]
                out += [(body, "front", u, 6, ctx_accent) for u in range(8)]
        for enabled, left in ((r["overlay"]["parts"]["sleeve_right"], False),
                              (r["overlay"]["parts"]["sleeve_left"], True)):
            if not enabled:
                continue
            pid = "left_arm" if left else "right_arm"
            part = next((p for p in parts if p["layer"] == "overlay" and p["id"] == pid), None)
            if part is None:
                continue
            w = part["dims"][0]
            for f in ("front", "back", "left", "right"):
                paint_rows(out, part, f, w, 0, 4, ctx_base)
                paint_rows(out, part, f, w, 5, 5, ctx_accent)
        for enabled, left in ((r["overlay"]["parts"]["pants_right"], False),
                              (r["overlay"]["parts"]["pants_left"], True)):
            if not enabled:
                continue
            pid = "left_leg" if left else "right_leg"
            part = next((p for p in parts if p["layer"] == "overlay" and p["id"] == pid), None)
            if part is None:
                continue
            for f in ("front", "back", "left", "right"):
                paint_rows(out, part, f, 4, 4, 11, ctx_base)
                paint_rows(out, part, f, 4, 7, 7, ctx_accent)
    elif style == "shirt_layers":
        if jacket_gate and body is not None:
            out += [(body, "front", u, v, ctx_base) for v in range(10) for u in (0, 1, 6, 7)]
            body_faces((0, 9), ctx_base, ("back", "left", "right"))
            out += [(body, "front", u, v, ctx_accent) for v in range(10) for u in (1, 6)]
        draw_sleeves(out, r, parts, 4, 5)
        if r["overlay"]["parts"]["pants_left"] or r["overlay"]["parts"]["pants_right"]:
            draw_plain_pants(out, r, parts)
    elif style == "skirt":
        if jacket_gate:
            body_faces((4, 11), ctx_base)
            body_faces((4, 4), ctx_accent)
        if r["overlay"]["parts"]["pants_left"] or r["overlay"]["parts"]["pants_right"]:
            draw_plain_pants(out, r, parts)
    elif style == "custom":
        if jacket_gate:
            body_faces((0, 9), ctx_base)
            body_faces((0, 0), ctx_accent)
        draw_sleeves(out, r, parts, 9, 10)
        if r["overlay"]["parts"]["pants_left"] or r["overlay"]["parts"]["pants_right"]:
            draw_plain_pants(out, r, parts)

# ------------------------------------------------------------ grid pixels
GRID_TARGETS = {
    "head_front": (["head"], ["front"]),
    "head_back": (["head"], ["back"]),
    "head_top": (["head"], ["top"]),
    "head_left": (["head"], ["left"]),
    "head_right": (["head"], ["right"]),
    "body_front": (["body"], ["front"]),
    "body_back": (["body"], ["back"]),
    "arm_front": (["right_arm", "left_arm"], ["front"]),
    "arm_back": (["right_arm", "left_arm"], ["back"]),
    "arm_side": (["right_arm", "left_arm"], ["left", "right"]),
    "leg_front": (["right_leg", "left_leg"], ["front"]),
    "leg_back": (["right_leg", "left_leg"], ["back"]),
    "leg_side": (["right_leg", "left_leg"], ["left", "right"]),
}


def grid_dims(key):
    if key.startswith("head"):
        return 8, 8
    if key.startswith("body"):
        return 8, 12
    return 4, 12

# ---------------------------------------------------------------- shading
FACE_INDEX = {"top": 0, "bottom": 1, "right": 2, "front": 3, "left": 4, "back": 5}


def render():
    r = RECIPE
    seed = int(r["seed"])
    c = {
        "palette": [hexc(s) for s in r["palette"]] or [(0, 0, 0)],
        "skin": hexc(r["skin_tone"]),
        "stops": [hexc(s) for s in r["gradient"]["stops"]],
        "split_base": hexc(r["split"]["base_color"]),
        "top": hexc(r["outfit"]["top"]),
        "bottom": hexc(r["outfit"]["bottom"]),
        "shoes": hexc(r["outfit"]["shoes"]),
        "eye": hexc(r["face"]["eye_color"]),
        "mouth": hexc(r["face"]["mouth_color"]),
        "hair": hexc(r["hair"]["color"]),
        "facial": hexc(r["facial_hair"]["color"]),
        "ov_color": hexc(r["overlay"]["color"]),
        "ov_accent": hexc(r["overlay"]["accent"]),
        "px_palette": [hexc(s) for s in r["pixels"]["palette"]],
        "dominant": dominant([hexc(s) for s in r["palette"]]),
    }
    parts = parts_for(r.get("model", "classic"))
    px = [[(0, 0, 0, 0)] * SIZE for _ in range(SIZE)]

    def put(x, y, rgba):
        if 0 <= x < SIZE and 0 <= y < SIZE:
            px[y][x] = rgba

    def draw_part_face(part, fid, fn):
        face = part["uv"][fid]
        ox, oy, fw, fh = face
        for v in range(fh):
            for u in range(fw):
                out = fn(u, v, world_at(part, fid, u, v))
                if out is not None:
                    put(ox + u, oy + v, out)

    # (1) layer dasar sesuai mode
    for part in parts:
        if part["layer"] != "base":
            continue
        for fid in FACES:

            def fn(u, v, w, part=part, fid=fid):
                if fid == "back" and r["back_style"] == "plain":
                    return c["dominant"] + (255,)
                if fid == "back" and r["back_style"] == "mirror_front":
                    ox, oy, oz = part["world"]
                    pw, _ph, pd = part["dims"]
                    w = (ox + pw - 1 - u, oy + v, oz + pd - 1)
                col = base_color(r, c, part, w[0], w[1], w[2])
                return col + (255,)

            draw_part_face(part, fid, fn)

    # (2) wajah
    head = next((p for p in parts if p["layer"] == "base" and p["id"] == "head"), None)
    if head is not None:
        eyes = set(eye_cells(r["face"]["eyes"]))
        mouth, teeth = mouth_cells(r["face"]["mouth"])
        is_split = r["mode"] == "split"
        dark_eye = scale(c["eye"], 0.55)

        def face_fn(u, v, w):
            key = (u, v)
            if key in eyes:
                if is_split and split_is_base_side(r, w[0], w[1], w[2]):
                    if is_eye_ring(r["face"]["eyes"], u, v):
                        return dark_eye + (255,)
                    return None
                return c["eye"] + (255,)
            if key in teeth:
                return (245, 245, 245, 255)
            if key in mouth:
                return c["mouth"] + (255,)
            return None

        draw_part_face(head, "front", face_fn)

    ov_on = r["overlay"]["enabled"]
    alpha = max(0, min(255, int(r["overlay"]["alpha"])))
    overlay_parts = [p for p in parts if p["layer"] == "overlay"]

    def ov_put(part, fid, u, v, color):
        face = part["uv"][fid]
        ox, oy, fw, fh = face
        if u < fw and v < fh:
            put(ox + u, oy + v, color + (alpha,))

    # (3) layer luar: rambut, jenggot, aksesori, pakaian
    if ov_on:
        if r["hair"]["style"] != "none" and r["overlay"]["parts"]["head"]:
            hpart = next((p for p in overlay_parts if p["id"] == "head"), None)
            if hpart is not None:
                for fid, cells in hair_regions(r["hair"]["style"]):
                    for u, v in cells:
                        ov_put(hpart, fid, u, v, c["hair"])
                if r["hair"]["style"] == "long":
                    bpart = next((p for p in overlay_parts if p["id"] == "body"), None)
                    if bpart is not None:
                        for v in range(5):
                            for u in range(8):
                                ov_put(bpart, "back", u, v, c["hair"])
                        for v in (5, 6):
                            for u in (0, 7):
                                ov_put(bpart, "back", u, v, c["hair"])
        if r["facial_hair"]["style"] != "none" and r["overlay"]["parts"]["head"]:
            hpart = next((p for p in overlay_parts if p["id"] == "head"), None)
            if hpart is not None:
                blocked = front_blocked(r["face"])
                for fid, cells in facial_regions(r["facial_hair"]["style"], blocked):
                    for u, v in cells:
                        ov_put(hpart, fid, u, v, c["facial"])
        if r["accessory"] != "none":
            scarf = r["accessory"] == "scarf"
            gate = r["overlay"]["parts"]["jacket"] if scarf else r["overlay"]["parts"]["head"]
            if gate:
                ctx = {"base": c["ov_color"], "accent": c["ov_accent"]}
                for pid, fid, cells, color in accessory_regions(r, ctx):
                    part = next((p for p in overlay_parts if p["id"] == pid), None)
                    if part is None:
                        continue
                    for u, v in cells:
                        ov_put(part, fid, u, v, color)
        cloth = []
        draw_clothing(cloth, r, parts)
        for part, fid, u, v, color in cloth:
            ov_put(part, fid, u, v, color)

    # (4) grid pixels: base lalu overlay
    for layer, grids in (("base", r["pixels"]["base"]), ("overlay", r["pixels"]["overlay"])):
        if layer == "overlay" and not ov_on:
            continue
        pal = c["px_palette"]
        for key, grid in grids.items():
            if key not in GRID_TARGETS:
                continue
            cols, rows_n = grid_dims(key)
            if len(grid) != rows_n or any(len(line) != cols for line in grid):
                continue
            pids, fids = GRID_TARGETS[key]
            for pid in pids:
                part = next((p for p in parts if p["layer"] == layer and p["id"] == pid), None)
                if part is None:
                    continue
                for fid in fids:
                    face = part["uv"][fid]
                    ox, oy, fw, fh = face
                    for row, line in enumerate(grid):
                        for col, cell in enumerate(line):
                            if col >= fw or row >= fh:
                                continue
                            if cell <= 0 or cell >= len(pal):
                                continue
                            a = 255 if layer == "base" else alpha
                            put(ox + col, oy + row, pal[cell] + (a,))

    # (5) shading
    if r["shading"]["enabled"]:
        s = max(0, min(100, int(r["shading"]["strength"]))) / 100.0
        info = [None] * (SIZE * SIZE)
        for part in parts:
            for fid in FACES:
                face = part["uv"][fid]
                ox, oy, fw, fh = face
                for v in range(fh):
                    for u in range(fw):
                        x, y = ox + u, oy + v
                        if 0 <= x < SIZE and 0 <= y < SIZE:
                            edge = u == 0 or v == 0 or u == fw - 1 or v == fh - 1
                            info[y * SIZE + x] = (FACE_INDEX[fid], edge)
        factors = [
            1.0 + 0.22 * s,
            1.0 - 0.35 * s,
            1.0 - 0.18 * s,
            1.0,
            1.0 - 0.10 * s,
            1.0 - 0.12 * s,
        ]
        for y in range(SIZE):
            for x in range(SIZE):
                t = info[y * SIZE + x]
                if t is None:
                    continue
                idx, edge = t
                r0, g0, b0, a0 = px[y][x]
                if a0 == 0:
                    continue
                f = factors[idx]
                if edge:
                    f *= 1.0 - 0.08 * s
                px[y][x] = (
                    max(0, min(255, round(r0 * f))),
                    max(0, min(255, round(g0 * f))),
                    max(0, min(255, round(b0 * f))),
                    a0,
                )

    return px


def main():
    out_path = sys.argv[1] if len(sys.argv) > 1 else "skin.png"
    px = render()
    img = Image.new("RGBA", (SIZE, SIZE))
    img.putdata([p for row in px for p in row])
    img.save(out_path)
    print("skin tersimpan di", out_path)


if __name__ == "__main__":
    main()
"##;

// ---------------------------------------------------------------------------
// Bindings WASM (feature = "wasm") — dipakai frontend di browser
// ---------------------------------------------------------------------------
#[cfg(feature = "wasm")]
mod wasm_api {
    use super::*;
    use wasm_bindgen::prelude::*;

    /// Render resep JSON -> buffer RGBA 64*64*4.
    #[wasm_bindgen]
    pub fn render_skin_json(recipe_json: &str) -> Result<Vec<u8>, JsValue> {
        let r: Recipe = serde_json::from_str(recipe_json)
            .map_err(|e| JsValue::from_str(&format!("Resep tidak valid: {e}")))?;
        Ok(render_skin(&r).rgba)
    }

    /// Sanitasi resep JSON -> JSON bersih (JSON rusak -> resep default).
    #[wasm_bindgen]
    pub fn sanitize_json(recipe_json: &str) -> String {
        let mut r = recipe::parse_lenient(recipe_json);
        sanitize(&mut r);
        serde_json::to_string(&r).unwrap_or_else(|_| "{}".to_string())
    }

    /// Peta UV semua bagian (model classic/slim) untuk preview 3D & tab UV.
    #[wasm_bindgen(js_name = box_uv_json)]
    pub fn box_uv_json_wasm(model: &str) -> String {
        box_uv_map(model).to_string()
    }

    /// Ekspor PNG dari buffer RGBA.
    #[wasm_bindgen(js_name = export_png)]
    pub fn export_png_wasm(rgba: &[u8]) -> Vec<u8> {
        export_png(&Skin::from_rgba(rgba))
    }

    /// Script Python Pillow setara untuk resep JSON.
    #[wasm_bindgen(js_name = export_pillow_script_json)]
    pub fn export_pillow_script_wasm(recipe_json: &str) -> String {
        let r = recipe::parse_lenient(recipe_json);
        export_pillow_script(&r)
    }

    /// Peringatan validasi (JSON array of string).
    #[wasm_bindgen(js_name = export_warnings)]
    pub fn export_warnings_wasm(recipe_json: &str) -> String {
        let r = recipe::parse_lenient(recipe_json);
        warnings_json(&r)
    }
}
