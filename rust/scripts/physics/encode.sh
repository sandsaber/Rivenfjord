#!/usr/bin/env bash
# Combine the two fixed-camera sequence directories with the first take's ambience.
set -euo pipefail
dir=${1:?Pass the replay directory}
out=${2:?Pass a new MP4 path}
count=$(sed -n 's/^CAPTURE frames=\([0-9]*\) .*/\1/p' "$dir/jfilm.log")
case "$count" in
    720) duration=12; fade=11.6 ;;
    1080) duration=18; fade=17.6 ;;
    *) exit 1 ;;
esac
for side in jfilm rfilm; do
    grep -q "^CAPTURE frames=$count size=(1920, 1080)" "$dir/$side.log"
    grep -q '^Shutdown requested 0' "$dir/$side.log"
    for ((i=0; i<count; i++)); do
        printf -v path '%s/%s/%04d.jpg' "$dir" "$side" "$i"
        [[ -s "$path" ]] || { echo "Missing $path" >&2; exit 1; }
    done
done
start=$(sed -n 's/^CAPTURE .*first_draw=\([0-9][0-9]*\).*/\1/p' "$dir/jfilm.log")
[[ $start =~ ^[0-9]+$ ]]
offset=$(LC_ALL=C awk -v n="$start" 'BEGIN { printf "%.9f", n / 60 }')
ffmpeg -nostdin -loglevel error -n -framerate 60 -i "$dir/jfilm/%04d.jpg" \
    -framerate 60 -i "$dir/rfilm/%04d.jpg" -ss "$offset" -i "$dir/jfilm.avi" \
    -filter_complex '[0:v]crop=960:1080[l];[1:v]crop=960:1080[r];[l][r]hstack,drawbox=x=958:y=0:w=4:h=ih:c=0x102529:t=fill[v]' \
    -map '[v]' -map 2:a:0 -t "$duration" -c:v libx264 -threads 5 -preset fast -crf 20 -g 60 -pix_fmt yuv420p \
    -c:a aac -b:a 160k -af "volume=9dB,alimiter=limit=0.95:level=0:latency=1,afade=t=in:st=0:d=0.16,afade=t=out:st=${fade}:d=0.4" \
    -movflags +faststart "$out"
