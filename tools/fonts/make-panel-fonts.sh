#!/bin/sh
# Make the three static Archivo cuts that the panel layouts use, from the
# variable font of Google Fonts. Needs fonttools (pip install fonttools).
#
#   sh tools/fonts/make-panel-fonts.sh
#
# The output goes to crates/gatefold-render/fonts/.
set -eu
out="$(dirname "$0")/../../crates/gatefold-render/fonts"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl -sSfL -o "$work/vf.ttf" \
  "https://github.com/google/fonts/raw/main/ofl/archivo/Archivo%5Bwdth%2Cwght%5D.ttf"
# name:width:weight
for spec in display:62:900 bold:87.5:700 text:100:500; do
  name=${spec%%:*}
  rest=${spec#*:}
  width=${rest%%:*}
  weight=${rest#*:}
  fonttools varLib.instancer "$work/vf.ttf" "wdth=$width" "wght=$weight" -q -o "$work/$name.ttf"
  pyftsubset "$work/$name.ttf" \
    --unicodes="U+0020-024F,U+0300-036F,U+1E00-1EFF,U+2000-206F,U+20AC,U+2122,U+2150-215F,U+2190-2193,U+2212,U+25CF" \
    --layout-features='kern,liga' --no-hinting --desubroutinize \
    --output-file="$out/archivo-$name.ttf"
done
echo "wrote $out/archivo-{display,bold,text}.ttf"
