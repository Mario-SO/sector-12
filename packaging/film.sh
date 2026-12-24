#!/bin/sh
# Film the clips of the README into a folder. Needs ffmpeg. packaging/film.sh some/folder [clip...]
set -eu
folder=$1
shift
[ $# -gt 0 ] || set -- play mothership blackout president crash cards casings airports start
mkdir -p "$folder"
cargo build --release --features screenshot
game=${CARGO_TARGET_DIR:-target}/release/sector-12
export folder game
printf '%s\n' "$@" | xargs -P 5 -I{} sh -c '"$game" "$folder" {}'
