#!/usr/bin/env bash
# Rebuild every hairstyle, beard and the stubble of one body from its raw Meshy busts, with the settings each was
# built with (bodies.py, the body's hair entry). Then run build_kit.py [OUT_DIR]. See README.md, "Hair and beards".
# KIT_BODY picks the body (default human-male); HAIR_ONLY=braid,bob rebuilds only those pieces (by file stem without
# hair_, as in the work directory) before the kit. A body made by the body fitter has its kit files in the fitter's
# stage:  PITBORN_ART=$HOME/pitborn-art/bodyfit/human-female-head/stage KIT_BODY=human-female ./run_hair.sh \
#           $HOME/pitborn-art/bodyfit/human-female-head/kit
set -euo pipefail
cd "$(dirname "$0")"
PY="${KIT_PYTHON:-$HOME/dev/warrior/.venv/bin/python}"; BL="${BLENDER:-$HOME/dev/blender-5.3/blender}"
# work dir, pieces dir, stubble source, then one line per piece:
# name  folder  stem  fit flags  cut flags  hair_low flags  triangles  chart centre  edge mm   ("-" for no flags)
mapfile -t ROWS < <("$PY" - <<'PY'
from bodies import ART, KIT, BODY
h = BODY['hair']; pieces = ART + '/' + h['pieces'] if h['pieces'] else KIT
name = lambda p: p['stem'][5:] if p['stem'].startswith('hair_') else p['stem']        # hair_swept -> swept
print(ART + '/' + h['work']); print(pieces)
print(next((name(p) for p in h['styles'] + h['beards'] if p['stem'] == h['stubble']), '-'))
for p in h['styles'] + h['beards']:
    raw = '%s/%s%s/%s_model_a' % (ART, h['busts'], p['folder'], h['date'])
    cut = p['cut'].replace('{paint}', raw + '_base_color.png')
    print('\t'.join([name(p), raw, p['stem'], p['fit'] or '-', cut or '-', p['low'] or '-', str(p['tris']), p['centre'], str(p['edge'])]))
PY
)
W=${ROWS[0]}; K=${ROWS[1]}; STUBBLE=${ROWS[2]}
mkdir -p "$W" "$K/work" "$K/tex"
for row in "${ROWS[@]:3}"; do
  IFS=$'\t' read -r n raw stem fit cut low tris centre edge <<<"$row"
  [ -n "${HAIR_ONLY:-}" ] && [[ ",$HAIR_ONLY," != *",$n,"* ]] && continue
  [ "$fit" = "-" ] && fit=""; [ "$cut" = "-" ] && cut=""; [ "$low" = "-" ] && low=""
  "$PY" hair_fit.py "$raw.glb" "$W/${n}_fit.npz" $fit
  "$PY" hair_cut.py "$W/${n}_fit.npz" "$W/${n}_dense.npz" $cut
  "$BL" -b --factory-startup -P hair_low.py -- "$W/${n}_dense.npz" "$W/${n}_low.npz" "$W/${n}_normal.png" --tris "$tris" --centre "$centre" $low
  "$PY" hair_tex.py "$W/${n}_low.npz" "$W/${n}_dense.npz" "${raw}_base_color.png" "$W/${n}_normal.png" "$K/tex/$stem" --edge "$edge"
  cp "$W/${n}_low.npz" "$K/work/$stem.npz"
done
[ "$STUBBLE" = "-" ] || [ -n "${HAIR_ONLY:-}" ] || "$PY" stubble.py "$W/${STUBBLE}_dense.npz"
"$PY" build_kit.py "$@"
