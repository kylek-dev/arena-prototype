#!/usr/bin/env bash
# Generates one image with Nano Banana on the user's Gemini subscription, by
# asking Antigravity CLI (`agy`, signed in to Google) to use its built-in
# image-generator subagent. No API key; it spends subscription quota.
#
# Gemini writes a ~1024px JPEG into agy's conversation folder
# (~/.gemini/antigravity-cli/brain/<id>/). This script finds the new file
# there and copies it to OUT. If OUT is not .jpg/.jpeg, the image is
# converted with Pillow (through uv) and the original JPEG is kept beside it
# as <OUT stem>.source.jpg.
#
# Usage: scripts/gen-image.sh [options] "<prompt>" OUT
#   --ref FILE       reference image to edit or match (repeatable)
#   --aspect RATIO   e.g. 1:1, 16:9, 3:4 (default 1:1)
#   --timeout SECS   give up after this long (default 300)
# Env: AGY_MODEL picks the orchestrating model (see `agy models`).
set -euo pipefail

aspect="1:1"
timeout_s=300
refs=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --ref) refs+=("$(realpath -e "$2")"); shift 2 ;;
    --aspect) aspect="$2"; shift 2 ;;
    --timeout) timeout_s="$2"; shift 2 ;;
    -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
    --) shift; break ;;
    -*) echo "gen-image: unknown option $1" >&2; exit 2 ;;
    *) break ;;
  esac
done
if [[ $# -ne 2 ]]; then
  echo 'usage: scripts/gen-image.sh [--ref FILE]... [--aspect 1:1] [--timeout 300] "<prompt>" OUT' >&2
  exit 2
fi
prompt="$1"
out="$(realpath -m "$2")"
command -v agy >/dev/null || { echo "gen-image: agy (Antigravity CLI) not on PATH" >&2; exit 1; }

brain="$HOME/.gemini/antigravity-cli/brain"
mkdir -p "$(dirname "$out")" "$HOME/.cache"

# One generation at a time, so the newest file in agy's folders is ours.
exec 9>"$HOME/.cache/gen-image.lock"
flock 9

marker="$(mktemp)"
work="$(mktemp -d)"
trap 'rm -rf "$marker" "$work"' EXIT

ask="Use the image-generator subagent to generate exactly one image.
Brief: ${prompt}
Aspect ratio: ${aspect}."
add_dirs=()
if [[ ${#refs[@]} -gt 0 ]]; then
  ask+="
Give the image-generator these reference images and follow them closely:"
  for r in "${refs[@]}"; do
    ask+="
- ${r}"
    add_dirs+=(--add-dir "$(dirname "$r")")
  done
fi
ask+="
Do not run shell commands and do not convert, copy or edit any file. When the image is done, reply with only its absolute file path. If you cannot make it, reply with the reason."

model_args=()
[[ -n "${AGY_MODEL:-}" ]] && model_args=(--model "$AGY_MODEL")

echo "gen-image: generating (up to ${timeout_s}s)..." >&2
set +e
(cd "$work" && timeout "$((timeout_s + 20))" agy -p "$ask" \
  --dangerously-skip-permissions --print-timeout "${timeout_s}s" \
  "${model_args[@]}" "${add_dirs[@]}") >"$work/reply.txt" 2>&1
status=$?
set -e

src="$(find "$brain" -mindepth 2 -maxdepth 2 -type f -newer "$marker" \
  \( -iname '*.jpg' -o -iname '*.jpeg' -o -iname '*.png' -o -iname '*.webp' \) \
  -printf '%T@ %p\n' 2>/dev/null | sort -rn | head -1 | cut -d' ' -f2-)"
if [[ -z "$src" ]]; then
  echo "gen-image: no image was generated (agy exit $status). agy said:" >&2
  tail -20 "$work/reply.txt" >&2
  exit 1
fi

src_ext="${src##*.}"; src_ext="${src_ext,,}"
out_ext="${out##*.}"; out_ext="${out_ext,,}"
[[ "$src_ext" == jpeg ]] && src_ext=jpg
[[ "$out_ext" == jpeg ]] && out_ext=jpg
if [[ "$src_ext" == "$out_ext" ]]; then
  cp "$src" "$out"
else
  keep="${out%.*}.source.${src_ext}"
  cp "$src" "$keep"
  uv run --quiet --no-project --with pillow python -I -c \
    'import sys; from PIL import Image; Image.open(sys.argv[1]).save(sys.argv[2])' \
    "$src" "$out"
  echo "gen-image: original kept at $keep" >&2
fi
echo "$out"
