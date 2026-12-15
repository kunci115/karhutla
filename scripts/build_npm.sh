#!/bin/sh
# Builds the npm package `karhutla-wasm` in OUTDIR (default npm-dist): one
# WebAssembly build for browsers and bundlers (ES module) and one for Node.
# Needs wasm-pack and node. Publishing is a separate step: cd OUTDIR && npm publish.
set -eu
cd "$(dirname "$0")/.."
out="${1:-npm-dist}"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf "$out"
mkdir -p "$out"
# wasm-pack reads --out-dir relative to the crate folder.
rel=$(node -p "require('path').relative('crates/karhutla-wasm', require('path').resolve(process.argv[1]))" "$out")
wasm-pack build crates/karhutla-wasm --target web --release --out-dir "$rel/web" --out-name karhutla_wasm
wasm-pack build crates/karhutla-wasm --target nodejs --release --out-dir "$rel/node" --out-name karhutla_wasm
# wasm-pack writes a package.json and an ignore-everything file in each folder.
rm -f "$out"/web/package.json "$out"/node/package.json "$out"/web/.gitignore "$out"/node/.gitignore "$out"/web/README.md "$out"/node/README.md
cp LICENSE "$out/"
cat > "$out/README.md" <<'MD'
# karhutla-wasm

The karhutla area report as WebAssembly: the fire-hotspot history of a polygon
from NASA FIRMS VIIRS CSV text, computed in the browser or in Node. Nothing is
uploaded anywhere.

```js
// Node
const { AreaReportBuilder } = require("karhutla-wasm");
const b = new AreaReportBuilder(JSON.stringify(polygon), JSON.stringify({ record: [2012, 2025] }));
b.addCsv("viirs-snpp_2019.csv", csvText);
const report = JSON.parse(b.finish());
```

```js
// Browser or bundler
import init, { AreaReportBuilder } from "karhutla-wasm";
await init();
```

Hectares under hotspots are not burned area (2 to 3 times larger in validation),
and a hotspot group is not a count of fires. See
https://github.com/kunci115/karhutla for the options, the report fields and the
caveats.
MD
cat > "$out/package.json" <<JSON
{
  "name": "karhutla-wasm",
  "version": "$version",
  "description": "The karhutla area report for the browser and Node, as WebAssembly",
  "license": "MIT",
  "repository": { "type": "git", "url": "git+https://github.com/kunci115/karhutla.git" },
  "keywords": ["wildfire", "hotspot", "FIRMS", "VIIRS", "risk", "geospatial", "wasm"],
  "main": "./node/karhutla_wasm.js",
  "module": "./web/karhutla_wasm.js",
  "types": "./web/karhutla_wasm.d.ts",
  "exports": {
    ".": {
      "types": "./web/karhutla_wasm.d.ts",
      "node": "./node/karhutla_wasm.js",
      "default": "./web/karhutla_wasm.js"
    },
    "./web/*": "./web/*",
    "./node/*": "./node/*"
  },
  "files": ["web", "node", "README.md", "LICENSE"],
  "sideEffects": false
}
JSON
echo "built $out (version $version)"
