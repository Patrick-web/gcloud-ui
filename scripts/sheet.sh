#!/bin/zsh
# sheet.sh <tool> <out.png> <name>...: puts photos side by side (light 1440, dark 1000) to look at them in one go.
# Needs ImageMagick. Write <out.png> under target/, not under docs/.
cd "${0:A:h}/.." || exit 2
[ $# -ge 3 ] || { echo "usage: sheet.sh <tool> <out.png> <name>..."; exit 1; }
dir=docs/screens/$1 out=$2
shift 2
args=()
for n in "$@"; do args+=("$dir/$n-light-1440.png" "$dir/$n-dark-1000.png"); done
magick montage "${args[@]}" -tile 2x -geometry 1000x+6+6 -background '#888' "$out"
