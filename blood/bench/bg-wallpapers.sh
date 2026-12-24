#!/usr/bin/env bash
# bg-wallpapers.sh DIR: makes the pictures the .steps files, bg-any.pl,
# bg-cost.sh and bg-pace.sh show. It needs ImageMagick and no network.
set -eu
mkdir -p "$1"; cd "$1"
m() { magick -seed "$@"; }
m 1 -size 1000x700 plasma:tomato-steelblue -strip -depth 16 a.png
magick a.png -depth 8 PNG24:a8.png
m 2 -size 900x1200 plasma:gold-navy -strip -quality 90 a.jpg
m 3 -size 200x150 plasma:green-white -strip -quality 100 b.webp
m 4 -size 320x100 plasma:red-blue -strip c.gif
m 5 -size 317x211 plasma:orange-purple -strip -depth 8 PNG24:d.png
m 6 -size 2600x1500 plasma:teal-pink -strip -depth 8 PNG24:e.png
magick -size 500x500 radial-gradient:white-none -strip -depth 8 alpha.png
m 7 -size 300x200 plasma:brown-cyan -strip turned.jpg
# EXIF that says the picture is on its side (orientation 6).
printf '\xff\xd8\xff\xe1\x00\x22Exif\x00\x00II*\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00' > turned.tmp
tail -c +3 turned.jpg >> turned.tmp; mv turned.tmp turned.jpg
