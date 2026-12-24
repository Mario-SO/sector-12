#!/bin/sh
# Cut the clips of film.sh into docs/media: GIFs, and a trailer with sound. packaging/cut.sh some/folder
set -eu
cd "$(dirname "$0")/.."
in=$1
out=docs/media
mkdir -p "$out"
# The window has round corners, about 16 of its 1160 points.
corners() {
    ffmpeg -y -loglevel error -f lavfi -i "color=black:s=$1x$2,format=gray" -frames:v 1 -vf \
        "geq=lum='255*clip($3+0.5-hypot(max(abs(X+0.5-W/2)-W/2+$3,0),max(abs(Y+0.5-H/2)-H/2+$3,0)),0,1)'" "$in/mask-$1.png"
}
corners 800 604 11
corners 560 422 8
corners 1740 1314 24

# clip, start, length, frames a second, width, height
gif() {
    ffmpeg -y -loglevel error -ss "$2" -t "$3" -i "$in/$1.mkv" -i "$in/mask-$5.png" -filter_complex \
        "[0]scale=$5:$6:flags=area,tmix=frames=3,fps=$4,hqdn3d=4:3:20:20[p];[1]format=gray[m];[p][m]alphamerge,split[a][b];[a]palettegen=max_colors=64:stats_mode=diff:reserve_transparent=1[c];[b][c]paletteuse=dither=none:diff_mode=rectangle:alpha_threshold=128" \
        "$out/$1.gif"
}
gif play 0 8 12 800 604 &
gif mothership 0 7.5 10 560 422 &
gif crash 1.6 6.2 10 560 422 &
gif cards 0.4 6.4 10 560 422 &
gif casings 0 6.1 10 560 422 &
gif airports 0 6 10 560 422 &
wait

# The trailer: clip, start, length.
cuts="start 0 3.2
play 0 9
cards 0.4 6.3
mothership 0 8
blackout 0 7
crash 1 8.6
casings 0.6 5.4"
echo "$cuts" | while read -r clip start length; do
    ffmpeg -y -nostdin -loglevel error -ss "$start" -t "$length" -i "$in/$clip.mkv" -i "$in/mask-1740.png" \
        -ss "$start" -t "$length" -f f32le -ar 48000 -ac 1 -i "$in/$clip.f32" -filter_complex \
        "[1]format=gray[m];[0]setpts=PTS-STARTPTS[p];[p][m]alphamerge[w];color=0x08080b:s=1920x1440:r=1000/17[b];[b][w]overlay=90:63:shortest=1,scale=1440:1080,format=yuv420p[v];[2]volume=6dB,afade=in:d=0.04,afade=out:st=$(echo "$length - 0.12" | bc):d=0.12,apad[a]" \
        -map "[v]" -map "[a]" -t "$length" -c:v libx264 -preset slow -crf 26 -c:a aac -b:a 160k "$in/cut-$clip.mp4" &
    wait
done
echo "$cuts" | awk '{print "file cut-" $1 ".mp4"}' >"$in/cuts.txt"
ffmpeg -y -loglevel error -f concat -i "$in/cuts.txt" -c copy -movflags +faststart "$out/trailer.mp4"
