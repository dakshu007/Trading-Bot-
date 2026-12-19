#!/usr/bin/env bash
# Start the Rust API (release build) and the Next.js web app together.
# Ctrl-C stops both. No API keys, wallets or network services are required.
#
#   pnpm dev        offline: synthetic fixture, mock signer, no external calls
#   pnpm dev:live   also enables the free, key-less integrations:
#                   - live market data from the GeckoTerminal public API
#                   - read-only Solana RPC (public mainnet endpoint) for wallet watch
#                   - devnet-only sandbox signer for signing rehearsals
#                   Real-money trading stays disabled either way.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -f .env ]; then set -a; . ./.env; set +a; fi
if [ "${1:-}" = "--live" ]; then
  export MARKET_DATA_PROVIDER=geckoterminal
  if [ -z "${SOLANA_RPC_URL:-}" ]; then export SOLANA_RPC_URL=https://api.mainnet-beta.solana.com; fi
  export SIGNER_PROVIDER=devnet-sandbox
  echo "▸ live integrations on: GeckoTerminal market data · read-only Solana RPC · devnet sandbox signer"
fi
export APP_MODE="${APP_MODE:-demo}"
export API_ADDR="${API_ADDR:-127.0.0.1:8787}"
export DATA_DIR="${DATA_DIR:-.data}"
export STUDIO_API_URL="${STUDIO_API_URL:-http://$API_ADDR}"

echo "▸ building API (release)…"
cargo build --release -p studio-api
echo "▸ starting API on http://$API_ADDR (real-money trading disabled)"
./target/release/studio-api &
API_PID=$!
trap 'kill $API_PID 2>/dev/null || true' EXIT INT TERM

for _ in $(seq 1 60); do
  curl -sf "http://$API_ADDR/v1/health" >/dev/null 2>&1 && break
  sleep 0.5
done

echo "▸ starting web on http://localhost:3000"
pnpm --filter @studio/web dev
