#!/usr/bin/env bash
# Combine the saved JPEG frames with the audio from the same
# Godot --write-movie run. Keep engine time at 60 ticks per second.
set -euo pipefail
frames=${1:?Pass the frame directory}
movie=${2:?Pass the corresponding Godot AVI}
log=${3:?Pass the capture log}
out=${4:?Pass a new MP4 path}
count=$(sed -n 's/^CAPTURE frames=\([0-9][0-9]*\) .*/\1/p' "$log")
start=$(sed -n 's/^CAPTURE .*first_draw=\([0-9][0-9]*\).*/\1/p' "$log")
crf=16
case "$count" in
    720) duration=12; fade=11.6 ;;
    900) duration=15; fade=14.6; crf=20 ;;
    1080) duration=18; fade=17.6 ;;
    2520) duration=42; fade=41.6; crf=23 ;;
    *) echo "Unsupported recording length" >&2; exit 1 ;;
esac
[[ $start =~ ^[0-9]+$ ]] && grep -q '^Shutdown requested 0' "$log" || {
    echo 'Expected a successful capture' >&2
    exit 1
}
for ((i = 0; i < count; i++)); do
    printf -v path '%s/%04d.jpg' "$frames" "$i"
    [[ -s "$path" ]] || { echo "Missing $path" >&2; exit 1; }
done
offset=$(LC_ALL=C awk -v n="$start" 'BEGIN { printf "%.9f", n / 60 }')
ffmpeg -nostdin -loglevel error -n -framerate 60 -i "$frames/%04d.jpg" \
    -ss "$offset" -i "$movie" -map 0:v:0 -map 1:a:0 -t "$duration" \
    -c:v libx264 -threads 5 -preset fast -crf "$crf" -g 60 -pix_fmt yuv420p \
    -c:a aac -b:a 192k -af "volume=9dB,alimiter=limit=0.95:level=0:latency=1,afade=t=in:st=0:d=0.16,afade=t=out:st=${fade}:d=0.4" \
    -movflags +faststart "$out"
