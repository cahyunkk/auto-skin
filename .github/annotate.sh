#!/usr/bin/env bash
# Emit blok error pertama dari sebuah log sebagai SATU GitHub annotation
# (baris dipisah %0A agar bisa dibaca lewat API check-runs/annotations).
# Pemakaian: annotate.sh <log-file> <judul>
set -uo pipefail
log="${1:-}"
title="${2:-ci}"
[ -f "$log" ] || exit 0
# Buang kode warna ANSI dulu supaya pencarian 'error' cocok.
clean=$(sed 's/\x1b\[[0-9;]*m//g' "$log")
block=$(printf '%s\n' "$clean" | awk '/^error(\[|:| )/{f=1} f{print; n++} n>45{exit}')
if [ -z "$block" ]; then
  block=$(printf '%s\n' "$clean" | tail -35)
fi
[ -n "$block" ] || exit 0
esc=$(printf '%s' "$block" | sed 's/%/%25/g' | awk 'BEGIN{ORS=""} NR>1{printf "%%0A"} {printf "%s", $0}')
echo "::error title=${title}::${esc}"
exit 1
