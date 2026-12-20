# 🧪 SkinLab AI 3D Layer

Generator **dan** editor skin **Minecraft Java Edition 64x64** (classic/slim) berbasis
**Rust**, dengan **AI (OpenAI)** yang menyusun skin dari deskripsi teks dan/atau gambar
referensi — plus **DUKUNGAN PENUH LAYER LUAR 3D (overlay)**: rambut, topi, jaket,
hoodie, sleeve, pants, jenggot, kacamata, syal, armor, hingga preview **Voxel 3D**.

Satu kode renderer (`skin-core`) dipakai di **browser (WASM)** dan **server (native)**
sehingga hasilnya identik.

```
skinlab/
├── Cargo.toml                 # workspace
├── crates/
│   ├── skin-core/             # library: resep, validasi, UV, renderer, ekspor PNG, WASM
│   │   ├── Cargo.toml         # crate-type = ["cdylib","rlib"], feature "wasm"
│   │   ├── src/{lib,recipe,uv,render,validate,hair,overlay,prng}.rs
│   │   └── tests/integration.rs
│   └── server/                # binary: axum + reqwest + OpenAI
│       ├── Cargo.toml
│       └── src/{main,openai,ratelimit,config}.rs
├── web/                       # frontend statis (tanpa framework)
│   ├── index.html, style.css, app.js
│   └── pkg/                   # keluaran wasm-pack (di-generate)
├── Dockerfile                 # multi-stage (build Rust -> slim)
├── .env.example
└── .github/workflows/ci.yml   # fmt + clippy + test + wasm build
```

## Fitur

- **AI → resep JSON** (`POST /api/generate`): deskripsi ≤500 karakter, gambar
  referensi (JPEG/PNG, maks 4 MB), revisi dengan `previous_recipe`, dan **4 variasi
  paralel**.
- **Layer luar penuh**: sakelar per bagian (helm/rambut, jacket, sleeve kiri-kanan,
  pants kiri-kanan), transparansi preview, gaya `jacket/hoodie/cloak/armor/shirt_layers/skirt/custom`.
