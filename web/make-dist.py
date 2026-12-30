#!/usr/bin/env python3
import hashlib, json, os, pathlib, shutil, sys

web = pathlib.Path(__file__).resolve().parent
if len(sys.argv) != 2:
    sys.exit('usage: make-dist.py <path-to-game-data>')
data = pathlib.Path(sys.argv[1]).resolve()
dist = web / 'dist'
if data == dist or dist in data.parents or data in dist.parents:
    sys.exit('the game data folder cannot contain web/dist or be inside it')
dist.mkdir(exist_ok=True)
assets = dist / 'game-data'
shutil.rmtree(assets, ignore_errors=True)

files, digest = [], hashlib.sha1()
for root, dirs, names in os.walk(data, followlinks=True):
    dirs[:] = sorted(d for d in dirs if not d.startswith('.'))
    for name in sorted(n for n in names if not n.startswith('.')):
        source = pathlib.Path(root) / name
        path = source.relative_to(data).as_posix()
        content = source.read_bytes()
        (assets / path).parent.mkdir(parents=True, exist_ok=True)
        (assets / path).write_bytes(content)
        digest.update(path.encode() + b'\0' + hashlib.sha1(content).digest())
        files.append([path, len(content)])
if not files:
    sys.exit('no files in ' + str(data))
manifest = {'version': digest.hexdigest(), 'files': files}
(dist / 'files.js').write_text('window.MANIFEST=' + json.dumps(manifest, separators=(',', ':')) + ';\n')

out = web.parent / 'target/wasm32-unknown-emscripten/release'
shutil.copy(out / 'doukutsu-rs.js', dist)
shutil.copy(out / 'doukutsu_rs.wasm', dist)
for name in ('index.html', 'loader.js'):
    shutil.copy(web / name, dist)
shutil.copy(web.parent / 'LICENSE', dist / 'LICENSE.txt')
print(len(files), 'files copied into dist/game-data')
