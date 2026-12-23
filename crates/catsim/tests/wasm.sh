#!/bin/sh
# Plays the same scripted game natively and as WebAssembly, and compares the final states.
# Needs the wasm32-unknown-unknown target and Node. Usage: tests/wasm.sh [seed] [ticks]
set -e
seed=${1:-9} ticks=${2:-36000}
cd "$(dirname "$0")/.."
native=$(SEED=$seed TICKS=$ticks cargo test -q --release --test fingerprint -- --ignored --nocapture | sed -n 's/^fingerprint //p')
cargo build -q --release --target wasm32-unknown-unknown --example wasm_hash
target=$(cargo metadata --no-deps --format-version 1 | node -p 'JSON.parse(require("fs").readFileSync(0)).target_directory')
wasm=$(node -e '
  const [file, seed, ticks] = process.argv.slice(1);
  WebAssembly.instantiate(require("fs").readFileSync(file)).then(({ instance }) => {
    const start = performance.now(), hash = BigInt.asUintN(64, instance.exports.state_hash(+seed, +ticks));
    console.error(`WebAssembly: ${((performance.now() - start) / ticks).toFixed(4)} ms per tick`);
    console.log(hash.toString(16));
  });' "$target/wasm32-unknown-unknown/release/examples/wasm_hash.wasm" "$seed" "$ticks")
echo "native $native"
echo "wasm   $wasm"
[ -n "$native" ] && [ "$native" = "$wasm" ]
