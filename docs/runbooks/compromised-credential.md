# Runbook — compromised credential

Today the only credential is the local dev token (`DEV_API_TOKENS`), which is not a secret and must never be exposed beyond localhost. If the API was reachable from elsewhere: stop it, rotate the token(s) in `.env`, restart bound to `127.0.0.1`, review the audit log (`GET /v1/audit`).

Production (not implemented): revoke at the signer first, engage emergency stop, rotate keys via the secret manager, reconcile all accounts, and do not resume trading automatically.
