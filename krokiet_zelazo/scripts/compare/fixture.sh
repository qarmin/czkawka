#!/usr/bin/env bash
# Makes the fixture directory both Krokiets scan for the comparison screens: bash fixture.sh <directory>
set -euo pipefail
FIXTURE=$1
[ -d "$FIXTURE" ] && exit 0
mkdir -p "$FIXTURE"/{music,video,photos,docs,src,downloads,archives,empty_folder/inner}
for i in $(seq 1 25); do truncate -s $((i * 37000 + 5000)) "$FIXTURE/music/track_$i.mp3"; done
for i in $(seq 1 6); do truncate -s $((i * 3000000)) "$FIXTURE/video/clip_$i.mkv"; done
for i in $(seq 1 40); do truncate -s $((i * 21000 + 1000)) "$FIXTURE/photos/photo_$i.jpg"; done
for i in $(seq 1 30); do truncate -s $((i * 4000 + 100)) "$FIXTURE/docs/document_$i.pdf"; done
for i in $(seq 1 60); do printf 'fn main() {}\n// %s\n' "$i" > "$FIXTURE/src/file_$i.rs"; done
for i in $(seq 1 4); do truncate -s $((i * 9000000)) "$FIXTURE/archives/backup_$i.zip"; done
cp "$FIXTURE/docs/document_1.pdf" "$FIXTURE/docs/copy_of_document_1.pdf"
: > "$FIXTURE/docs/empty.txt"
: > "$FIXTURE/downloads/video.mp4.part"
printf 'cache' > "$FIXTURE/downloads/data.tmp"
printf '\x89PNG\r\n\x1a\nnot really' > "$FIXTURE/downloads/picture.txt"
printf 'x' > "$FIXTURE/docs/Report .PDF"
head -c 3000 /dev/urandom > "$FIXTURE/archives/broken.zip"
ln -sf /nonexistent/target "$FIXTURE/downloads/broken_link"
# Groups of similar pictures for the compare view: the same picture at other resolutions, blurred, brighter, rotated
SIMILAR="$FIXTURE/photos/similar"
mkdir -p "$SIMILAR"
convert -seed 11 -size 1200x800 plasma:fractal -quality 92 "$SIMILAR/sunset.jpg"
convert "$SIMILAR/sunset.jpg" -resize 50% -quality 90 "$SIMILAR/sunset_small.jpg"
convert "$SIMILAR/sunset.jpg" -modulate 112,100,100 -quality 92 "$SIMILAR/sunset_bright.jpg"
convert -seed 23 -size 1024x768 plasma:fractal -quality 92 "$SIMILAR/forest.jpg"
convert "$SIMILAR/forest.jpg" -blur 0x2 -quality 92 "$SIMILAR/forest_blur.jpg"
convert "$SIMILAR/forest.jpg" -gravity center -crop 94%x94%+0+0 +repage -quality 92 "$SIMILAR/forest_cropped.jpg"
convert -seed 5 -size 900x900 plasma:fractal -quality 92 "$SIMILAR/lake.png"
convert "$SIMILAR/lake.png" -brightness-contrast -18x12 -blur 0x1 "$SIMILAR/lake_dim.png"
