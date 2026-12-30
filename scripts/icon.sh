#!/bin/zsh
# Makes the icon of the app from a drawing of docs/icon/index.html, or from its first choices.
#   scripts/icon.sh [drawing.svg]
# Needs rsvg-convert and magick (brew install librsvg imagemagick). Build the app again afterwards.
setopt err_exit pipe_fail
from=${1:+${1:A}}
cd "${0:A:h}/.."
to=crates/app/assets/icon
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [[ -n $from ]]; then
  cp "$from" $work/icon.svg
else
  node -e 'const i = require("./docs/icon/icon.js"); process.stdout.write(i.icon({}))' > $work/icon.svg
fi
mkdir -p $to $work/icon.iconset
for size in 16 32 128 256 512; do
  rsvg-convert -w $size -h $size $work/icon.svg -o $work/icon.iconset/icon_${size}x$size.png
  rsvg-convert -w $((size * 2)) -h $((size * 2)) $work/icon.svg -o $work/icon.iconset/icon_${size}x$size@2x.png
done
iconutil -c icns $work/icon.iconset -o $work/icon.icns
# Only now, so that a drawing that can't be read leaves the old icon.
cp $work/icon.svg $work/icon.icns $to/
cp $work/icon.iconset/icon_512x512.png $to/icon.png
# The icon of the program file on Windows.
magick $to/icon.png -define icon:auto-resize=256,128,64,48,32,16 $to/icon.ico
echo "made $to/icon.icns, icon.ico, icon.png and icon.svg"
