#!/bin/sh
# Full verification: static analysis, docs, release build, and package smoke.
# This is the exact sequence CI runs on push/PR.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

printf '\n==> verify: results in %s\n' "$RUN_DIR"

sh scripts/static-check.sh all
sh scripts/docs-check.sh

printf '\n==> release build\n'
cargo clean --release
cargo build --release --workspace --locked

printf '\n==> package smoke\n'
# The theme crate is standalone-packageable; iced-headerbar references it by
# path inside this workspace, so its package smoke is the workspace release
# build above instead of crates.io dependency resolution.
cargo package --locked --allow-dirty --no-verify --target-dir "$ROOT/artifacts/target" -p iced-gtk-theme

printf '\n==> verify: PASS\n'
