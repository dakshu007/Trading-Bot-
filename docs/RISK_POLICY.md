# Risk policy (as implemented)

The risk engine (`crates/risk`) is independent of strategy logic and of the AI. It evaluates every entry and exit intent before any simulated order exists, and has veto power. Denials return a typed `ReasonCode` plus evidence, and appear in the decision trace.

## Policy resolution
Account default (`RiskPolicy::account_default(budget)`) is combined with the strategy's own limits using `tighten`: **the most restrictive value wins** (min of caps, max of reserves). Strategies can only tighten.

| Limit | Account default (budget = virtual capital) |
|---|---|
| Fee reserve kept aside | 0.05 SOL |
| Max order size | budget / 4 |
| Max open positions | 5 |
| Max total exposure | 3/4 × budget |
| Max per-instrument exposure | budget / 4 |
| Daily realized loss limit | budget / 5 (UTC day) |
| Max marked-equity drawdown | 25% |
| Max slippage | 10% |
| Max data age | 60 s |
| Max orders per minute | 30 |

## Entry checks (in order; first failure wins)
Emergency stop → strategy stopped → entries paused → feed gap on venue → stale/unknown data age → duplicate in-flight intent → max open positions (incl. pending entries) → cooldown → order rate → max order size → insufficient funds (incl. fee reserve) → total exposure → instrument exposure → daily realized loss → drawdown. Slippage is enforced at simulated execution through a minimum-output bound (`maxSlippageBps`); a fill that would exceed it fails. The mock signer then refuses `Live` mode unconditionally (`LiveTradingDisabled`).

## Exits
Risk-reducing exits are **not** blocked by entry pauses, cooldowns or entry budget. They are still refused on emergency stop (no new order creation of any kind), duplicate in-flight exit, feed gap, missing quote (`NoQuote`) or stale data — a position in a stale or gapped market stays open and is flagged rather than sold against an invalid price. Exit priority: explicit exit expression / stop loss / trailing stop / take profit / max hold, deterministic order. Stops are trigger rules, not guaranteed fill prices; an exit can fail or expire and is retried with bounded attempts.

## Reservations
Two-phase: `check_entry` → reservation (cash moved to `reserved` in the ledger) → fill commits or failure releases. One active intent per instrument; no repeated orders while a fill is unresolved.

## Stop controls
| Action | Effect |
|---|---|
| Pause entries | No new exposure; protective exits continue. |
| Stop strategy | Evaluation stops; open positions remain and are **marked, not liquidated**. |
| Emergency stop (workspace) | Blocks all new order creation & signing in every session; durable across restart; does not close positions; in-flight simulated orders may still settle. |
| Request closure | Separate action; submits simulated exits that may fail. |

## What this does not promise
The capital budget does not cap every possible loss under smart-contract, wallet or system failure. Simulated stops are not executable guarantees. Paper results are not live results.
