# Compiling the web port

tested on Linux x86_64, Fedora 45, with Firefox browser, rustc and cargo ver 1.100.0, npm ver 11.19.1, mamba ver 2.9.0

## you need
- git, python3, npm
- C/C++ compiler (`sudo dnf install @c-development @development-tools`)
- mamba and micromamba

## 1. get the files
    mkdir cavestory && cd cavestory
    git clone https://github.com/doukutsu-rs/doukutsu-rs
    git -C doukutsu-rs checkout 3a0f571449af1861bebfafabf01fe53c327aa98a
    git clone https://github.com/doukutsu-rs/game-data
    git -C game-data checkout f08e35952f2d9358f6591984d5870e7312492999
    

## 2. setup toolchain
setup mamba
    export MAMBA_ROOT_PREFIX="$HOME/.local/share/mamba"
    eval "$(mamba shell hook --shell bash)"

create the env
    mamba create -n web -c conda-forge emscripten=4.0.9 rust=1.100.1 rust-std-wasm32-unknown-emscripten=1.100.1 cmake

start the env
    micromamba activate web

install Binaryen 123 with npm and use conda for the missing webassembly tools
    npm install --prefix binaryen-npm binaryen@123.0.0
    mkdir -p binaryen/bin
    ln -sf "$CONDA_PREFIX"/bin/wasm* binaryen/bin/
    chmod +x binaryen-npm/node_modules/binaryen/bin/*
    ln -sf "$PWD"/binaryen-npm/node_modules/binaryen/bin/wasm* binaryen/bin/
    export EM_BINARYEN_ROOT="$PWD/binaryen"

## 3. build and package
assuming you have the game-data assets folder in the root of cavestory folder, outside doukutsu-rs:
    cd doukutsu-rs
    sh build-web.sh

the finished site is in `web/dist/` (i also put that folder into gitignore so git ignores it)

## 4. test it
    python3 -m http.server 8000 -d web/dist

then open localhost:8000 in browser
