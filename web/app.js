/* SkinLab AI 3D Layer — frontend statis tanpa framework.
 *
 * - Memuat WASM renderer dari ./pkg (satu kode dengan server).
 * - Hanya koordinat dari box_uv_json yang dipakai untuk UV/preview/editor.
 * - Semua ekspor & render lewat WASM agar identik dengan server.
 */

// =========================================================================
// Util dasar
// =========================================================================
const $ = (id) => document.getElementById(id);

const els = {
  wasmStatus: $('wasm-status'),
  desc: $('desc'),
  descCount: $('desc-count'),
  dropzone: $('dropzone'),
  pickImage: $('pick-image'),
  fileInput: $('file-input'),
  imgWrap: $('img-wrap'),
  imgPreview: $('img-preview'),
  clearImage: $('clear-image'),
  model: $('model'),
  btnGenerate: $('btn-generate'),
  btnCancel: $('btn-cancel'),
  reviseBox: $('revise-box'),
  reviseDesc: $('revise-desc'),
  btnRevise: $('btn-revise'),
  btnVariations: $('btn-variations'),
  variationsHint: $('variations-hint'),
  variations: $('variations'),
  loading: $('loading'),
  errorBox: $('error-box'),
  alasan: $('alasan'),
  history: $('history'),
  viewMode: $('view-mode'),
  ovAlpha: $('ov-alpha'),
  voxelThickLabel: $('voxel-thick-label'),
  voxelThick: $('voxel-thick'),
  rotLeft: $('rot-left'),
  rotRight: $('rot-right'),
  rotReset: $('rot-reset'),
  ovToggles: $('ov-toggles'),
  c3d: $('c3d'),
  uvHighlight: $('uv-highlight'),
  cuv: $('cuv'),
  tool: $('tool'),
  editLayer: $('edit-layer'),
  mirror: $('mirror'),
  btnCopySide: $('btn-copy-side'),
  btnUndo: $('btn-undo'),
  btnRedo: $('btn-redo'),
  palette: $('palette'),
  colorPicker: $('color-picker'),
  coordHint: $('coord-hint'),
  jsonStatus: $('json-status'),
  cedit: $('cedit'),
  fixPart: $('fix-part'),
  fixText: $('fix-text'),
  btnFixAi: $('btn-fix-ai'),
  photoInput: $('photo-input'),
  photoStage: $('photo-stage'),
  cphoto: $('cphoto'),
  phBright: $('ph-bright'),
  phContrast: $('ph-contrast'),
  phSat: $('ph-sat'),
  phColors: $('ph-colors'),
  phDither: $('ph-dither'),
  cresult: $('cresult'),
  btnPasteFace: $('btn-paste-face'),
  json: $('json'),
  btnRerender: $('btn-rerender'),
  btnSkin: $('btn-skin'),
  btnRender3d: $('btn-render3d'),
  btnResep: $('btn-resep'),
  btnPillow: $('btn-pillow'),
  btnExportPreview: $('btn-export-preview'),
};

const SKIN = 64;
const PX = SKIN * SKIN * 4;

/** State global. */
const state = {
  wasm: null,
  recipe: null,
  pixels: new Uint8ClampedArray(PX), // RGBA64x64 (sumber tampilan)
  imageB64: null, // data URL gambar referensi
  uvCache: {}, // model -> peta UV dari box_uv_json
  texture: document.createElement('canvas'), // tekstur64x64 utk sampling
  undo: [],
  redo: [],
  editsDirty: false, // ada edit piksel manual
  palette: [],
  color: '#e76f51',
  controller: null,
  focusPart: null,
};

state.texture.width = SKIN;
state.texture.height = SKIN;
const texCtx = state.texture.getContext('2d', { willReadFrequently: true });

// =========================================================================
// WASM
// =========================================================================
async function initWasm() {
  try {
    const mod = await import('./pkg/skin_core.js');
    await mod.default();
    state.wasm = mod;
    els.wasmStatus.textContent = 'WASM siap ✓';
    els.wasmStatus.classList.add('ok');
    setButtonsEnabled(true);
  } catch (err) {
    console.error(err);
    els.wasmStatus.textContent = 'WASM belum dibangun (wasm-pack build)';
    els.wasmStatus.classList.add('err');
    setButtonsEnabled(false);
    showError(
      'Modul WASM belum ada. Jalankan dulu:\n' +
        'rustup target add wasm32-unknown-unknown && cargo install wasm-pack\n' +
        'wasm-pack build crates/skin-core --target web --out-dir ../../web/pkg --features wasm'
    );
  }
}

function setButtonsEnabled(on) {
  for (const b of [els.btnGenerate, els.btnRevise, els.btnVariations, els.btnRerender,
                   els.btnFixAi, els.btnSkin, els.btnPillow]) {
    b.disabled = !on;
  }
}

// =========================================================================
// Render pipeline
// =========================================================================

/** Ambil peta UV (cache) dari WASM box_uv_json. */
function uvMap(model = els.model.value) {
  if (!state.uvCache[model]) {
    state.uvCache[model] = JSON.parse(state.wasm.box_uv_json(model));
  }
  return state.uvCache[model];
}

/** Semua rect {x,y,w,h} milik satu layer. */
function layerRects(layer) {
  const map = uvMap()[layer];
  const out = [];
  for (const id of Object.keys(map)) {
    for (const f of Object.keys(map[id])) {
      const [x, y, w, h] = map[id][f];
      out.push({ x, y, w, h, part: id, face: f });
    }
  }
  return out;
}

/** Render resep -> pixels -> semua tampilan. */
function applyRender({ syncJson = true } = {}) {
  if (!state.wasm || !state.recipe) return;
  const clean = JSON.parse(state.wasm.sanitize_json(JSON.stringify(state.recipe)));
  state.recipe = clean;
  const rgba = state.wasm.render_skin_json(JSON.stringify(clean));
  state.pixels = new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength);
  state.editsDirty = false;
  pushTexture();
  if (syncJson) els.json.value = JSON.stringify(clean, null, 2);
  els.alasan.textContent = clean.alasan || '—';
  buildPalette();
  markAllDirty();
}

function pushTexture() {
  const img = new ImageData(new Uint8ClampedArray(state.pixels), SKIN, SKIN);
  texCtx.putImageData(img, 0, 0);
}

function markAllDirty() {
  dirty.uv = true;
  dirty.editor = true;
  dirty.draw3d();
}

function showError(msg) {
  els.errorBox.hidden = false;
  els.errorBox.textContent = msg;
}
function clearError() {
  els.errorBox.hidden = true;
  els.errorBox.textContent = '';
}
function setLoading(on) {
  els.loading.hidden = !on;
  els.btnCancel.hidden = !on;
  els.btnGenerate.disabled = on || !state.wasm;
}

// =========================================================================
// Komunikasi API
// =========================================================================
async function postGenerate(payload) {
  const res = await fetch('/api/generate', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
    signal: state.controller.signal,
  });
  let data = {};
  try {
    data = await res.json();
  } catch {
    /* respons bukan JSON */
  }
  if (!res.ok) {
    throw new Error(data.error || `Permintaan gagal (HTTP ${res.status}).`);
  }
  if (!data.recipe) throw new Error('Respons server tidak lengkap.');
  return data;
}

