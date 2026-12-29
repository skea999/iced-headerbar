#!/bin/sh
# Documentation checks: Cargo/README version consistency and markdown lint.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

fail() {
  echo "docs-check: $*" >&2
  exit 1
}

VERSION=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -1)
[ -n "$VERSION" ] || fail "cannot read package version from Cargo.toml"
LOCK_VERSION=$(awk '
  /^name = "iced-headerbar"$/ { in_pkg = 1; next }
  in_pkg && /^version = "/ {
    gsub(/^version = "/, "")
    gsub(/"$/, "")
    print
    exit
  }
' Cargo.lock)
[ "$LOCK_VERSION" = "$VERSION" ] ||
  fail "Cargo.lock version ($LOCK_VERSION) does not match Cargo.toml ($VERSION)"
GTK_THEME_VERSION=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' crates/iced-gtk-theme/Cargo.toml | head -1)
GTK_THEME_LOCK_VERSION=$(awk '
  /^name = "iced-gtk-theme"$/ { in_pkg = 1; next }
  in_pkg && /^version = "/ {
    gsub(/^version = "/, "")
    gsub(/"$/, "")
    print
    exit
  }
' Cargo.lock)
[ "$GTK_THEME_LOCK_VERSION" = "$GTK_THEME_VERSION" ] ||
  fail "Cargo.lock iced-gtk-theme version ($GTK_THEME_LOCK_VERSION) does not match Cargo.toml ($GTK_THEME_VERSION)"
grep -qF "tag = \"v$VERSION\"" README.md ||
  fail "README.md does not mention pinned tag v$VERSION"
grep -qF 'GPL-3.0-or-later' Cargo.toml ||
  fail "Cargo.toml does not declare GPL-3.0-or-later"
grep -qF 'GPL-3.0-or-later' README.md ||
  fail "README.md does not mention GPL-3.0-or-later"
[ -f COPYRIGHT ] || fail "COPYRIGHT is missing"

if ! command -v markdownlint-cli2 >/dev/null 2>&1; then
  echo "docs-check: markdownlint-cli2 missing (run in the CI image)" >&2
  exit 1
fi

markdownlint-cli2 "**/*.md" "#artifacts/**" "#target/**" "#vendor/**"
