#!/bin/sh
# build script for the web port
# usage: sh build-web.sh <path-to-game-data>
set -e
START_DIR="$PWD"
cd "$(dirname "$0")"

die() { printf 'error: %s\n' "$1" >&2; exit 1; }
command -v python3 >/dev/null 2>&1 || die "python3 is required"

[ -f web/loader.js ] || die "web/loader.js not found"

[ "$#" -eq 1 ] && [ -n "$1" ] || die "usage: sh build-web.sh <path-to-game-data>"
ASSET_DIR="$1"
case "$ASSET_DIR" in
  /*) ;;
  *) ASSET_DIR="$START_DIR/$ASSET_DIR" ;;
esac
[ -d "$ASSET_DIR" ] || die "not a folder: $ASSET_DIR"

# check the folder before the long compile
[ -n "$(find -L "$ASSET_DIR" -type f ! -path '*/.*' | head -n 1)" ] || die "no files in: $ASSET_DIR"
if [ -z "$(find -L "$ASSET_DIR" -maxdepth 1 -iname npc.tbl)" ]; then
  if [ -d "$ASSET_DIR/data" ]; then
    ASSET_DIR="$ASSET_DIR/data"
    echo "Using $ASSET_DIR"
  else
    echo "Warning: no npc.tbl in that folder, the game may not start with these files"
  fi
fi

# compile
# moved flags to build.rs
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~"
cargo build --release --target wasm32-unknown-emscripten \
  --no-default-features --features default-base,backend-sdl,render-opengl,exe --bin doukutsu-rs

# assemble web/dist, with the assets copied to web/dist/game-data
python3 web/make-dist.py "$ASSET_DIR"
