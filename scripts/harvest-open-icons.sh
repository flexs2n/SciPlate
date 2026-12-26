#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SOURCES_DIR="$REPO_ROOT/target/icon-sources"
mkdir -p "$SOURCES_DIR"

fetch_github_tarball() {
  local name="$1"
  local url="$2"
  local target="$SOURCES_DIR/$name"
  if [ -d "$target" ]; then
    echo "Using cached source: $target"
    return
  fi
  echo "Downloading $name from $url..."
  mkdir -p "$target"
  curl -fsSL "$url" | tar -xz --strip-components=1 -C "$target"
}

fetch_github_tarball "bioicons" "https://github.com/duerrsimon/bioicons/archive/refs/heads/main.tar.gz"
fetch_github_tarball "healthicons" "https://github.com/resolvetosavelives/healthicons/archive/refs/heads/main.tar.gz"

EXTRA_ARGS=()
if [ -d "$SOURCES_DIR/nih-bioart" ]; then
  EXTRA_ARGS+=(--nih-bioart-dir "$SOURCES_DIR/nih-bioart")
fi
if [ -d "$SOURCES_DIR/scidraw" ]; then
  EXTRA_ARGS+=(--scidraw-dir "$SOURCES_DIR/scidraw")
fi

cd "$REPO_ROOT"
cargo run --release -p sciplate-cli -- icons build-pack \
  --bioicons-dir "$SOURCES_DIR/bioicons" \
  --healthicons-dir "$SOURCES_DIR/healthicons" \
  --manifest-dir "$REPO_ROOT/fixtures/open-svgs" \
  --db "$REPO_ROOT/packs/sciplate-starter-pack.sqlite" \
  --web-index "$REPO_ROOT/apps/desktop/public/starter-icons.json" \
  --report "$REPO_ROOT/reports/icon-pack-report.json" \
  --web-limit 300 \
  "${EXTRA_ARGS[@]}"