async function runGenerate(kind) {
  if (!state.wasm) return;
  clearError();
  state.controller = new AbortController();
  setLoading(true);
  try {
    const model = els.model.value;
    let payload;
    if (kind === 'revise') {
      const text = els.reviseDesc.value.trim();
      if (!text) throw new Error('Tulis dulu perubahan yang diinginkan.');
      payload = {
        description: text,
        model,
        previous_recipe: state.recipe,
      };
    } else if (kind === 'variations') {
      const text = els.desc.value.trim();
      if (!text && !state.imageB64) throw new Error('Isi deskripsi dulu untuk membuat variasi.');
      payload = {
        description: text || 'skin keren',
        model,
        variations: 4,
      };
    } else if (kind === 'fix') {
      const text = els.fixText.value.trim();
      if (!text) throw new Error('Tulis perintah perbaikan area dulu.');
      const area = els.fixPart.value;
      payload = {
        description:
          `PERBAIKI HANYA AREA ${area.toUpperCase()} dari skin ini: ubah HANYA ` +
          `pixels.base dan pixels.overlay untuk bagian ${area} (grid dengan ukuran ` +
          `persis sesuai skema, warna dari pixels.palette), semua field lain dan ` +
          `seed JANGAN diubah. Instruksi: ${text}`,
        model,
        previous_recipe: state.recipe,
      };
    } else {
      const text = els.desc.value.trim();
      if (!text && !state.imageB64) {
        throw new Error('Isi deskripsi atau unggah gambar referensi dulu.');
      }
      payload = { description: text || 'skin dari gambar referensi', model };
      if (state.imageB64) payload.image_base64 = state.imageB64;
    }

    const data = await postGenerate(payload);

    if (kind === 'fix') {
      mergeAreaGrids(data.recipe, els.fixPart.value);
      applyRender();
      els.fixText.value = '';
      els.jsonStatus.textContent = '✓ area diperbaiki AI';
    } else {
      applyRecipe(data.recipe);
      if (kind === 'variations') showVariations(data.variations || []);
      els.variationsHint.textContent =
        kind === 'variations' ? `${(data.variations || []).length} variasi siap diklik` : '';
    }
  } catch (err) {
    if (err.name !== 'AbortError') showError(err.message || String(err));
  } finally {
    setLoading(false);
    state.controller = null;
  }
}

/** Gabungkan HANYA grid pixels area tertentu dari resep AI ke resep sekarang. */
function mergeAreaGrids(aiRecipe, area) {
  const keys =
    area === 'head'
      ? ['head_front', 'head_back', 'head_top', 'head_left', 'head_right']
      : area === 'body'
        ? ['body_front', 'body_back']
        : area === 'arms'
          ? ['arm_front', 'arm_back', 'arm_side']
          : ['leg_front', 'leg_back', 'leg_side'];
  const keep = (src, dst) => {
    if (!src) return;
    for (const k of keys) if (src[k]) dst[k] = src[k];
  };
  keep(aiRecipe.pixels?.base, state.recipe.pixels.base);
  keep(aiRecipe.pixels?.overlay, state.recipe.pixels.overlay);
  if (aiRecipe.pixels?.palette?.length) {
    state.recipe.pixels.palette = aiRecipe.pixels.palette;
  }
}

function applyRecipe(recipe, { history = true } = {}) {
  state.recipe = recipe;
  els.model.value = recipe.model === 'slim' ? 'slim' : 'classic';
  applyRender();
  if (history) addHistory(recipe);
}

// =========================================================================
// Riwayat (localStorage, aman bila diblokir)
// =========================================================================
const HKEY = 'skinlab_history_v1';

function loadHistory() {
  try {
    return JSON.parse(localStorage.getItem(HKEY) || '[]');
  } catch {
    return [];
  }
}

function addHistory(recipe) {
  try {
    const list = loadHistory();
    list.unshift({ recipe, ts: Date.now() });
    localStorage.setItem(HKEY, JSON.stringify(list.slice(0, 10)));
    renderHistory();
  } catch {
    /* localStorage diblokir: aplikasi tetap jalan */
  }
}

function renderHistory() {
  const list = loadHistory();
  els.history.innerHTML = '';
  list.forEach((item, i) => {
    const li = document.createElement('li');
    const c = document.createElement('canvas');
    c.width = SKIN;
    c.height = SKIN;
    const why = document.createElement('span');
    why.className = 'why';
    why.textContent = item.recipe.alasan || `Hasil #${i + 1}`;
    li.append(c, why);
    li.title = new Date(item.ts).toLocaleString();
    li.addEventListener('click', () => applyRecipe(item.recipe, { history: false }));
    els.history.append(li);
    // gambar mini di waktu senggang
    requestAnimationFrame(() => {
      try {
        const rgba = state.wasm.render_skin_json(JSON.stringify(item.recipe));
        const ctx = c.getContext('2d');
        ctx.putImageData(new ImageData(new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength), SKIN, SKIN), 0, 0);
      } catch {
        /* abaikan */
      }
    });
  });
}

// =========================================================================
// Variasi
// =========================================================================
function showVariations(list) {
  els.variations.innerHTML = '';
  for (const r of list) {
    const c = document.createElement('canvas');
    c.width = SKIN;
    c.height = SKIN;
    c.title = r.alasan || 'variasi';
    c.addEventListener('click', () => {
      applyRecipe(r);
      els.variations.querySelectorAll('canvas').forEach((x) => x.classList.remove('sel'));
      c.classList.add('sel');
    });
    els.variations.append(c);
    try {
      const rgba = state.wasm.render_skin_json(JSON.stringify(r));
      c.getContext('2d').putImageData(
        new ImageData(new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength), SKIN, SKIN), 0, 0);
    } catch {
      /* abaikan */
    }
  }
}

// =========================================================================
// Gambar referensi (diperkecil maks1024px, JPEG0.85)
// =========================================================================
async function fileToDataUrl(file) {
  const bitmap = await createImageBitmap(file);
  const scale = Math.min(1, 1024 / Math.max(bitmap.width, bitmap.height));
  const w = Math.max(1, Math.round(bitmap.width * scale));
  const h = Math.max(1, Math.round(bitmap.height * scale));
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(0, 0, w, h);
  ctx.drawImage(bitmap, 0, 0, w, h);
  bitmap.close?.();
  return c.toDataURL('image/jpeg', 0.85);
}

async function handleFile(file) {
  if (!file) return;
  if (!/image\/(png|jpeg)/.test(file.type)) {
    showError('Gambar harus PNG atau JPEG.');
    return;
  }
  try {
    state.imageB64 = await fileToDataUrl(file);
    els.imgPreview.src = state.imageB64;
    els.imgWrap.hidden = false;
    clearError();
  } catch (err) {
    showError(`Gagal membaca gambar: ${err.message}`);
  }
}

function clearImage() {
  state.imageB64 = null;
  els.imgPreview.src = '';
  els.imgWrap.hidden = true;
  els.fileInput.value = '';
}

// =========================================================================
// Palet editor
// =========================================================================
function buildPalette() {
  const base = [
    ...(state.recipe?.palette || []),
    state.recipe?.skin_tone,
    state.recipe?.overlay?.color,
    state.recipe?.overlay?.accent,
    '#000000', '#FFFFFF', '#808080',
  ].filter(Boolean);
  state.palette = [...new Set(base)].slice(0, 16);
  renderPalette();
}

function renderPalette() {
  els.palette.innerHTML = '';
  for (const col of state.palette) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'sw' + (col.toUpperCase() === state.color.toUpperCase() ? ' sel' : '');
    b.style.background = col;
    b.title = col;
    b.addEventListener('click', () => {
      state.color = col;
      els.colorPicker.value = col.toLowerCase();
      renderPalette();
    });
    els.palette.append(b);
  }
}

