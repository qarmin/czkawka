#!/usr/bin/env bash
# usage: scripts/compare_repair.sh <damaged corpus dir>; run from the file_fixer root. Prints frames and decoder errors per tool, judged by ffmpeg (dev-only oracle). VIDIA_BIN points at a built `vidia` CLI.
FF=target/release/file_fixer
V=${VIDIA_BIN:-tmp/vidia_target/release/vidia}
C=$1
rm -rf tmp/compare; mkdir -p tmp/compare/ff tmp/compare/vi
frames() { ffprobe -v error -count_frames -select_streams v:0 -show_entries stream=nb_read_frames -of csv=p=0 "$1" 2>/dev/null | head -1; }
errs() { ffmpeg -v error -i "$1" -f null - 2>&1 | wc -l; }
printf "%-52s %8s %8s | %8s %6s\n" file ff_frames ff_err vi_frames vi_err
for f in "$C"/*; do
  b=$(basename "$f"); ext="${b##*.}"
  $FF "$f" -o tmp/compare/ff --force --mode aggressive >/dev/null 2>&1
  ffout=$(ls tmp/compare/ff/"${b%.*}".fixedffile.$ext 2>/dev/null | head -1)
  mkdir -p tmp/compare/vi/$b.d; cp "$f" tmp/compare/vi/$b.d/in.$ext
  timeout 120 $V repair tmp/compare/vi/$b.d/in.$ext >/dev/null 2>&1
  viout=$(ls tmp/compare/vi/$b.d/ | grep repaired | head -1)
  [ -n "$viout" ] && viout=tmp/compare/vi/$b.d/$viout
  ffn=-; ffe=-; vin=-; vie=-
  [ -n "$ffout" ] && ffn=$(frames "$ffout") && ffe=$(errs "$ffout")
  [ -n "$viout" ] && vin=$(frames "$viout") && vie=$(errs "$viout")
  printf "%-52s %8s %8s | %8s %6s\n" "$b" "$ffn" "$ffe" "$vin" "$vie"
done
