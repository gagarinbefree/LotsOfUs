#!/usr/bin/env bash
# Build the Flutter entry point and the public WebAssembly module from the repository root.
# Supply application version $1 and API version $2. Fail on any unverified web asset.
set -euo pipefail
version=${1:?application version required}
api=${2:?API version required}
(
  cd client
  flutter build web --release --no-pub --no-web-resources-cdn --base-href=/LotsOfUs/
)
cargo rustc --release --locked -p lotsofus-api --lib --features browser \
  --target wasm32-unknown-unknown --crate-type cdylib
wasm-bindgen --target web --out-dir client/build/web/engine --out-name lots --no-typescript \
  target/wasm32-unknown-unknown/release/lotsofus_api.wasm
node interop/package-web.mjs "$version" "$api"
node interop/browser.mjs "$api"
