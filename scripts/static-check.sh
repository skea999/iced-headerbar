#!/bin/sh
# Canonical static analysis for iced-headerbar.
# Run inside the Alpine CI image.
#
#   sh scripts/static-check.sh [rust|repo|sast|deps|duplicates|sbom|all]
set -u

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

GROUP=${1:-all}
STATUS=0
mkdir -p "$RUN_DIR/static" "$RUN_DIR/duplicates" "$RUN_DIR/sbom"

step() { printf '\n==> %s\n' "$*"; }
run() {
  step "$*"
  if ! "$@"; then STATUS=1; fi
}
report() {
  step "$* (report only)"
  if ! "$@"; then
    echo "static-check: report-only check failed: $*" >&2
  fi
}
have() { command -v "$1" >/dev/null 2>&1; }
need() {
  if ! have "$1"; then
    step "$1: MISSING - the gate cannot run; use the CI image"
    STATUS=1
    return 1
  fi
}

rust_group() {
  if ! cargo clippy --version >/dev/null 2>&1 || ! cargo fmt --version >/dev/null 2>&1; then
    step "rust lints: clippy/rustfmt missing - run in the CI image"
    STATUS=1
    return
  fi
  run cargo fmt --all -- --check
  run sh scripts/test-gate.sh
  step "cargo doc"
  if ! RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps --all-features; then STATUS=1; fi
}

repo_group() {
  need typos && run typos
  run bash scripts/pii-scan.sh --self-test
  run bash scripts/pii-scan.sh
  step "pre-commit self-test"
  if ! bash .githooks/pre-commit --self-test; then STATUS=1; fi
  run sh scripts/advisory-review-check.sh --self-test
  if have editorconfig-checker; then
    run editorconfig-checker -exclude '(^|/)(artifacts|target|vendor)/|^Cargo\.lock$'
  elif have ec; then
    run ec -exclude '(^|/)(artifacts|target|vendor)/|^Cargo\.lock$'
  else
    step "editorconfig-checker: MISSING - the gate cannot run"
    STATUS=1
  fi

  SHELL_FILES=$(find scripts .githooks -type f \( -name '*.sh' -o -name 'pre-commit' \) | sort)
  if [ -n "$SHELL_FILES" ]; then
    # shellcheck disable=SC2086 # intentional split of newline-separated paths
    set -- $SHELL_FILES
    need shellcheck && run shellcheck -x "$@"
    need shfmt && run shfmt -d "$@"
  fi

  need taplo && run taplo fmt --check
  need actionlint && run actionlint
  need zizmor && run zizmor .github/workflows
}

sast_group() {
  need gitleaks && run gitleaks detect --source "$ROOT" --log-opts=--all --redact --no-banner
  if need cargo-geiger; then
    # The crate-level forbid(unsafe_code) is the gate.
    step "cargo geiger --forbid-only"
    if ! cargo geiger --forbid-only --output-format Json \
      --manifest-path "$ROOT/Cargo.toml" \
      >"$RUN_DIR/static/geiger-iced-headerbar.json" 2>"$RUN_DIR/static/geiger-iced-headerbar.err"; then
      STATUS=1
      cat "$RUN_DIR/static/geiger-iced-headerbar.err" >&2
    fi
  fi
}

deps_group() {
  # Advisory scans stay report-only; this lightweight date gate is blocking so
  # expired reviews cannot pass silently.
  run sh scripts/advisory-review-check.sh

  need cargo-deny && report cargo deny check advisories

  ignores=$(sed -n '/^ignore = \[/,/^\]/p' deny.toml | grep -oE 'RUSTSEC-[0-9]{4}-[0-9]{4}' || true)
  set -- --deny warnings
  for id in $ignores; do
    set -- "$@" --ignore "$id"
  done
  need cargo-audit && report cargo audit "$@"

  # License, source, wildcard, and unused-dependency findings are blocking.
  run cargo deny check licenses bans sources
  run cargo machete
}

duplicates_group() {
  run sh scripts/duplicates-gate.sh --self-test
  run sh scripts/duplicates-gate.sh
}

sbom_group() {
  if need cargo-cyclonedx && need node; then
    step "cargo cyclonedx"
    SBOM_WORK="$ROOT/artifacts/sbom-work"
    rm -rf "$SBOM_WORK"
    mkdir -p "$SBOM_WORK"
    cp Cargo.toml Cargo.lock rust-toolchain.toml "$SBOM_WORK/"
    cp -R src "$SBOM_WORK/src"
    cp -R crates "$SBOM_WORK/crates"
    if cargo cyclonedx --manifest-path "$SBOM_WORK/Cargo.toml" \
      --format json --all --override-filename iced-headerbar --quiet \
      >"$RUN_DIR/sbom/cyclonedx.log" 2>&1; then
      rc=0
    else
      rc=$?
    fi
    printf 'cyclonedx exit: %s\n' "$rc" >>"$RUN_DIR/sbom/cyclonedx.log"
    if [ "$rc" -ne 0 ]; then
      STATUS=1
      cat "$RUN_DIR/sbom/cyclonedx.log" >&2
      rm -rf "$SBOM_WORK"
      return
    fi
    manifest="$SBOM_WORK/iced-headerbar.json"
    if [ ! -f "$manifest" ]; then
      echo "static-check: SBOM manifest missing: $manifest" >&2
      STATUS=1
      rm -rf "$SBOM_WORK"
      return
    fi
    sbom_timestamp=$(git show -s --format=%cI HEAD 2>/dev/null || true)
    [ -n "$sbom_timestamp" ] || sbom_timestamp="1970-01-01T00:00:00Z"
    sbom_seed=$(git rev-parse HEAD 2>/dev/null || true)
    [ -n "$sbom_seed" ] || sbom_seed="unknown"
    if ! node "$ROOT/scripts/normalize-sbom.js" "$manifest" \
      "$RUN_DIR/sbom/iced-headerbar.cdx.json" "$SBOM_WORK" \
      "$sbom_timestamp" "$sbom_seed"; then
      STATUS=1
    fi
    rm -rf "$SBOM_WORK"
  else
    step "cargo-cyclonedx or node missing - the gate cannot run"
    STATUS=1
  fi
}

case "$GROUP" in
rust) rust_group ;;
repo) repo_group ;;
sast) sast_group ;;
deps) deps_group ;;
duplicates) duplicates_group ;;
sbom) sbom_group ;;
all)
  rust_group
  repo_group
  sast_group
  deps_group
  duplicates_group
  sbom_group
  ;;
*)
  echo "unknown group: $GROUP" >&2
  exit 2
  ;;
esac

printf '\n==> static-check %s: %s\n' "$GROUP" "$([ "$STATUS" -eq 0 ] && echo PASS || echo FAIL)"
exit "$STATUS"
