# cmdb-ui: verified-working, GPU-forward, CMDB-grade (design)

## Intent
The Makepad viewer (`crates/cmdb-ui`) is the free, open-source front door for the inventory engine. It has to
be demonstrably working, feel like a real CMDB / asset-management tool, and visibly show off GPU rendering.

## What was found (2026-12-15 click-through on a software renderer)
All four scripted scenarios pass (312 steps). Reproduced: an empty search repeats its message in every row
slot; no top tab is highlighted outside Inventory/Estate. Found by reading: saved-view save silently
overwrites and can get stuck read-only while still listing unsaved entries; Collection status keeps the old
database's record counts; difference stepping loses its selection under a search; two hint texts are wrong;
the graph line shader returns straight alpha. Visually the app is flat: three small shaders, solid boxes and
lines, no motion besides camera moves.

## Goals
1. Fix every defect above.
2. GPU effects pass ("full showpiece", approved): energy flowing along graph edges, glow on hovered and
   selected nodes, a parallax dot grid behind both maps, a gliding selection bar and hover sheen in the table,
   an animated outcome ring and count-up numbers in Collection status, richer control states.
3. Four features (all approved), using only data already in PostgreSQL / already loaded: Overview dashboard,
   Command palette, Change tracking, Table power features (sort, kind badges, arrow keys, CSV export).

## Non-goals
Scraper, schema or read-layer changes. Configuration history (only the current record is stored). Persisting
new state in the saved-views file (format stays as is). TLA/Verus specs are not updated here.

## Anti-goals
Idle frame burn (no shader reads `draw_pass.time`; all motion is NextFrame-driven and settles). Motion that
ignores "Reduce motion". Breaking the four existing scenarios. New dependencies. Relaxing workspace lints.

## Approaches
- A. One shader kit, CPU-driven phase (chosen): add instance fields (`phase`, `flow`, `halo`) to the existing
  draw types and step them from the widgets' existing tick. Keeps "no frame burn", works with the scripted
  clock, honors Reduce motion in one place.
- B. Shader time (`draw_pass.time`): least code, but forces every-frame repaint whenever a time shader is
  visible. Rejected: it breaks the crate's settle-and-stop property and frame-harness budgets.
- C. Render maps to textures with post-process blur/bloom passes: most dramatic, but large, hard to verify
  headlessly, and risky on the pinned revision. Rejected for this pass.

## Design
See the plan (`docs/superpowers/plans/2026-12-15-cmdb-ui-gpu-polish.md`) for exact widget names, copy and
values. Owner approved the feature set, the effects list and delivery (branch + draft PR) on 2026-12-15.
Calls made by the builder, not the owner: command palette opens on Ctrl+P (Ctrl+K stays "focus search" so
existing scenarios and muscle memory hold); sorting is a view permutation over loaded rows; the changed-since
filter is session-only and measured against the wall clock; Overview is a third tab, not the landing view.
