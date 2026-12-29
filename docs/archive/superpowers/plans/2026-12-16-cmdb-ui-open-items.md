# Viewer open items: fixes, property tests and proofs

**Goal:** close the seven open items left by the ontology and explorer review, and pin the three decisions that carry them with property tests, Verus and Flux so they cannot regress silently.

**Scope:** `crates/cmdb-ui` and `specs/`. No engine or read-layer change.

## Global constraints

- Workspace lints are deny-level: no `unwrap`/`expect`/`panic`, no `as` casts, no `[]` indexing, no unchecked integer arithmetic, no `unsafe`.
- A proven function may carry one narrowly scoped `#[allow(clippy::arithmetic_side_effects, reason = "…")]`, exactly as `crates/engine/src/inventory/projection/runner/tag_page_debit.rs` does, and only when a Flux contract with `check_overflow = "strict"` proves the arithmetic.
- No shader reads `self.draw_pass.time`. Colours come from `mod.tokens.*`.
- Every bounded list or cap that bites is shown to the user.
- Widget names and scenario-asserted texts do not change unless this plan says so.

## The three decisions

Each is one small pure function in the lib crate with unit tests, `proptest` properties, a Verus proof of the full contract and a Flux contract on the production source.

### D1. Held-resource admission — `crates/cmdb-ui/src/explore/budget.rs`

```rust
pub const MAX_HELD: usize = 10_000;
/// How many of `incoming` new members may be stored when `held` are stored under `cap`.
pub fn admit(held: usize, incoming: usize, cap: usize) -> usize
```

Contract: `result <= incoming`; `held <= cap` implies `held + result <= cap`; `held >= cap` implies `result == 0`; `held + incoming <= cap` implies `result == incoming` (nothing is refused while there is room).

Consequences the app must show: when `admit` grants fewer than asked, `explore_status` ends with ` · limit of 10,000 loaded reached`, the group's `Add` button reads `Limit` and is disabled, and `next_page` yields nothing for that stack while `held == cap`, so a refused page cannot be asked for again. Collapsing below the cap clears all three.

### D2. Back target — `crates/cmdb-ui/src/explore/history.rs`

```rust
/// Index of the most recent history entry that is drawn on the canvas, if any.
pub fn back_index(drawn: &[bool]) -> Option<usize>
```

Contract: `Some(i)` implies `i < drawn.len()`, `drawn[i]`, and no later entry is drawn; `None` implies no entry is drawn.

"Drawn" means a node in `ExploreGraph::visible()` (not folded into a stack, not hidden by the legend). Back selects and centres that entry and truncates history to it. Start over and a re-seed clear history.

### D3. Estate chip window — `crates/cmdb-ui/src/dag/estate/scope.rs`

```rust
pub const CHIP_SLOTS: usize = 12;
pub struct Window { pub start: usize, pub len: usize }
pub fn page_count(total: usize) -> usize
pub fn page_of(index: usize) -> usize
/// The services shown on chip page `page` out of `total`, clamped to the last page.
pub fn chip_window(total: usize, page: usize) -> Window
```

Contract: `start + len <= total`; `len <= CHIP_SLOTS`; `total > 0` implies `len > 0`; for every `i < total`, `chip_window(total, page_of(i))` contains `i`; consecutive pages do not overlap and together cover `0..total`.

The Estate chip row shows one window of services (most resources first). `estate_service_more` is replaced by a pager: `estate_service_prev` (`‹`), `estate_service_page` (`1–12 of 37`), `estate_service_next` (`›`), hidden when there is one page. Any service can be scoped. After a Refresh the row moves to the page that holds the scoped service; a scoped service that no longer exists clears the scope.

## Other fixes

- **M1:** a Page answer must not replace the inspector's neighbour list.
- **M2:** the `limit of 600 reached` note follows the current graph, not a sticky flag.
- **Compact window:** below 1100 px wide or 700 px tall the canvas hint moves out of the canvas (into the footer line) and the Path / Impact strip scrolls instead of wrapping.
- **Configuration:** no blank band in the header when there is no comparison; the limit note uses the warning token.
- **Tests:** an app-level test for worker restart and database switch (explorer and schema map return to "not loaded", outbox empty), and an end-to-end test of a superseded explorer load.

## Proof layout

`specs/verus/<topic>/` per decision, following `specs/verus/graph_tag_page_budget/`: `decision.rs` (Verus), `check_flux.rs` (Flux on the production file, plus a mutant that must fail), a small TLA+ model with one passing and at least two failing configurations where the decision has state (D1, D2), and `check.rs` tying them together. Registered in `specs/checks/Cargo.toml` and `moon.yml`. `specs/tla/cmdb_map_history/MapHistory.tla` gains the skip-undrawn Back and the reset.
