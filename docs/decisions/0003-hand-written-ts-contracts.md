# ADR 0003 — Hand-written TypeScript contracts (for now)

**Status:** accepted temporarily

Rust types are the source of truth. The web app declares the subset it consumes in `apps/web/src/lib/types-*.ts`. Amounts cross the JSON boundary as decimal strings of atomic units (9 decimals, SOL) and are formatted with `BigInt`, never floats.

**Risk:** drift between Rust and TS. Mitigations now: API integration tests (Rust) and Playwright journeys exercise real responses. **Next:** generate types (e.g. `ts-rs` or a JSON-Schema export) once the dependency is reviewed, and add an OpenAPI document (§13.2 asks for one; not yet produced).