// =========================================================================
// Ekspor
// =========================================================================
function downloadBlob(name, blob) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
}

function validateBeforeExport() {
  if (state.pixels.length !== PX) {
    showError('Skin tidak valid: ukuran bukan64x64.');
    return false;
  }
  try {
    const warnings = JSON.parse(state.wasm.export_warnings(JSON.stringify(state.recipe)));
    if (warnings.length) {
      return confirm('Peringatan sebelum ekspor:\n\n- ' + warnings.join('\n- ') + '\n\nTetap ekspor?');
    }
  } catch {
    /* abaikan */
  }
  return true;
}

function exportSkinPng() {
  if (!validateBeforeExport()) return;
  const png = state.wasm.export_png(state.pixels);
  if (!png || !png.length) {
    showError('Gagal membuat PNG.');
    return;
  }
  downloadBlob('skin.png', new Blob([png], { type: 'image/png' }));
}

function exportResep() {
  const json = JSON.stringify(state.recipe, null, 2);
  downloadBlob('resep.json', new Blob([json], { type: 'application/json' }));
}

async function copyPillow() {
  try {
    const script = state.wasm.export_pillow_script_json(JSON.stringify(state.recipe));
    await navigator.clipboard.writeText(script);
    els.jsonStatus.textContent = '✓ script Pillow disalin ke clipboard';
  } catch {
    showError('Clipboard diblokir browser. Salin manual dari console (lihat README).');
  }
}

// =========================================================================
// Tab
// =========================================================================
document.querySelectorAll('.tabs button').forEach((b) => {
  b.addEventListener('click', () => {
    document.querySelectorAll('.tabs button').forEach((x) => x.classList.remove('active'));
    document.querySelectorAll('.tab').forEach((x) => x.classList.remove('active'));
    b.classList.add('active');
    $(b.dataset.tab).classList.add('active');
    if (b.dataset.tab === 'tab-uv') dirty.uv = true;
    if (b.dataset.tab === 'tab-edit') dirty.editor = true;
    if (b.dataset.tab === 'tab-3d') dirty.draw3d();
    if (b.dataset.tab === 'tab-uv') scheduleDraw();
  });
});

// =========================================================================
// Binding umum
// =========================================================================
els.desc.addEventListener('input', () => {
  els.descCount.textContent = `${els.desc.value.length}/500`;
});
els.btnGenerate.addEventListener('click', () => runGenerate('new'));
els.btnRevise.addEventListener('click', () => runGenerate('revise'));
els.btnVariations.addEventListener('click', () => runGenerate('variations'));
els.btnFixAi.addEventListener('click', () => runGenerate('fix'));
els.btnCancel.addEventListener('click', () => state.controller?.abort());

els.btnRerender.addEventListener('click', () => {
  try {
    state.recipe = JSON.parse(els.json.value);
    clearError();
    applyRender();
    els.jsonStatus.textContent = '✓ dirender ulang';
  } catch (err) {
    showError(`JSON tidak valid: ${err.message}`);
  }
});
els.json.addEventListener('input', () => {
  els.jsonStatus.textContent = 'JSON diedit — klik Render ulang';
});

els.model.addEventListener('change', () => {
  if (!state.recipe) return;
  state.recipe.model = els.model.value;
  applyRender();
});

els.pickImage.addEventListener('click', () => els.fileInput.click());
els.fileInput.addEventListener('change', () => handleFile(els.fileInput.files[0]));
els.clearImage.addEventListener('click', clearImage);
for (const ev of ['dragover', 'drop']) {
  els.dropzone.addEventListener(ev, (e) => {
    e.preventDefault();
    els.dropzone.classList.toggle('drag', ev === 'dragover');
    if (ev === 'drop') handleFile(e.dataTransfer?.files?.[0]);
  });
}

els.btnSkin.addEventListener('click', exportSkinPng);
els.btnResep.addEventListener('click', exportResep);
els.btnPillow.addEventListener('click', copyPillow);
els.btnExportPreview.addEventListener('click', () => {
  els.cuv.toBlob((b) => b && downloadBlob('preview.png', b), 'image/png');
});
els.btnRender3d.addEventListener('click', () => {
  els.c3d.toBlob((b) => b && downloadBlob('render3d.png', b), 'image/png');
});

// =========================================================================
// Penjadwal gambar (3D / UV / editor)
// =========================================================================
const dirty = { uv: false, editor: false, _3d: false };

function scheduleDraw() {
  if (scheduleDraw.pending) return;
  scheduleDraw.pending = true;
  requestAnimationFrame(() => {
    scheduleDraw.pending = false;
    if (dirty._3d) { dirty._3d = false; draw3D(); }
    if (dirty.uv) { dirty.uv = false; drawUV(); }
    if (dirty.editor) { dirty.editor = false; drawEditor(); }
  });
}
scheduleDraw.pending = false;

dirty.draw3d = () => { dirty._3d = true; scheduleDraw(); };

// =========================================================================
// MESIN PREVIEW3D (canvas2D + painter's algorithm)
// =========================================================================
const PART_POS = {
  head: [0, 0, 0],
  body: [0, 8, 0],
  right_arm: [-4, 8, 0],
  left_arm: [8, 8, 0],
  right_leg: [0, 20, 0],
  left_leg: [4, 20, 0],
};
const LIGHT = { top: 1.06, front: 0.97, back: 0.74, left: 0.86, right: 0.70, bottom: 0.58 };
const cam = { yaw: -0.55, pitch: 0.28, zoom: 1.0 };
const CAM_W = 540, CAM_H = 580, CAM_DIST = 46, CAM_SCALE = 7.6;

function overlayEnabled(id) {
  const cb = els.ovToggles.querySelector(`input[data-part="${id}"]`);
  return cb ? cb.checked : true;
}

function buildBoxes() {
  const map = uvMap();
  const boxes = [];
  for (const layer of ['base', 'overlay']) {
    for (const id of Object.keys(map[layer])) {
      const f = map[layer][id];
      const w = f.front[2], h = f.front[3], d = f.top[3];
      const pos = PART_POS[id];
      const inf = layer === 'overlay' ? (id === 'head' ? 0.5 : 0.25) : 0;
      boxes.push({
        id,
        layer,
        enabled: layer === 'base' || overlayEnabled(id),
        min: [pos[0] - inf, pos[1] - inf, pos[2] - inf],
        size: [w + 2 * inf, h + 2 * inf, d + 2 * inf],
        faces: f,
      });
    }
  }
  return boxes;
}

/** Quad tekstur satu face (koordinat karakter + UV per sudut). */
function quadsFor(b) {
  const [x, y, z] = b.min;
  const [w, h, d] = b.size;
  const F = b.faces;
  const uv = (face) => {
    const r = F[face];
    return [[0, 0], [r[2], 0], [r[2], r[3]], [0, r[3]]];
  };
  const mk = (face, c) => ({ face, c, uv: uv(face), id: b.id, layer: b.layer });
  return [
    mk('front', [[x, y, z + d], [x + w, y, z + d], [x + w, y + h, z + d], [x, y + h, z + d]]),
    mk('back', [[x + w, y, z], [x, y, z], [x, y + h, z], [x + w, y + h, z]]),
    mk('right', [[x, y, z], [x, y, z + d], [x, y + h, z + d], [x, y + h, z]]),
    mk('left', [[x + w, y, z + d], [x + w, y, z], [x + w, y + h, z], [x + w, y + h, z + d]]),
    mk('top', [[x, y, z], [x + w, y, z], [x + w, y, z + d], [x, y, z + d]]),
    mk('bottom', [[x, y + h, z], [x + w, y + h, z], [x + w, y + h, z + d], [x, y + h, z + d]]),
  ];
}

