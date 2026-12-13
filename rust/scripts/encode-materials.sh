#!/usr/bin/env bash
# Encode the equal-energy contact comparison at one frame per physics tick.
set -euo pipefail
frames=${1:?Pass the user://materials capture directory}
out=${2:?Pass a new output directory}
for ((i = 0; i < 240; i++)); do
    printf -v path '%s/frame-%04d.png' "$frames" "$i"
    [[ -s "$path" ]] || { echo "Missing $path" >&2; exit 1; }
done
mkdir "$out"
input=(-nostdin -loglevel error -n -threads 3 -framerate 60 -start_number 0 -i "$frames/frame-%04d.png")
ffmpeg "${input[@]}" -frames:v 240 -an -c:v libx264 -threads 3 -crf 16 -g 60 -pix_fmt yuv420p \
    -movflags +faststart "$out/materials.mp4"
# Only the end of the preview dissolves back to the untouched samples.
ffmpeg "${input[@]}" -filter_complex_threads 2 -filter_complex \
    '[0:v]scale=960:540:flags=lanczos,format=yuv444p,split[body][intro];[body]trim=start_frame=24:end_frame=240,setpts=PTS-STARTPTS[play];[intro]trim=end_frame=24,setpts=PTS-STARTPTS[head];[play][head]xfade=transition=fade:duration=0.3:offset=3.3,format=yuv420p[loop]' \
    -map '[loop]' -frames:v 222 -an -c:v libwebp -cr_threshold 64 -cr_size 8 -quality 91 -compression_level 5 -loop 0 "$out/materials.webp"