- **Preview 3D buatan sendiri** (canvas 2D, painter's algorithm): drag untuk putar,
  scroll/pinch untuk zoom, layer luar **menggelembung** (kepala 9×9×9 = +0,5 px/sisi;
  badan/lengan/kaki +0,25 px/sisi), piksel alpha 0 **tembus**, mode
  **Dasar saja / Layer luar saja / Keduanya / Voxel 3D** (ekstrusi per piksel 0,5–1,5 px).
- **Tab UV**: peta 64×64 diperbesar 8× nearest-neighbor, garis pembatas + label tiap
  bagian, menyorot layer dasar/luar. Semua koordinat berasal dari `box_uv`.
- **Editor piksel**: pensil, penghapus, pipet, bucket, garis, kotak; undo/redo;
  palet editable; layer Dasar/Luar/Keduanya; mirror kiri-kanan + *Salin ke sisi lawan*;
  klik bagian di preview 3D → melompat ke editor; **"Minta AI perbaiki area ini"**
  (AI hanya mengubah grid area itu).
- **Mode Foto → Piksel** (tanpa AI): crop wajah, downscale 8×8 averaging, brightness/
  contrast/saturasi, **median cut** maks 8 warna, dithering **Floyd-Steinberg**,
  tempel ke `head_front`.
- **Ekspor**: `skin.png` (64×64 transparan), `preview.png` (UV 8×), `render3d.png`,
  `resep.json`, salin **script Python Pillow** setara. Validasi sebelum ekspor
  (ukuran tepat 64×64 + peringatan bila layer luar menutupi wajah).
- **Riwayat 10 hasil** di `localStorage` (aman bila diblokir — aplikasi tetap jalan).

## Build & Jalankan

###1. Prasyarat

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

###2. Bangun WASM renderer

```bash
wasm-pack build crates/skin-core --target web --out-dir ../../web/pkg --features wasm
```

###3. Konfigurasi

```bash
cp .env.example .env
# isi OPENAI_API_KEY=sk-... dan OPENAI_MODEL=gpt-4o-mini
# (model harus mendukung input gambar/vision DAN JSON output)
```

###4. Jalankan server

```bash
cargo run -p server
# buka http://localhost:8080   (PORT di .env, default 8080)
```

Satu binary melayani API + folder `web/` (frontend + WASM).

###5. Kualitas kode

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

###6. Deploy (Docker)

```bash
docker build -t skinlab-ai .
docker run -d -p 8080:8080 \
  -e OPENAI_API_KEY=sk-xxx \
  -e OPENAI_MODEL=gpt-4o-mini \
  -e ALLOWED_ORIGIN=https://skinlab.example.com \
  -e TRUST_PROXY=true \
  --name skinlab skinlab-ai
```

> `TRUST_PROXY=true` hanya di belakang proxy/ingress yang mengisi
> `X-Forwarded-For` (rate limit 10 request/jam per IP memakai IP tsb).

## API

### `POST /api/generate`

```jsonc
{
  "description": "ninja ungu dengan syal merah",   // maks500 karakter
  "image_base64": "data:image/jpeg;base64,...",    // opsional, JPEG/PNG, maks4 MB
  "model": "classic",                              // "classic" | "slim"
  "previous_recipe": { /* Recipe */ },             // opsional: mode revisi
  "variations": 4                                  // opsional:1-4, dijalankan paralel
}
```

Respons:

```jsonc
{ "recipe": { /* Recipe tersanitasi */ }, "variations": [ /* Recipe... */ ] }
```

Error selalu berupa `{ "error": "pesan umum bahasa Indonesia" }` — detail mentah
OpenAI tidak pernah diteruskan ke klien dan API key tidak pernah muncul di log/respons.

### `GET /healthz`

`{ "status": "ok" }`

### Keamanan

| Kontrol | Nilai |
|---|---|
| Body limit | 6 MB (413 bila lewat) |
| Gambar | maks 4 MB terdekod, MIME hanya `image/jpeg` & `image/png` (dicek magic bytes) |
| Rate limit | 10 request/jam per IP di `/api/generate` (429) |
| `X-Forwarded-For` | hanya dipercaya bila `TRUST_PROXY=true` |
| CORS | hanya origin di `ALLOWED_ORIGIN` |
| Timeout OpenAI | 60 detik, retry 1× (jaringan/5xx; **tidak** retry 4xx) |
| JSON rusak | diulang sekali; tetap gagal → 502 pesan umum |
| Shutdown | graceful (SIGINT/SIGTERM) |
| Log | `tracing` terstruktur; header Authorization di-redact |

## Konsep layer (64×64)

| Layer dasar | rect | Layer luar | rect |
|---|---|---|---|
| Head | (0,0)–(32,16) | Head overlay | (32,0)–(64,16) |
| Body | (16,16)–(40,32) | Body overlay | (16,32)–(40,48) |
| Right arm | (40,16)–(56,32) | Right arm overlay | (40,32)–(56,48) |
| Left arm | (32,48)–(48,64) | Left arm overlay | (48,48)–(64,64) |
| Right leg | (0,16)–(16,32) | Right leg overlay | (0,32)–(16,48) |
| Left leg | (16,48)–(32,64) | Left leg overlay | (0,48)–(16,64) |

- Tata letak kotak: baris atas `[atas(w×d) bawah(w×d)]`, baris bawah
  `[kanan(d×h) depan(w×h) kiri(d×h) belakang(w×h)]`.
- **`box_uv(origin_x, origin_y, w, h, d)` adalah satu-satunya sumber koordinat UV**
  — renderer, editor, validasi, dan preview 3D semuanya memakainya.
- Lengan slim: lebar 3 px dengan offset UV yang disesuaikan.
- Warna dihitung dari **koordinat 3D** `(x, y, z)`: kepala y=0–7, badan y=8–19,
  kaki y=20–31 — sehingga depan/samping/belakang nyambung (gradasi, split, camo).
- Render deterministik: PRNG/hash sendiri dari `seed` (mulberry32 + hash integer),
  tanpa RNG sistem.
- Urutan render: **(1)** layer dasar per mode → **(2)** wajah → **(3)** layer luar
  (rambut → jenggot → aksesori → pakaian) → **(4)** grid `pixels` (base lalu overlay)
  → **(5)** shading (atas terang, samping/bawah gelap, tepi sedikit gelap).

Skema JSON resep lengkap + system prompt OpenAI (dengan3 contoh JSON utuh) ada di
`crates/server/src/openai.rs` (`SYSTEM_PROMPT`), definisi struct di
`crates/skin-core/src/recipe.rs`.

## Catatan

- **Voxel 3D hanya preview**; `skin.png` tetap standar dan di Minecraft vanilla
  layer luar tampil sebagai kotak tipis.
- `web/pkg` adalah artefak build — jalankan langkah (2) sebelum `cargo run`.
- CI (GitHub Actions) menjalankan `fmt`, `clippy -D warnings`, `cargo test`, dan
  `wasm-pack build` di setiap push.
