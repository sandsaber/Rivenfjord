#!/usr/bin/env bash
# Package the fixed-step rockfall footage. The WebP blends just the loop boundary.
set -euo pipefail
frames=${1:?Pass the directory containing rock-0000.png through rock-0515.png}
output=${2:?Pass a new output directory}
for ((i = 0; i < 516; i++)); do
    printf -v path '%s/rock-%04d.png' "$frames" "$i"
    [[ -s "$path" ]] || { echo "Missing $path" >&2; exit 1; }
done
mkdir "$output"
input=(-nostdin -loglevel error -n -threads 3 -framerate 60 -start_number 0 -i "$frames/rock-%04d.png")
ffmpeg "${input[@]}" -frames:v 516 -an -c:v libx264 -threads 3 -crf 16 -g 60 -pix_fmt yuv420p \
    -movflags +faststart "$output/Shattered-Coast.mp4"
# Keep the entire impact sequence in order. The first 36 frames are the
# intact fortress. Blend back to them for 0.4 seconds, then retain twelve original frames.
ffmpeg "${input[@]}" -filter_complex_threads 2 -filter_complex \
    '[0:v]scale=864:486:flags=lanczos,format=yuv444p,split[body][intro];[body]trim=start_frame=36:end_frame=516,setpts=PTS-STARTPTS[play];[intro]trim=end_frame=36,setpts=PTS-STARTPTS[head];[play][head]xfade=transition=fade:duration=0.4:offset=7.6,format=yuv420p[loop]' \
    -map '[loop]' -frames:v 492 -an -c:v libwebp -cr_threshold 64 -cr_size 8 -quality 96 -compression_level 5 -loop 0 "$output/collapse.webp"
