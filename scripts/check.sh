#!/bin/sh
set -e
cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

for target in aarch64-apple-visionos aarch64-apple-visionos-sim; do
    if rustup target list --installed | grep -qx "$target"; then
        cargo check --target "$target" -p diorama-model -p diorama-layout -p diorama-render -p diorama-feed -p diorama-catalog
        cargo check --target "$target" -p diorama-kube --no-default-features
    else
        echo "skipped $target: rustup target add $target"
    fi
done
echo "all checks passed"
