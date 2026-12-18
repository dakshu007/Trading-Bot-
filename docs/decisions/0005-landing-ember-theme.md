# 0005 — Landing page "ember" theme

**Status:** accepted (owner direction, 2026-12-18)

## Context
The owner supplied a reference shot for the landing page: a framed black hero, a vertical orange light
beam, a condensed two-tone headline, a three-column copy row and a three-cell call-to-action bar.

## Decision
- Rebuild the landing page in that style with **our own** brand, copy and imagery. No assets, text or
  branding from the reference are used. The hero scene is drawn procedurally (`EmberScene.tsx`): a
  seeded point-cloud terrain, a light beam, and a backlit candlestick standing in for the reference's
  human figure.
- Scope the warm accent to the landing page (`.theme-ember` in `globals.css`). The studio keeps its cool
  accent, where an orange accent would compete with the red loss colour.
- Display type: Archivo (SIL OFL) with its variable width axis, self-hosted by `next/font` at build time.
- Performance: glow and beam are a static half-resolution layer animated by CSS; the point layer is
  capped at 1.5x density, pauses off-screen or in hidden tabs, degrades on slow devices, and renders a
  still frame under `prefers-reduced-motion`.

## Consequences
CLAUDE.md §3's "one cool accent" applies to the product UI; the landing page now uses a warm accent by
owner choice. Moving the studio to the same palette would need a separate check of the
positive/negative status colours.
