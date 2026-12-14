#!/usr/bin/env sh
set -eu

# Keep CI and local release verification on the same commands. Do not point
# CARGO_TARGET_DIR at /tmp: embedded matrix builds are large and the host may
# use tmpfs there.
JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_BUILD_JOBS="$JOBS"
TARGET="thumbv7em-none-eabihf"

cargo fmt --all --check
cargo hack check --workspace --each-feature --locked
cargo check --workspace --all-targets -j "$JOBS"
cargo test --workspace --no-fail-fast -j "$JOBS"

# Explicit feature configurations that workspace feature unification can hide.
cargo test -p ace-core --no-default-features -j "$JOBS"
cargo test -p ace-core --features alloc -j "$JOBS"
cargo test -p ace-tests --no-default-features -j "$JOBS"

# Every production protocol/simulation crate must build for a real embedded target
# without default features. ace-tests, ace-api, and ace-transport are host-side
# integration/facade crates and are intentionally outside this target matrix.
# The same crates also build for a Cortex-M0 (thumbv6m, no native atomics) and a RISC-V
# (riscv32imc, no atomics extension) target. Every crate builds on both today, so none is skipped.
for target in "$TARGET" thumbv6m-none-eabi riscv32imc-unknown-none-elf; do
    for crate in \
        ace-core ace-proto ace-uds ace-can ace-doip ace-server ace-client ace-gateway ace-sim
    do
        cargo build -p "$crate" --no-default-features --target "$target" -j "$JOBS"
    done
done

# Each crate on its own, on the embedded target, with the optional features that
# must stay no_std-clean: `alloc` (heap-backed storage, no `std`), `defmt`
# (logging derives) and both together. Building one package at a time stops
# feature unification across the workspace from hiding a defect in a single crate.
# ace-sim has no `defmt` feature, and ace-gateway has no `std` feature.
for crate in \
    ace-core ace-proto ace-uds ace-can ace-doip ace-server ace-client ace-gateway ace-sim
 do
    cargo build -p "$crate" --no-default-features --features alloc --target "$TARGET" -j "$JOBS"
done

for crate in \
    ace-core ace-proto ace-uds ace-can ace-doip ace-server ace-client ace-gateway
 do
    cargo build -p "$crate" --no-default-features --features defmt --target "$TARGET" -j "$JOBS"
    cargo build -p "$crate" --no-default-features --features alloc,defmt --target "$TARGET" -j "$JOBS"
done

# The reference firmware must link no panic path (see ci/panic-check.sh).
sh "$(dirname "$0")/panic-check.sh"
