#!/bin/sh
# Renders the M-Assist icon (same shapes as icon.svg) with ImageMagick.
#   render.sh OUT.png          -> app icon with tile, 1024x1024
#   render.sh OUT.png tray     -> black symbol on transparent (macOS tray template)
set -e
out=${1:-icon-1024.png}
if [ "$2" = tray ]; then
  tile=""; red='#000000'; grey='#000000'; wr=70; wg=62
else
  tile="roundrectangle 32,32 992,992 216,216"; red='#a3121b'; grey='#6f6f6f'; wr=54; wg=44
fi
P="stroke-linecap round stroke-linejoin round path"
magick -size 1024x1024 xc:none \
  ${tile:+-fill '#f7f7f7' -stroke '#d6d6d6' -strokewidth 8 -draw "$tile"} \
  -fill none -stroke "$red" -strokewidth $wr \
  -draw "$P 'M 250 262 C 205 262 195 285 195 330 L 195 455 C 195 490 180 507 150 512 C 180 517 195 534 195 569 L 195 694 C 195 739 205 762 250 762'" \
  -draw "$P 'M 774 262 C 819 262 829 285 829 330 L 829 455 C 829 490 844 507 874 512 C 844 517 829 534 829 569 L 829 694 C 829 739 819 762 774 762'" \
  -stroke "$grey" -strokewidth $wg \
  -draw "$P 'M 307 700 L 307 420'" \
  -draw "$P 'M 307 500 C 307 450 327 420 357 420 C 387 420 407 450 407 500 L 407 700'" \
  -draw "$P 'M 407 500 C 407 450 427 420 457 420 C 487 420 507 450 507 500 L 507 700'" \
  -draw "$P 'M 617 700 L 617 300'" \
  -draw "$P 'M 617 500 C 617 450 637 420 667 420 C 697 420 717 450 717 500 L 717 700'" \
  "$out"
