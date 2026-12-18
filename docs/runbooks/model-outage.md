# Runbook — model provider outage

The trading path never calls a model. A model outage only affects the Studio assistant: drafts stay unchanged, the UI shows the error, and users can keep editing rules manually. Deterministic stops and risk checks are unaffected. Do not fall back silently to a weaker model after a policy refusal or security failure.

Today the provider is `mock`; the Anthropic adapter returns `unavailable`.
