# ADR 0004 — Deterministic mock model provider first

**Status:** accepted

`MockModelProvider` maps documented sample intents to structured proposals with keyword rules, returns `needs_clarification` for ambiguous requests and `unsupported` for features that do not exist (e.g. leverage, shorting, social sentiment). It refuses requests for keys, seed phrases, guaranteed profit or live execution. Every response carries `provenance.mock = true` and the routed model ID it *would* use (`claude-opus-5-5` / `claude-sonnet-5-5` / `claude-haiku-5-5`).

The Anthropic provider is a typed stub that returns `unavailable`. No external calls are made. Mock eval results (60 cases) test plumbing only and are never presented as model quality. Real model rows in the Model Lab are `NOT_RUN`.
