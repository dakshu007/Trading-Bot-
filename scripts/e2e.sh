#!/usr/bin/env bash
# Browser end-to-end tests: production web build + in-memory API, driven by Playwright.
set -euo pipefail
cd "$(dirname "$0")/.."

export APP_MODE=demo DATA_DIR=":memory:" API_ADDR="127.0.0.1:${E2E_API_PORT:-8797}"
export STUDIO_API_URL="http://$API_ADDR"
WEB_PORT="${E2E_WEB_PORT:-3107}"

cargo build --release -p studio-api
./target/release/studio-api > /tmp/studio-e2e-api.log 2>&1 &
API_PID=$!
cleanup() { kill $API_PID ${WEB_PID:-} 2>/dev/null || true; }
trap cleanup EXIT INT TERM
for _ in $(seq 1 60); do curl -sf "$STUDIO_API_URL/v1/health" >/dev/null && break; sleep 0.5; done

pnpm --filter @studio/web build
(cd apps/web && npx next start -p "$WEB_PORT" > /tmp/studio-e2e-web.log 2>&1) &
WEB_PID=$!
for _ in $(seq 1 60); do curl -sf "http://localhost:$WEB_PORT/" >/dev/null && break; sleep 0.5; done

cd apps/web && E2E_BASE_URL="http://localhost:$WEB_PORT" npx playwright test --trace off "$@"
