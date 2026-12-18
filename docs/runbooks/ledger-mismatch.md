# Runbook — ledger mismatch / order ambiguity

**Today:** the virtual ledger is double-entry with a hash chain; every run checks trial balance = 0 per asset and non-negative cash/reserved/positions (engine test `ledger_balances_and_equity_reconcile`). A violation is a bug: stop the session, export the run, file an issue with the decisions hash and ledger head hash.

**Future live path (not implemented):** on an unknown submission outcome, query and reconcile the existing attempt first — never generate a new transaction. If internal fills and independent chain observations disagree beyond tolerance, freeze new entries and escalate.
