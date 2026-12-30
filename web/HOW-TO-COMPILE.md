# Compiling the web port

tested on Linux x86_64, Fedora 45, with Firefox browser, npm ver 11.19.1, mamba ver 2.9.0

## you need
- git, python3, npm
- C/C++ compiler (`sudo dnf install @c-development @development-tools`)
- mamba

## 1. get the files
    git clone https://github.com/Maneesh593/doukutsu-rs-wasm/tree/wasm-support
    git -C doukutsu-rs checkout 3a0f571449af1861bebfafabf01fe53c327aa98a
    cd doukutsu-rs
    

## 2. setup toolchain
setup mamba
    export MAMBA_ROOT_PREFIX="$HOME/.local/share/mamba"
    eval "$(mamba shell hook --shell bash)"

create the env
    mamba create -n web -c conda-forge emscripten=4.0.9 rust=1.100.1 rust-std-wasm32-unknown-emscripten=1.100.1 cmake

start the env
    mamba activate web

install Binaryen 123 with npm and use conda for the missing webassembly tools
    npm install --prefix binaryen-npm binaryen@123.0.0
    mkdir -p binaryen/bin
    ln -sf "$CONDA_PREFIX"/bin/wasm* binaryen/bin/
    chmod +x binaryen-npm/node_modules/binaryen/bin/*
    ln -sf "$PWD"/binaryen-npm/node_modules/binaryen/bin/wasm* binaryen/bin/
    export EM_BINARYEN_ROOT="$PWD/binaryen"

## 3. build and package
    sh build-web.sh path/to/game-data

the finished site is in `web/dist/` (i also put that folder into gitignore so git ignores it)

## 4. test it
    python3 -m http.server 8000 -d web/dist

then open localhost:8000 in browser

Make sure to deactivate the web env or it may interfere with native compiling
