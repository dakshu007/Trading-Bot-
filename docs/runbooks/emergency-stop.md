# Runbook — emergency stop

**Engage:** header button *Emergency stop* on any product page, or
`curl -X POST -H 'authorization: Bearer <token>' -H 'content-type: application/json' -d '{"engaged":true,"reason":"…"}' http://127.0.0.1:8787/v1/workspace/emergency-stop`

Effect: blocks new order creation and signing for every strategy/session in the workspace, immediately and durably (survives restart). Positions are **not** closed; in-flight simulated orders may still settle.

**Release:** requires `{"engaged":false,"confirm":true}`. Paused/stopped sessions stay as they are; resume each deliberately after checking Operations (health, gaps, reconciliation).
