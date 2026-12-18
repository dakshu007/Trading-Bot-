#!/usr/bin/env bash
# Build the landing page as a static site for GitHub Pages into apps/web/out.
# Usage: PAGES_BASE_PATH=/Trading-Bot- scripts/build-pages.sh
# The app routes need the Rust API, so they are set aside during the export and restored after.
set -euo pipefail
cd "$(dirname "$0")/../apps/web"

APP_DIR="src/app/(app)"
HOLD="$(mktemp -d)"
restore() { if [ -d "$HOLD/(app)" ]; then mv "$HOLD/(app)" "$APP_DIR"; fi; rmdir "$HOLD" 2>/dev/null || true; }
trap restore EXIT

mv "$APP_DIR" "$HOLD/"
rm -rf out .next
STATIC_EXPORT=1 PAGES_BASE_PATH="${PAGES_BASE_PATH:-}" pnpm exec next build
touch out/.nojekyll
echo "Static site written to apps/web/out"
