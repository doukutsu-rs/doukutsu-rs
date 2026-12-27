#!/usr/bin/env python3
# usage: make-dist.py game-data-repo     site fetches the assets from GitHub
#        make-dist.py --local <path>     site serves your own assets
import hashlib, json, os, pathlib, re, shutil, subprocess, sys

args = sys.argv[1:]
local = args[:1] == ['--local']
if local:
    args = args[1:]
if len(args) != 1:
    sys.exit('usage: make-dist.py [--local] FOLDER')

web = pathlib.Path(__file__).resolve().parent
data = pathlib.Path(args[0]).resolve()
dist = web / 'dist'
game = dist / 'game-data'
dist.mkdir(exist_ok=True)

if not data.is_dir():
    sys.exit(f'error: {data} is not a folder')

if local:
    if data != game and (game in data.parents or data in game.parents):
        sys.exit(f'error: your assets folder and {game} cannot be inside one another')
    names = []
    for root, dirs, found in os.walk(data, followlinks=True):
        dirs[:] = [d for d in dirs if not d.startswith('.')]
        for name in found:
            path = pathlib.Path(root, name)
            rel = path.relative_to(data).as_posix()
            if not name.startswith('.') and rel != 'README.md' and path.is_file():
                names.append(rel)
    names.sort()
    if data != game:
        shutil.rmtree(game, ignore_errors=True)
        for rel in names:
            (game / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(data / rel, game / rel)
    files, version = [], hashlib.sha256()
    for rel in names:
        content = (game / rel).read_bytes()
        files.append([rel, len(content)])
        version.update(f'{rel}\0{len(content)}\0'.encode('utf-8', 'surrogateescape'))
        version.update(content)
    assets = {'version': version.hexdigest()[:12], 'files': files}
    manifest = None
    summary = f'{len(files)} of your own files copied to web/dist/game-data'
else:
    git = lambda *a: subprocess.check_output(['git', '-C', str(data), *a], text=True)
    commit = git('rev-parse', 'HEAD').strip()
    files = [[p, (data / p).stat().st_size] for p in git('ls-files', '-z').split('\0') if p and p != 'README.md']
    assets = None
    manifest = {'commit': commit, 'files': files}
    shutil.rmtree(game, ignore_errors=True)  # left over from a --local build
    summary = f'{len(files)} files listed, commit {commit}'

(dist / 'files.js').write_text('window.MANIFEST=' + json.dumps(manifest, separators=(',', ':')) + ';\n')

out = web.parent / 'target/wasm32-unknown-emscripten/release'
shutil.copy(out / 'doukutsu-rs.js', dist)
shutil.copy(out / 'doukutsu_rs.wasm', dist)
wasm = dist / 'doukutsu_rs.wasm'
old = b'https://github.com/clap-rs/clap/issues' # i genuinely forgot why i wanted to replace github.com with 'the clap issue tracker'
wasm.write_bytes(wasm.read_bytes().replace(old, b'the clap issue tracker'.ljust(len(old))))
shutil.copy(web / 'index.html', dist)

# loader.js, handle with care
value = json.dumps(assets, separators=(',', ':'))
loader, count = re.subn(r'^(\s*const LOCAL_ASSETS = ).*;$', lambda m: m[1] + value + ';',
                        (web / 'loader.js').read_text(encoding='utf-8'), flags=re.M)
if count != 1:
    sys.exit('error: could not find the LOCAL_ASSETS line in web/loader.js')
(dist / 'loader.js').write_text(loader, encoding='utf-8')

shutil.copy(web.parent / 'LICENSE', dist / 'LICENSE.txt')
print(summary)
