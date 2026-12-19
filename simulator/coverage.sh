#!/bin/bash
# Instrument the simulator separately so its integration tests cannot inflate core coverage.
set -euo pipefail
export CARGO_TARGET_DIR=/work/target/coverage
export RUSTFLAGS="-C instrument-coverage"
export LLVM_PROFILE_FILE="/tmp/sim-%p-%m.profraw"
tools=$(rustc --print target-libdir)/../bin
cargo test --locked --offline -p lotsofus-simulator --test cli
"$tools/llvm-profdata" merge -sparse /tmp/sim-*.profraw -o /tmp/sim.profdata
"$tools/llvm-cov" report "$CARGO_TARGET_DIR/debug/lotsofus-simulator" \
    -instr-profile=/tmp/sim.profdata /work/simulator/src/*.rs | tee /tmp/sim-coverage.txt
# Enforce the network adapter line coverage target across all simulator modules.
awk '$1 == "TOTAL" {found=1; if ($10 + 0 < 85) exit 1} END {if (!found) exit 1}' /tmp/sim-coverage.txt