/** Proyeksi pinhole sederhana (yaw + pitch + perspektif). */
function project(c) {
  const X = c[0] - 4, Y = -(c[1] - 16), Z = c[2] - 2;
  const cy = Math.cos(cam.yaw), sy = Math.sin(cam.yaw);
  const x1 = X * cy + Z * sy;
  const z1 = -X * sy + Z * cy;
  const cp = Math.cos(cam.pitch), sp = Math.sin(cam.pitch);
  const y2 = Y * cp - z1 * sp;
  const z2 = Y * sp + z1 * cp;
  const f = (CAM_DIST / (CAM_DIST - z2)) * cam.zoom * CAM_SCALE;
  return [CAM_W / 2 + x1 * f, CAM_H / 2 + 20 - y2 * f, z2];
}

/** Isi satu segitiga (barycentric) ke buffer kanvas. */
function fillTri(dst, dstW, p, uv, tex, opts) {
  const [x0, y0] = p[0], [x1, y1] = p[1], [x2, y2] = p[2];
  const area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
  if (!Number.isFinite(area) || Math.abs(area) < 1e-9) return;
  const inv = 1 / area;
  const minX = Math.max(0, Math.floor(Math.min(x0, x1, x2) - 0.5));
  const maxX = Math.min(CAM_W - 1, Math.ceil(Math.max(x0, x1, x2) + 0.5));
  const minY = Math.max(0, Math.floor(Math.min(y0, y1, y2) - 0.5));
  const maxY = Math.min(CAM_H - 1, Math.ceil(Math.max(y0, y1, y2) + 0.5));
  const { alphaMul, light, solid } = opts;
  for (let py = minY; py <= maxY; py++) {
    for (let px = minX; px <= maxX; px++) {
      const X = px + 0.5, Y = py + 0.5;
      const l0 = ((x2 - x1) * (Y - y1) - (y2 - y1) * (X - x1)) * inv;
      const l1 = ((x0 - x2) * (Y - y2) - (y0 - y2) * (X - x2)) * inv;
      const l2 = 1 - l0 - l1;
      if (l0 < -1e-6 || l1 < -1e-6 || l2 < -1e-6) continue;
      let r, g, b, a;
      if (solid) {
        r = solid[0]; g = solid[1]; b = solid[2]; a = 255;
      } else {
        const su = l0 * uv[0][0] + l1 * uv[1][0] + l2 * uv[2][0];
        const sv = l0 * uv[0][1] + l1 * uv[1][1] + l2 * uv[2][1];
        const ix = Math.min(SKIN - 1, Math.max(0, Math.floor(su)));
        const iy = Math.min(SKIN - 1, Math.max(0, Math.floor(sv)));
        const o = (iy * SKIN + ix) * 4;
        r = state.pixels[o]; g = state.pixels[o + 1];
        b = state.pixels[o + 2]; a = state.pixels[o + 3];
      }
      const alpha = (a / 255) * alphaMul;
      if (alpha <= 0.003) continue;
      const o = (py * dstW + px) * 4;
      const sr = Math.min(255, r * light);
      const sg = Math.min(255, g * light);
      const sb = Math.min(255, b * light);
      dst[o] = sr * alpha + dst[o] * (1 - alpha);
      dst[o + 1] = sg * alpha + dst[o + 1] * (1 - alpha);
      dst[o + 2] = sb * alpha + dst[o + 2] * (1 - alpha);
      dst[o + 3] = Math.min(255, alpha * 255 + dst[o + 3] * (1 - alpha));
    }
  }
}

function drawQuad(dst, pts, uv, opts) {
  fillTri(dst, CAM_W, [pts[0], pts[1], pts[2]], [uv[0], uv[1], uv[2]], null, opts);
  fillTri(dst, CAM_W, [pts[0], pts[2], pts[3]], [uv[0], uv[2], uv[3]], null, opts);
}

/** Kumpulan quad kubus padat (untuk voxel) pada satu texel layer luar. */
function texelCubes(b, thickness) {
  const [x, y, z] = b.min;
  const [w, h, d] = b.size;
  const cubes = [];
  const tex = state.pixels;
  for (const [face, rect] of Object.entries(b.faces)) {
    const [fx, fy, fw, fh] = rect;
    for (let v = 0; v < fh; v++) {
      for (let u = 0; u < fw; u++) {
        const o = ((fy + v) * SKIN + fx + u) * 4;
        if (tex[o + 3] === 0) continue;
        const col = [tex[o], tex[o + 1], tex[o + 2]];
        let min, size;
        if (face === 'front') {
          min = [x + u, y + v, z + d]; size = [1, 1, thickness];
        } else if (face === 'back') {
          min = [x + w - 1 - u, y + v, z - thickness]; size = [1, 1, thickness];
        } else if (face === 'right') {
          min = [x - thickness, y + v, z + u]; size = [thickness, 1, 1];
        } else if (face === 'left') {
          min = [x + w, y + v, z + d - 1 - u]; size = [thickness, 1, 1];
        } else if (face === 'top') {
          min = [x + u, y - thickness, z + v]; size = [1, thickness, 1];
        } else {
          min = [x + w - 1 - u, y + h, z + v]; size = [1, thickness, 1];
        }
        cubes.push({ min, size, col });
      }
    }
  }
  return cubes;
}

function solidCubeQuads(min, size) {
  const [x, y, z] = min;
  const [w, h, d] = size;
  const uv = [[0, 0], [1, 0], [1, 1], [0, 1]];
  return [
    { face: 'front', c: [[x, y, z + d], [x + w, y, z + d], [x + w, y + h, z + d], [x, y + h, z + d]], uv },
    { face: 'back', c: [[x + w, y, z], [x, y, z], [x, y + h, z], [x + w, y + h, z]], uv },
    { face: 'right', c: [[x, y, z], [x, y, z + d], [x, y + h, z + d], [x, y + h, z]], uv },
    { face: 'left', c: [[x + w, y, z + d], [x + w, y, z], [x + w, y + h, z], [x + w, y + h, z + d]], uv },
    { face: 'top', c: [[x, y, z], [x + w, y, z], [x + w, y, z + d], [x, y, z + d]], uv },
    { face: 'bottom', c: [[x, y + h, z], [x + w, y + h, z], [x + w, y + h, z + d], [x, y + h, z + d]], uv },
  ];
}

let lastPick = [];

