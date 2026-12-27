#!/bin/sh
# build script for the web port
set -e
START_DIR="$PWD"
cd "$(dirname "$0")"

die() { printf 'error: %s\n' "$1" >&2; exit 1; }
command -v python3 >/dev/null 2>&1 || die "python3 is required"

[ -f web/loader.js ] || die "web/loader.js not found"

# game assets for if you want to use non freeware assets
echo "What do you want to do?"
echo "  1) fetch freeware assets from the doukutsu-rs/game-data GitHub repo (use if you want to save bandwidth on your site)"
echo "  2) use your own assets"
while :; do
  printf 'Choice [1/2]: '
  read -r CHOICE || die "no answer given"
  case "$CHOICE" in
    1|2) break ;;
    *) echo "Please type 1 or 2." ;;
  esac
done

ASSET_DIR=""
if [ "$CHOICE" = 2 ]; then
  while :; do
    printf 'Path to your game assets: '
    read -r INPUT || die "no path given"
    case "$INPUT" in
      \'*\') INPUT="${INPUT#\'}"; INPUT="${INPUT%\'}" ;;
      \"*\") INPUT="${INPUT#\"}"; INPUT="${INPUT%\"}" ;;
    esac
    case "$INPUT" in
      "~") INPUT="$HOME" ;;
      "~/"*) INPUT="$HOME/${INPUT#??}" ;;
    esac
    [ -n "$INPUT" ] || continue
    case "$INPUT" in
      /*) ;;
      *) INPUT="$START_DIR/$INPUT" ;;
    esac
    if [ ! -d "$INPUT" ]; then echo "Not a folder: $INPUT"; continue; fi
    if [ -z "$(find -L "$INPUT" -type f ! -path '*/.*' | head -n 1)" ]; then echo "No files in: $INPUT"; continue; fi
    if [ -z "$(find -L "$INPUT" -maxdepth 1 -iname npc.tbl)" ]; then
      if [ -d "$INPUT/data" ]; then
        INPUT="$INPUT/data"
        echo "Using $INPUT"
      else
        echo "Warning: no npc.tbl in that folder, the game may not start with these files"
      fi
    fi
    ASSET_DIR="$INPUT"
    break
  done
fi

# compile
FLAGS="-sUSE_SDL=2 -sMIN_WEBGL_VERSION=2 -sMAX_WEBGL_VERSION=2 -sFULL_ES3=1 -sGL_ENABLE_GET_PROC_ADDRESS=1 \
-sALLOW_MEMORY_GROWTH=1 -sINITIAL_MEMORY=134217728 -sSTACK_SIZE=4194304 -sFORCE_FILESYSTEM=1 -sINVOKE_RUN=0 -sEXIT_RUNTIME=0 \
-sEXPORTED_RUNTIME_METHODS=FS,callMain -sEXPORTED_FUNCTIONS=_main,_host_reset -sENVIRONMENT=web -O3"
RUSTFLAGS="$(for f in $FLAGS; do printf ' -C link-arg=%s' "$f"; done)"
export RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$HOME=~"
export EMCC_CFLAGS="-sUSE_SDL=2"
cargo build --release --target wasm32-unknown-emscripten \
  --no-default-features --features default-base,backend-sdl,render-opengl,exe --bin doukutsu-rs

# assemble web/dist
if [ -n "$ASSET_DIR" ]; then
  python3 web/make-dist.py --local "$ASSET_DIR"
else
  python3 web/make-dist.py ../game-data
fi
