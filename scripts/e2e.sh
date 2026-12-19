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
# `next start` spawns `next-server` as a grandchild, so the web server runs in its own process
# group and the whole group is killed; otherwise a stale server keeps the port and the next run
# silently tests against it.
cleanup() {
  kill $API_PID 2>/dev/null || true
  [ -n "${WEB_PID:-}" ] && kill -- "-$WEB_PID" 2>/dev/null || true
  # macOS has no setsid: fall back to whatever still listens on the web port.
  if command -v lsof >/dev/null 2>&1; then
    lsof -ti "tcp:$WEB_PORT" -sTCP:LISTEN 2>/dev/null | xargs kill 2>/dev/null || true
  fi
}
trap cleanup EXIT INT TERM
for _ in $(seq 1 60); do curl -sf "$STUDIO_API_URL/v1/health" >/dev/null && break; sleep 0.5; done

if curl -sf "http://localhost:$WEB_PORT/" >/dev/null 2>&1; then
  echo "port $WEB_PORT is already serving; stop that process first" >&2
  exit 1
fi
pnpm --filter @studio/web build
if command -v setsid >/dev/null 2>&1; then
  setsid bash -c "cd apps/web && exec npx next start -p $WEB_PORT" > /tmp/studio-e2e-web.log 2>&1 &
else
  (cd apps/web && exec npx next start -p "$WEB_PORT") > /tmp/studio-e2e-web.log 2>&1 &
fi
WEB_PID=$!
for _ in $(seq 1 60); do curl -sf "http://localhost:$WEB_PORT/" >/dev/null && break; sleep 0.5; done

cd apps/web && E2E_BASE_URL="http://localhost:$WEB_PORT" npx playwright test --trace off "$@"
