#!/usr/bin/env bash
# One-command demo: build, test, and print the live testnet circle state.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo test --release
cargo build --release --target wasm32v1-none -p arisanchain
echo "Live contract: CAYRIAZHVFV3YAJCTF3BQ5JLFEAR2J4INTLE3N2PURMRLTEKRAJ6SBLY"
echo "Explorer: https://stellar.expert/explorer/testnet/contract/CAYRIAZHVFV3YAJCTF3BQ5JLFEAR2J4INTLE3N2PURMRLTEKRAJ6SBLY"
python3 -m http.server 8080 --directory app
