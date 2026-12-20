#!/usr/bin/env bash
# Pair the small repair and wide overload captures from capture-timber.gd.
set -euo pipefail
repair=${1:?Pass the repair frame directory}
failure=${2:?Pass the overload frame directory}
out=${3:?Pass a new output directory}
for source in "$repair" "$failure"; do
    for ((i = 0; i < 450; i++)); do
        printf -v path '%s/%04d.jpg' "$source" "$i"
        [[ -s "$path" ]] || { echo "Missing $path" >&2; exit 1; }
    done
done
mkdir "$out"
tmp=$(mktemp -d)
trap 'rm -f "$tmp"/*.png && rmdir "$tmp"' EXIT
encode() {
    local input=$1 stem=$2
    ffmpeg -nostdin -loglevel error -n -framerate 60 -i "$input/%04d.jpg" \
        -frames:v 450 -an -c:v libx264 -threads 4 -crf 16 -g 60 -pix_fmt yuv420p \
        -movflags +faststart "$out/$stem.mp4" \
        -vf "fps=20,scale=960:540:flags=lanczos" -frames:v 150 \
        -an -c:v png -compression_level 1 "$tmp/$stem-%03d.png"
    img2webp -loop 0 -lossy -q 87 -d 50 "$tmp/$stem-"*.png -o "$out/$stem.webp"
}
encode "$repair" timber-repair
encode "$failure" timber-overload