function draw3D() {
  if (!state.wasm || !state.recipe) return;
  const canvas = els.c3d;
  const ctx = canvas.getContext('2d');
  const img = ctx.createImageData(CAM_W, CAM_H);
  const dst = img.data;
  const mode = els.viewMode.value;
  const alphaMul = Number(els.ovAlpha.value) / 100;

  const boxes = buildBoxes().filter((b) => {
    if (!b.enabled) return false;
    if (mode === 'base') return b.layer === 'base';
    if (mode === 'overlay') return b.layer === 'overlay';
    return true;
  });

  const entries = [];
  for (const b of boxes) {
    if (mode === 'voxel' && b.layer === 'overlay') {
      const T = Number(els.voxelThick.value) / 10;
      for (const cube of texelCubes(b, T)) {
        const cmin = cube.min, csz = cube.size;
        const center = [cmin[0] + csz[0] / 2, cmin[1] + csz[1] / 2, cmin[2] + csz[2] / 2];
        const dc = project(center)[2];
        for (const q of solidCubeQuads(cmin, csz)) {
          const fc = [
            (q.c[0][0] + q.c[2][0]) / 2,
            (q.c[0][1] + q.c[2][1]) / 2,
            (q.c[0][2] + q.c[2][2]) / 2,
          ];
          const df = project(fc)[2];
          if (df <= dc) continue; // menghadap belakang
          const pts = q.c.map(project);
          entries.push({
            depth: df,
            kind: 'solid',
            pts,
            uv: q.uv,
            face: q.face,
            col: cube.col,
            alphaMul,
          });
        }
      }
    } else {
      for (const q of quadsFor(b)) {
        const pts = q.c.map(project);
        const depth = (pts[0][2] + pts[1][2] + pts[2][2] + pts[3][2]) / 4;
        entries.push({
          depth,
          kind: 'tex',
          pts,
          uv: q.uv,
          face: q.face,
          id: q.id,
          layer: q.layer,
          alphaMul: q.layer === 'overlay' ? alphaMul : 1,
        });
      }
    }
  }

  entries.sort((a, b) => a.depth - b.depth);
  lastPick = [];
  for (const e of entries) {
    const light = LIGHT[e.face] ?? 1;
    if (e.kind === 'tex') {
      drawQuad(dst, e.pts, e.uv, { alphaMul: e.alphaMul, light, solid: null });
      lastPick.push({ pts: e.pts, id: e.id });
    } else {
      drawQuad(dst, e.pts, e.uv, { alphaMul: e.alphaMul, light, solid: e.col });
    }
  }
  ctx.putImageData(img, 0, 0);
}

function pointInPoly(pt, poly) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i], [xj, yj] = poly[j];
    if ((yi > pt[1]) !== (yj > pt[1]) &&
        pt[0] < ((xj - xi) * (pt[1] - yi)) / (yj - yi) + xi) {
      inside = !inside;
    }
  }
  return inside;
}

// ---- Interaksi preview3D ----
function bindView3D() {
  const canvas = els.c3d;
  let dragging = false, moved = false, lx = 0, ly = 0;
  const pointers = new Map();
  let pinchDist = 0;

  canvas.addEventListener('pointerdown', (e) => {
    canvas.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, [e.clientX, e.clientY]);
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      pinchDist = Math.hypot(a[0] - b[0], a[1] - b[1]);
      return;
    }
    dragging = true; moved = false; lx = e.clientX; ly = e.clientY;
  });
  canvas.addEventListener('pointermove', (e) => {
    if (pointers.has(e.pointerId)) pointers.set(e.pointerId, [e.clientX, e.clientY]);
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const d = Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (pinchDist > 0) {
        cam.zoom = Math.min(3, Math.max(0.35, cam.zoom * (d / pinchDist)));
        dirty.draw3d();
      }
      pinchDist = d;
      return;
    }
    if (!dragging) return;
    const dx = e.clientX - lx, dy = e.clientY - ly;
    if (Math.abs(dx) + Math.abs(dy) > 2) moved = true;
    cam.yaw += dx * 0.011;
    cam.pitch = Math.max(-1.3, Math.min(1.3, cam.pitch + dy * 0.011));
    lx = e.clientX; ly = e.clientY;
    dirty.draw3d();
  });
  const up = (e) => {
    pointers.delete(e.pointerId);
    if (pointers.size < 2) pinchDist = 0;
    if (dragging && !moved) pickPart(e);
    dragging = false;
  };
  canvas.addEventListener('pointerup', up);
  canvas.addEventListener('pointercancel', (e) => pointers.delete(e.pointerId));
  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    cam.zoom = Math.min(3, Math.max(0.35, cam.zoom * (e.deltaY > 0 ? 0.92 : 1.08)));
    dirty.draw3d();
  }, { passive: false });

  els.rotLeft.addEventListener('click', () => { cam.yaw -= 0.4; dirty.draw3d(); });
  els.rotRight.addEventListener('click', () => { cam.yaw += 0.4; dirty.draw3d(); });
  els.rotReset.addEventListener('click', () => {
    cam.yaw = -0.55; cam.pitch = 0.28; cam.zoom = 1; dirty.draw3d();
  });

  els.viewMode.addEventListener('change', () => {
    els.voxelThickLabel.hidden = els.viewMode.value !== 'voxel';
    dirty.draw3d();
  });
  els.ovAlpha.addEventListener('input', () => dirty.draw3d());
  els.voxelThick.addEventListener('input', () => dirty.draw3d());
  els.ovToggles.addEventListener('change', () => dirty.draw3d());
}

function pickPart(e) {
  const rect = els.c3d.getBoundingClientRect();
  const sx = (e.clientX - rect.left) * (CAM_W / rect.width);
  const sy = (e.clientY - rect.top) * (CAM_H / rect.height);
  // Dari entri terdekat (array sudah diurutkan, akhir = terdekat).
  for (let i = lastPick.length - 1; i >= 0; i--) {
    if (pointInPoly([sx, sy], lastPick[i].pts)) {
      focusPart(lastPick[i].id);
      return;
    }
  }
}

function focusPart(id) {
  state.focusPart = id;
  switchTab('tab-edit');
  dirty.editor = true;
  els.cedit.scrollIntoView({ behavior: 'smooth', block: 'center' });
}

function switchTab(tabId) {
  document.querySelectorAll('.tabs button').forEach((x) => {
    x.classList.toggle('active', x.dataset.tab === tabId);
  });
  document.querySelectorAll('.tab').forEach((x) => {
    x.classList.toggle('active', x.id === tabId);
  });
}

// =========================================================================
// TAB UV
// =========================================================================
function drawUV() {
  if (!state.wasm || !state.recipe) return;
  const canvas = els.cuv;
  const ctx = canvas.getContext('2d');
  const S = 8; //8x
  // Latar kotak-kotak
  ctx.fillStyle = '#0b0f16';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  for (let y = 0; y < SKIN; y++) {
    for (let x = 0; x < SKIN; x++) {
      if ((x + y) % 2 === 0) {
        ctx.fillStyle = '#12161f';
        ctx.fillRect(x * S, y * S, S, S);
      }
    }
  }
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(state.texture, 0, 0, canvas.width, canvas.height);

  const map = uvMap();
  const highlight = els.uvHighlight.value;
  const strokeLayer = (layer, color) => {
    for (const id of Object.keys(map[layer])) {
      for (const face of Object.keys(map[layer][id])) {
        const [x, y, w, h] = map[layer][id][face];
        ctx.strokeStyle = color;
        ctx.lineWidth = layer === 'overlay' ? 2 : 1.5;
        ctx.strokeRect(x * S + 0.5, y * S + 0.5, w * S - 1, h * S - 1);
        if (face === 'front') {
          ctx.fillStyle = color;
          ctx.font = '10px monospace';
          ctx.fillText(`${layer === 'base' ? 'B' : 'O'}:${id}`, x * S + 3, y * S + 12);
        }
      }
    }
  };
  strokeLayer('base', 'rgba(88,166,255,.9)');
  strokeLayer('overlay', 'rgba(124,92,255,.95)');

  // Menyorot: layer lain diredupkan
  const dim = (layer) => {
    ctx.fillStyle = 'rgba(5,8,13,.62)';
    for (const r of layerRects(layer)) {
      ctx.fillRect(r.x * S, r.y * S, r.w * S, r.h * S);
    }
  };
  if (highlight === 'base') dim('overlay');
  if (highlight === 'overlay') dim('base');
}

