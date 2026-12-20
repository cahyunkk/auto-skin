#!/usr/bin/env bash
# Emit beberapa blok error dari log sebagai GitHub annotations
# (baris dipisah %0A agar terbaca lewat API check-runs/annotations).
# Pemakaian: annotate.sh <log-file> <judul>
exec python3 - "$1" "${2:-ci}" <<'PY'
import re
import sys

log, title = sys.argv[1], sys.argv[2]
try:
    raw = open(log, errors="replace").read()
except OSError:
    sys.exit(0)

# Buang kode warna ANSI.
text = re.sub(r"\x1b\[[0-9;]*m", "", raw)
lines = text.splitlines()
if not lines:
    sys.exit(0)

err_re = re.compile(r"error(\[|:| )")
skip_re = re.compile(r"^error: could not compile|^warning: build failed")
blocks = []
i = 0
while i < len(lines) and len(blocks) < 9:
    if err_re.match(lines[i]) and not skip_re.match(lines[i]):
        block = [lines[i]]
        i += 1
        while i < len(lines) and len(block) < 14 and not err_re.match(lines[i]):
            block.append(lines[i])
            i += 1
        blocks.append("\n".join(block))
    else:
        i += 1
# Detail kegagalan test (panicked at) — ikut disertakan bila ada.
panic_re = re.compile(r"panicked at|assertion .* failed|left:|right:")
for idx, line in enumerate(lines):
    if len(blocks) >= 10:
        break
    if "panicked at" in line:
        start = max(0, idx - 2)
        block = lines[start : start + 14]
        text_block = "\n".join(block)
        if not any(text_block[:60] in b for b in blocks):
            blocks.append(text_block)
if not blocks:
    blocks = ["\n".join(lines[-25:])]
blocks = blocks[:10]

for block in blocks:
    esc = block.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
    print(f"::error title={title}::{esc}")
sys.exit(1)
PY