els.uvHighlight.addEventListener('change', () => { dirty.uv = true; });

// =========================================================================
// EDITOR PIKSEL
// =========================================================================
const ED_ZOOM = 10;

function rgbaAt(x, y) {
  if (x < 0 || y < 0 || x >= SKIN || y >= SKIN) return [0, 0, 0, 0];
  const o = (y * SKIN + x) * 4;
  return [state.pixels[o], state.pixels[o + 1], state.pixels[o + 2], state.pixels[o + 3]];
}

function writePx(x, y, c) {
  if (x < 0 || y < 0 || x >= SKIN || y >= SKIN) return;
  const o = (y * SKIN + x) * 4;
  state.pixels[o] = c[0];
  state.pixels[o + 1] = c[1];
  state.pixels[o + 2] = c[2];
  state.pixels[o + 3] = c[3];
}

function hexToRgba(hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return [255, 255, 255, 255];
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255, 255];
}

function inEditLayer(x, y) {
  const layer = els.editLayer.value;
  if (layer === 'both') return true;
  return layerRects(layer).some((r) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h);
}

/** Cari {part, face, layer, u, v} untuk piksel (x,y). */
function findTexel(x, y) {
  const map = uvMap();
  for (const layer of ['base', 'overlay']) {
    for (const id of Object.keys(map[layer])) {
      for (const face of Object.keys(map[layer][id])) {
        const [rx, ry, w, h] = map[layer][id][face];
        if (x >= rx && x < rx + w && y >= ry && y < ry + h) {
          return { layer, part: id, face, u: x - rx, v: y - ry, w, h, rx, ry };
        }
      }
    }
  }
  return null;
}

const MIRROR_OF = {
  right_arm: 'left_arm', left_arm: 'right_arm',
  right_leg: 'left_leg', left_leg: 'right_leg',
};

function mirrorTexel(x, y) {
  const t = findTexel(x, y);
  if (!t) return null;
  const target = MIRROR_OF[t.part] || t.part;
  const map = uvMap()[t.layer][target];
  if (!map || !map[t.face]) return null;
  const [rx, ry, w] = map[t.face];
  return [rx + (w - 1 - t.u), ry + t.v];
}

function pushUndo() {
  state.undo.push(new Uint8ClampedArray(state.pixels));
  if (state.undo.length > 60) state.undo.shift();
  state.redo.length = 0;
}

function commitEdit() {
  state.editsDirty = true;
  els.jsonStatus.textContent = '⚠ edit piksel belum tersimpan di resep (Render ulang akan menimpanya)';
  pushTexture();
  markAllDirty();
}

function setPixel(x, y, c) {
  if (!inEditLayer(x, y)) return;
  writePx(x, y, c);
  if (els.mirror.checked) {
    const m = mirrorTexel(x, y);
    if (m && inEditLayer(m[0], m[1])) writePx(m[0], m[1], c);
  }
}

function drawLine(x0, y0, x1, y1, c) {
  const dx = Math.abs(x1 - x0), dy = -Math.abs(y1 - y0);
  const sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
  let err = dx + dy;
  let x = x0, y = y0;
  for (;;) {
    setPixel(x, y, c);
    if (x === x1 && y === y1) break;
    const e2 = 2 * err;
    if (e2 >= dy) { err += dy; x += sx; }
    if (e2 <= dx) { err += dx; y += sy; }
  }
}

function drawRect(x0, y0, x1, y1, c) {
  const [ax, bx] = x0 <= x1 ? [x0, x1] : [x1, x0];
  const [ay, by] = y0 <= y1 ? [y0, y1] : [y1, y0];
  for (let x = ax; x <= bx; x++) { setPixel(x, ay, c); setPixel(x, by, c); }
  for (let y = ay; y <= by; y++) { setPixel(ax, y, c); setPixel(bx, y, c); }
}

function bucketFill(x, y, c) {
  const target = rgbaAt(x, y);
  if (target.every((v, i) => v === c[i])) return;
  const seen = new Uint8Array(SKIN * SKIN);
  const stack = [[x, y]];
  while (stack.length) {
    const [px, py] = stack.pop();
    if (px < 0 || py < 0 || px >= SKIN || py >= SKIN) continue;
    const idx = py * SKIN + px;
    if (seen[idx]) continue;
    seen[idx] = 1;
    if (!inEditLayer(px, py)) continue;
    const cur = rgbaAt(px, py);
    if (cur[0] !== target[0] || cur[1] !== target[1] ||
        cur[2] !== target[2] || cur[3] !== target[3]) continue;
    writePx(px, py, c);
    stack.push([px + 1, py], [px - 1, py], [px, py + 1], [px, py - 1]);
  }
}

function drawEditor() {
  if (!state.wasm || !state.recipe) return;
  const canvas = els.cedit;
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = '#0b0f16';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(state.texture, 0, 0, canvas.width, canvas.height);

  // Redupkan layer yang tidak diedit
  const layer = els.editLayer.value;
  const dimColor = 'rgba(11,15,22,.62)';
  ctx.fillStyle = dimColor;
  if (layer === 'base') {
    for (const r of layerRects('overlay')) {
      ctx.fillRect(r.x * ED_ZOOM, r.y * ED_ZOOM, r.w * ED_ZOOM, r.h * ED_ZOOM);
    }
  } else if (layer === 'overlay') {
    for (const r of layerRects('base')) {
      ctx.fillRect(r.x * ED_ZOOM, r.y * ED_ZOOM, r.w * ED_ZOOM, r.h * ED_ZOOM);
    }
  }

  // Grid
  ctx.strokeStyle = 'rgba(255,255,255,.07)';
  ctx.lineWidth = 1;
  for (let i = 0; i <= SKIN; i++) {
    ctx.beginPath(); ctx.moveTo(i * ED_ZOOM + .5, 0); ctx.lineTo(i * ED_ZOOM + .5, canvas.height); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(0, i * ED_ZOOM + .5); ctx.lineTo(canvas.width, i * ED_ZOOM + .5); ctx.stroke();
  }

  // Sorot bagian fokus (klik dari preview3D)
  if (state.focusPart) {
    ctx.strokeStyle = '#ffb020';
    ctx.lineWidth = 2;
    for (const lay of ['base', 'overlay']) {
      const map = uvMap()[lay][state.focusPart];
      if (!map) continue;
      for (const face of Object.keys(map)) {
        const [x, y, w, h] = map[face];
        ctx.strokeRect(x * ED_ZOOM - 1, y * ED_ZOOM - 1, w * ED_ZOOM + 2, h * ED_ZOOM + 2);
      }
    }
  }
}

function edPos(e) {
  const rect = els.cedit.getBoundingClientRect();
  const scale = els.cedit.width / rect.width;
  const x = Math.floor(((e.clientX - rect.left) * scale) / ED_ZOOM);
  const y = Math.floor(((e.clientY - rect.top) * scale) / ED_ZOOM);
  return [x, y];
}

function bindEditor() {
  let op = null; // {tool, start, last, snap}

  els.cedit.addEventListener('pointerdown', (e) => {
    if (!state.wasm) return;
    els.cedit.setPointerCapture(e.pointerId);
    const [x, y] = edPos(e);
    if (x < 0 || y < 0 || x >= SKIN || y >= SKIN) return;
    const tool = els.tool.value;
    const color = hexToRgba(state.color);

    if (tool === 'eyedropper') {
      const c = rgbaAt(x, y);
      if (c[3] > 0) {
        state.color = '#' + c.slice(0, 3).map((v) => v.toString(16).padStart(2, '0')).join('');
        els.colorPicker.value = state.color;
        renderPalette();
      }
      return;
    }

    pushUndo();
    op = { tool, start: [x, y], last: [x, y], snap: new Uint8ClampedArray(state.pixels), color };

    if (tool === 'pencil') setPixel(x, y, color);
    else if (tool === 'eraser') setPixel(x, y, [0, 0, 0, 0]);
    else if (tool === 'bucket') { bucketFill(x, y, color); commitEdit(); op = null; }
    else if (tool === 'line' || tool === 'rect') { /* menunggu pointerup */ }
    els.coordHint.textContent = `(${x}, ${y})`;
    dirty.editor = true;
  });

  els.cedit.addEventListener('pointermove', (e) => {
    const [x, y] = edPos(e);
    els.coordHint.textContent = (x >= 0 && y >= 0 && x < SKIN && y < SKIN) ? `(${x}, ${y})` : '—';
    if (!op) return;
    const color = op.color;
    if (op.tool === 'pencil' || op.tool === 'eraser') {
      const c = op.tool === 'eraser' ? [0, 0, 0, 0] : color;
      drawLine(op.last[0], op.last[1], x, y, c);
      op.last = [x, y];
      pushTexture();
      dirty.editor = true; dirty.draw3d(); dirty.uv = true;
    } else if (op.tool === 'line' || op.tool === 'rect') {
      state.pixels.set(op.snap);
      if (op.tool === 'line') drawLine(op.start[0], op.start[1], x, y, color);
      else drawRect(op.start[0], op.start[1], x, y, color);
      pushTexture();
      dirty.editor = true; dirty.draw3d(); dirty.uv = true;
    }
  });

  const finish = (e) => {
    if (!op) return;
    const [x, y] = edPos(e);
    const color = op.color;
    if (op.tool === 'line') {
      state.pixels.set(op.snap);
      drawLine(op.start[0], op.start[1], x, y, color);
    } else if (op.tool === 'rect') {
      state.pixels.set(op.snap);
      drawRect(op.start[0], op.start[1], x, y, color);
    }
    commitEdit();
    op = null;
  };
  els.cedit.addEventListener('pointerup', finish);
  els.cedit.addEventListener('pointercancel', () => { op = null; });

  els.btnUndo.addEventListener('click', () => {
    if (!state.undo.length) return;
    state.redo.push(new Uint8ClampedArray(state.pixels));
    state.pixels.set(state.undo.pop());
    pushTexture(); markAllDirty();
    els.jsonStatus.textContent = '↶ undo';
  });
  els.btnRedo.addEventListener('click', () => {
    if (!state.redo.length) return;
    state.undo.push(new Uint8ClampedArray(state.pixels));
    state.pixels.set(state.redo.pop());
    pushTexture(); markAllDirty();
    els.jsonStatus.textContent = '↷ redo';
  });

  els.tool.addEventListener('change', () => { dirty.editor = true; });
  els.editLayer.addEventListener('change', () => { dirty.editor = true; });
  els.mirror.addEventListener('change', () => { dirty.editor = true; });

  els.colorPicker.addEventListener('input', () => {
    state.color = els.colorPicker.value;
    if (!state.palette.includes(state.color)) state.palette.push(state.color);
    renderPalette();
  });

  els.btnCopySide.addEventListener('click', () => {
    if (!state.wasm) return;
    pushUndo();
    const map = uvMap();
    for (const layer of ['base', 'overlay']) {
      for (const [srcId, dstId] of [['right_arm', 'left_arm'], ['right_leg', 'left_leg']]) {
        const src = map[layer][srcId], dst = map[layer][dstId];
        if (!src || !dst) continue;
        for (const face of Object.keys(src)) {
          const [sx, sy, sw, sh] = src[face];
          const [dx, dy, dw, dh] = dst[face];
          for (let v = 0; v < Math.min(sh, dh); v++) {
            for (let u = 0; u < Math.min(sw, dw); u++) {
              const c = rgbaAt(sx + u, sy + v);
              writePx(dx + (dw - 1 - u), dy + v, c);
            }
          }
        }
      }
    }
    commitEdit();
    els.jsonStatus.textContent = '✓ disalin ke sisi lawan';
  });
}

// =========================================================================
// MODE FOTO → PIKSEL (tanpa AI)
// =========================================================================
state.photo = null; // {img, crop:{x,y,s}}
state.photoResult = null;

function fitRect(cw, ch, iw, ih) {
  const s = Math.min(cw / iw, ch / ih);
  return { s, ox: (cw - iw * s) / 2, oy: (ch - ih * s) / 2 };
}

function drawPhotoStage() {
  const p = state.photo;
  if (!p) return;
  const canvas = els.cphoto;
  const ctx = canvas.getContext('2d');
  const f = fitRect(canvas.width, canvas.height, p.img.width, p.img.height);
  ctx.fillStyle = '#0b0f16';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.drawImage(p.img, f.ox, f.oy, p.img.width * f.s, p.img.height * f.s);
  const rx = f.ox + p.crop.x * f.s;
  const ry = f.oy + p.crop.y * f.s;
  const rs = p.crop.s * f.s;
  ctx.fillStyle = 'rgba(0,0,0,.45)';
  ctx.fillRect(0, 0, canvas.width, ry);
  ctx.fillRect(0, ry + rs, canvas.width, canvas.height - ry - rs);
  ctx.fillRect(0, ry, rx, rs);
  ctx.fillRect(rx + rs, ry, canvas.width - rx - rs, rs);
  ctx.strokeStyle = '#58a6ff';
  ctx.lineWidth = 2;
  ctx.strokeRect(rx, ry, rs, rs);
  ctx.fillStyle = '#58a6ff';
  ctx.fillRect(rx + rs - 8, ry + rs - 8, 10, 10);
  p._view = { f, rx, ry, rs };
}

function medianCut(pixels, maxColors) {
  let boxes = [pixels.slice()];
  while (boxes.length < maxColors) {
    let bi = -1, bestRange = 0, bestCh = 0;
    boxes.forEach((box, i) => {
      if (box.length < 2) return;
      for (let ch = 0; ch < 3; ch++) {
        let mn = 255, mx = 0;
        for (const px of box) { mn = Math.min(mn, px[ch]); mx = Math.max(mx, px[ch]); }
        const r = mx - mn;
        if (r > bestRange) { bestRange = r; bi = i; bestCh = ch; }
      }
    });
    if (bi < 0 || bestRange === 0) break;
    const box = boxes[bi];
    box.sort((a, b) => a[bestCh] - b[bestCh]);
    const mid = box.length >> 1;
    boxes.splice(bi, 1, box.slice(0, mid), box.slice(mid));
  }
  return boxes.filter((b) => b.length).map((box) => {
    const a = [0, 0, 0];
    for (const px of box) { a[0] += px[0]; a[1] += px[1]; a[2] += px[2]; }
    return [Math.round(a[0] / box.length), Math.round(a[1] / box.length), Math.round(a[2] / box.length)];
  });
}

function nearestIdx(pal, c) {
  let best = 0, bd = Infinity;
  pal.forEach((p, i) => {
    const d = (p[0] - c[0]) ** 2 + (p[1] - c[1]) ** 2 + (p[2] - c[2]) ** 2;
    if (d < bd) { bd = d; best = i; }
  });
  return best;
}

function processPhoto() {
  const p = state.photo;
  if (!p) return;
  //1. Resample crop ->8x8 (averaging lewat canvas)
  const c8 = document.createElement('canvas');
  c8.width = 8; c8.height = 8;
  const ctx = c8.getContext('2d');
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(p.img, p.crop.x, p.crop.y, p.crop.s, p.crop.s, 0, 0, 8, 8);
  const src = ctx.getImageData(0, 0, 8, 8).data;

  //2. Kecerahan / kontras / saturasi
  const bright = Number(els.phBright.value) * 2;
  const contrast = Number(els.phContrast.value) * 2.5;
  const sat = Number(els.phSat.value);
  const cf = (259 * (contrast + 255)) / (255 * (259 - contrast));
  const pixels = [];
  for (let i = 0; i < 64; i++) {
    let r = src[i * 4], g = src[i * 4 + 1], b = src[i * 4 + 2];
    r = cf * (r - 128) + 128 + bright;
    g = cf * (g - 128) + 128 + bright;
    b = cf * (b - 128) + 128 + bright;
    const lum = 0.299 * r + 0.587 * g + 0.114 * b;
    const f = 1 + sat / 50;
    r = lum + (r - lum) * f;
    g = lum + (g - lum) * f;
    b = lum + (b - lum) * f;
    pixels.push([
      Math.max(0, Math.min(255, Math.round(r))),
      Math.max(0, Math.min(255, Math.round(g))),
      Math.max(0, Math.min(255, Math.round(b))),
    ]);
  }

  //3. Quantize: median cut maks N warna
  const maxC = Number(els.phColors.value);
  let palette = medianCut(pixels, maxC);
  // dedupe
  palette = palette.filter((c, i) =>
    palette.findIndex((d) => d[0] === c[0] && d[1] === c[1] && d[2] === c[2]) === i);
  if (!palette.length) palette = [[0, 0, 0]];

  //4. Floyd-Steinberg (opsional)
  const useDither = els.phDither.checked;
  const work = pixels.map((c) => c.slice());
  const grid = [];
  for (let y = 0; y < 8; y++) {
    const row = [];
    for (let x = 0; x < 8; x++) {
      const i = y * 8 + x;
      const c = work[i];
      const idx = nearestIdx(palette, c);
      row.push(idx);
      if (useDither) {
        const err = [c[0] - palette[idx][0], c[1] - palette[idx][1], c[2] - palette[idx][2]];
        const put = (xx, yy, w) => {
          if (xx < 0 || yy < 0 || xx > 7 || yy > 7) return;
          const j = yy * 8 + xx;
          for (let ch = 0; ch < 3; ch++) {
            work[j][ch] = Math.max(0, Math.min(255, work[j][ch] + err[ch] * w));
          }
        };
        put(x + 1, y, 7 / 16);
        put(x - 1, y + 1, 3 / 16);
        put(x, y + 1, 5 / 16);
        put(x + 1, y + 1, 1 / 16);
      }
    }
    grid.push(row);
  }

  //5. Tampilkan hasil
  state.photoResult = { palette, grid };
  const out = els.cresult.getContext('2d');
  const img = out.createImageData(8, 8);
  for (let y = 0; y < 8; y++) {
    for (let x = 0; x < 8; x++) {
      const c = palette[grid[y][x]];
      const o = (y * 8 + x) * 4;
      img.data[o] = c[0]; img.data[o + 1] = c[1]; img.data[o + 2] = c[2]; img.data[o + 3] = 255;
    }
  }
  const tmp = document.createElement('canvas');
  tmp.width = 8; tmp.height = 8;
  tmp.getContext('2d').putImageData(img, 0, 0);
  out.imageSmoothingEnabled = false;
  out.clearRect(0, 0, 128, 128);
  out.drawImage(tmp, 0, 0, 128, 128);
}

function bindPhoto() {
  els.photoInput.addEventListener('change', async () => {
    const file = els.photoInput.files[0];
    if (!file) return;
    try {
      const url = URL.createObjectURL(file);
      const img = new Image();
      await new Promise((res, rej) => { img.onload = res; img.onerror = rej; img.src = url; });
      URL.revokeObjectURL(url);
      const s = Math.min(img.width, img.height) * 0.6;
      state.photo = {
        img,
        crop: { x: (img.width - s) / 2, y: (img.height - s) / 2, s },
      };
      els.photoStage.hidden = false;
      drawPhotoStage();
      processPhoto();
    } catch {
      showError('Gagal memuat foto.');
    }
  });

  let drag = null;
  els.cphoto.addEventListener('pointerdown', (e) => {
    const p = state.photo;
    if (!p || !p._view) return;
    els.cphoto.setPointerCapture(e.pointerId);
    const rect = els.cphoto.getBoundingClientRect();
    const scale = els.cphoto.width / rect.width;
    const mx = (e.clientX - rect.left) * scale;
    const my = (e.clientY - rect.top) * scale;
    const { rx, ry, rs } = p._view;
    const onHandle = Math.abs(mx - (rx + rs)) < 14 && Math.abs(my - (ry + rs)) < 14;
    drag = { mx, my, crop: { ...p.crop }, onHandle };
  });
  els.cphoto.addEventListener('pointermove', (e) => {
    const p = state.photo;
    if (!p || !drag || !p._view) return;
    const rect = els.cphoto.getBoundingClientRect();
    const scale = els.cphoto.width / rect.width;
    const mx = (e.clientX - rect.left) * scale;
    const my = (e.clientY - rect.top) * scale;
    const { f } = p._view;
    const dx = (mx - drag.mx) / f.s;
    const dy = (my - drag.my) / f.s;
    if (drag.onHandle) {
      const ns = Math.max(8, Math.min(drag.crop.s + Math.max(dx, dy), Math.min(p.img.width, p.img.height)));
      p.crop.s = ns;
      p.crop.x = Math.min(drag.crop.x, p.img.width - ns);
      p.crop.y = Math.min(drag.crop.y, p.img.height - ns);
    } else {
      p.crop.x = Math.max(0, Math.min(drag.crop.x + dx, p.img.width - p.crop.s));
      p.crop.y = Math.max(0, Math.min(drag.crop.y + dy, p.img.height - p.crop.s));
    }
    drawPhotoStage();
  });
  const endDrag = () => { if (drag) { drag = null; processPhoto(); } };
  els.cphoto.addEventListener('pointerup', endDrag);
  els.cphoto.addEventListener('pointercancel', () => { drag = null; });

  for (const el of [els.phBright, els.phContrast, els.phSat, els.phColors, els.phDither]) {
    el.addEventListener('input', processPhoto);
    el.addEventListener('change', processPhoto);
  }

  els.btnPasteFace.addEventListener('click', () => {
    if (!state.photoResult || !state.recipe) return;
    state.recipe.pixels.palette = state.photoResult.palette.map(
      (c) => '#' + c.map((v) => v.toString(16).padStart(2, '0')).join('').toUpperCase());
    state.recipe.pixels.base = state.recipe.pixels.base || {};
    state.recipe.pixels.base.head_front = state.photoResult.grid.map((r) => r.slice());
    applyRender();
    switchTab('tab-edit');
    state.focusPart = 'head';
    els.jsonStatus.textContent = '✓ foto ditempel ke head_front — sekarang bisa diedit';
  });
}

// =========================================================================
// Init
// =========================================================================
(async function init() {
  bindView3D();
  bindEditor();
  bindPhoto();

  await initWasm();
  if (state.wasm) {
    state.recipe = JSON.parse(state.wasm.sanitize_json('{}'));
    applyRender();
    renderHistory();
  }
  scheduleDraw();
})();
