# cmdb-ui GPU Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix the defects found in the cmdb-ui click-through, add a GPU effects pass, and add four CMDB features (Overview, Command palette, Change tracking, Table power features).

**Architecture:** Everything lives in `crates/cmdb-ui`. Effects extend the existing draw types with instance fields stepped from each widget's existing NextFrame tick (no shader time). Features are computed from rows the UI already loads. Each task leaves the four existing scenarios passing and appends its own steps to one new scenario, `tests/operations/polish.makepad`.

**Tech Stack:** Rust 1.100, Makepad 2.0 (`script_mod!` DSL, pinned rev 15cf31c), PostgreSQL fixture, Makepad HAL offscreen automation scripts.

**Spec:** `docs/superpowers/specs/2026-12-15-cmdb-ui-gpu-polish-design.md`

## Global Constraints

- Work only in `crates/cmdb-ui` (plus this plan's files). No new dependencies. Do not change the Makepad rev.
- Workspace lints are `deny` and must stay satisfied without `#[allow]`: no `unwrap`/`expect`/`panic`, no `as` casts (use `From`/`TryFrom`, or the crate's helpers such as `crate::dag::view::f32_of`), no indexing/slicing with `[]` (use `.get()`), no unchecked arithmetic on integers (use `checked_*`/`saturating_*`), no `unsafe`, no `todo!`/`dbg!`.
- Read `/home/claude/uitest/MAKEPAD_CHEATSHEET.md` before writing any DSL or shader. DSL errors only show at runtime.
- No shader may read `self.draw_pass.time`. Motion is driven from Rust with `NextFrame`, must settle and stop requesting frames, and must snap (no animation) when "Reduce motion" is on.
- Pixel shaders return premultiplied colour.
- Existing widget names and the four scenarios in `crates/cmdb-ui/tests/operations/{operator,restart,library,topology}.makepad` must keep passing; edit a scenario only where this plan changes the text it asserts.
- Tests are written first, named `given_..._when_..._then_...`, return `Result<(), Box<dyn std::error::Error>>` where they can fail, and live beside the code they test (`#[cfg(test)] mod tests` or the file's existing tests module).
- Verify with `/home/claude/uitest/verify.sh quick` while iterating and `/home/claude/uitest/verify.sh full /home/claude/aws-inventory-v2/crates/cmdb-ui/tests/operations/polish.makepad` before reporting. Every stage must print PASS. The polish scenario runs against the fixture with `topology.sql` loaded (1,206 deployed resources).
- Scenario steps use the HAL script language documented at the top of `~/.cargo/git/checkouts/makepad-*/15cf31c/platform/hal/src/automation.rs` (`click path=<name>`, `key <name> [mods]`, `text "..."`, `expect_text path=<name> "<text>"`, `sleep_frames <n>`, `snapshot <name>`). Look at the PNG each `snapshot` writes (under `/home/claude/uitest/v/polish/snap/`) with the Read tool to confirm the result looks right.
- Colours: accent teal `#55d9cb`, selection teal `#42d6c4`, path/selection amber `#f0b429`, background `#071522`, rail `#0c1c29`.
- One commit per task, message in the repo's style (one imperative sentence, no prefix). Commit only files you changed: `git add -- <paths> && git commit -m "<message>"`.

## Review Focus

- Zero rows (empty database or filter with no match): every new view shows one calm empty state, no divide-by-zero, no NaN sent to a shader.
- "Reduce motion" on: every new animation snaps; nothing keeps requesting frames.
- 5,000+ loaded rows: sort, palette matching and overview aggregation stay under one frame budget (no per-frame recomputation; recompute only when rows or query change).
- Non-ASCII names and tag values (the fixture has `製品 · Göteborg`): CSV export, palette matching and badges must not slice strings by byte index.
- Window resized to compact (960x600): new controls stay reachable or hide cleanly; nothing overlaps the table.

---

### Task 1: Single empty state in the inventory table

**Files:** Modify `crates/cmdb-ui/src/table.rs` (and `src/table/` helpers if the row-count logic lives there). Create `crates/cmdb-ui/tests/operations/polish.makepad`.

**Interfaces:** Produces widget names `table_empty_title`, `table_empty_detail`, `clear_filters_empty`.

- [ ] Write a failing unit test `given_no_matching_rows_when_item_range_is_computed_then_exactly_one_empty_item_is_drawn` against the function that decides how many list items the table draws (extract a pure function if none exists).
- [ ] Implement: when the filtered row count is 0 and loading has finished, the list draws exactly one empty item, vertically centred in the table: `table_empty_title` = `No resources match`, `table_empty_detail` = the existing status text (for example `0 of 1,206 deployed`), and a button `clear_filters_empty` (`Clear filters`) that does what the rail's `all_button` does. While loading, keep today's loading text, once.
- [ ] Create `polish.makepad` starting with: `wait_frame`, `wait_gpu`, `expect_text path=table_status "1,206 deployed"`, `key k ctrl`, `text "zzzz-no-such"`, `expect_text path=table_empty_title "No resources match"`, `snapshot polish-empty`, `click path=clear_filters_empty`, `expect_text path=table_status "1,206 deployed"`.
- [ ] Verify full; confirm in `polish-empty.png` that the message appears once. Commit.

### Task 2: Top-bar place marker and truthful hints

**Files:** Modify `crates/cmdb-ui/src/app/workspace.rs`, `src/ui.rs`; append to `polish.makepad`.

- [ ] Failing unit test in `src/app/workspace_tests.rs`: `given_each_view_mode_when_tabs_are_styled_then_exactly_one_top_control_is_active` over a pure function `active_top_control(mode: ViewMode) -> TopControl` with `Table|Graph|Investigation|Saved -> Inventory`, `Estate -> Estate`, `Fleet -> CollectionStatus` (Task 11 adds `Overview`).
- [ ] Implement the function and use it for styling; `collection_status` gets the same active look as the tabs.
- [ ] `map_gesture_hint` text becomes `Drag to pan · Scroll to zoom · Double-click to focus`. The rail label `Alt ↑ / ↓ · Select resource` gets the name `key_hint` and is visible only in Table mode.
- [ ] Append scenario steps: open Collection status, `snapshot polish-tabs-fleet`, return via `table_tab`. Verify full, look at the PNG, commit.

### Task 3: Honest saved-view saves

**Files:** Modify `crates/cmdb-ui/src/workflows.rs`, `src/workflows/panel.rs`.

- [ ] Failing tests in the `workflows` tests module: `given_an_existing_view_name_when_saved_again_then_outcome_is_updated_not_created`; `given_a_blocked_store_when_a_view_is_saved_then_nothing_is_added_and_the_reason_is_returned`; `given_a_blocked_store_when_a_bookmark_is_added_then_nothing_is_added`; `given_a_blocked_store_when_the_file_becomes_readable_again_then_reload_unblocks_it`.
- [ ] Implement: saving returns a distinct outcome for create vs update; the panel status reads `Saved filter` or `Updated filter`. While the store is blocked, `save_view` and bookmark add nothing in memory and the status reads `Saved views are read-only · <reason>`. The panel retries loading when it is opened again, so a restart is not needed.
- [ ] Verify full (the `library` and `restart` scenarios cover persistence). Commit.

### Task 4: Collection status and investigation state fixes

**Files:** Modify `crates/cmdb-ui/src/operations.rs`, `src/operations/tests.rs`, `src/investigate.rs` (+ its tests).

- [ ] Failing tests: `given_a_new_database_when_set_then_stored_record_figures_are_cleared` (the five `ops_*` footprint labels show `—` until a report arrives); `given_first_load_pending_when_synced_then_outcome_counts_show_a_dash_not_zero`; `given_an_active_search_when_a_hidden_difference_is_selected_then_the_search_is_cleared_and_the_difference_stays_selected`.
- [ ] Implement those three behaviours. Keep `expect_text ... "1"` style assertions in `operator.makepad` passing (final values unchanged).
- [ ] Verify full. Commit.

### Task 5: Relationship graph GPU pass

**Files:** Modify `crates/cmdb-ui/src/dag/widget/mod.rs`, `paint.rs`, `paint_style.rs`, `anim.rs`, `segment.rs`; append to `polish.makepad`.

**Interfaces:** Produces (used by Task 6): `DrawDagLine` gains `#[live] pub along: f32` (0..1 distance of this segment's start along its edge), `pub span: f32` (fraction of the edge this segment covers), `pub flow: f32` (0 = solid line, 1 = full energy), `pub phase: f32` (0..1, wraps). `DrawDagNode` gains `pub halo: f32` (0 = normal node; >0 = draw this quad as a soft glow of that strength, alpha falling off as `exp(-d/6.0)` from the rounded box edge). New draw type `DrawDagGrid` (deref `DrawQuad`) with `pub offset: Vec2f`, `pub scale: f32`, registered as `mod.draw.DrawDagGrid`. Pure helpers in `paint_style.rs`: `pub(crate) fn flow_strength(touches_emphasis: bool, on_evidence_path: bool, reduced_motion: bool) -> f32` and `pub(crate) fn advance_phase(phase: f32, dt: f64) -> f32` (speed 0.6 cycles/second, result in `[0,1)`).

- [ ] Failing tests in `paint_style.rs`: `given_reduced_motion_when_flow_strength_is_asked_then_it_is_zero`; `given_an_edge_touching_the_hovered_or_selected_node_then_flow_is_one`; `given_an_unrelated_edge_then_flow_is_zero`; `given_a_phase_near_one_when_advanced_then_it_wraps_into_zero_to_one` (also assert a negative or NaN `dt` leaves the phase unchanged).
- [ ] Line shader: premultiplied output; 1px soft edge across the line width (`self.pos.y`); when `flow > 0`, bright dashes travel from source to target: brightness `= smoothstep` pulse of `fract((along + pos.x * span) * 6.0 - phase)`, mixed toward white by at most 0.6 × `flow`. Paint passes `along`/`span` per bezier segment.
- [ ] Node halo: before each hovered node (strength `0.55 × hover fade`) and the selected node (strength 0.9) draw one extra `draw_node` quad inflated by 18px with `halo` set, coloured like the node border; then the node itself with `halo = 0`.
- [ ] Background: `draw_bg` becomes `DrawDagGrid`: dots of radius 1px on a 28px world pitch that pan and zoom with the camera (`offset`, `scale` from `ViewTransform`), plus a second layer at 0.35 × offset and half the alpha; dot alpha 0.10, fading to 0 between zoom 0.45 and 0.25. Colour `#55d9cb`.
- [ ] Animation: while any edge has `flow > 0` and motion is not reduced, the existing tick advances `phase` and requests the next frame; otherwise it must not request frames.
- [ ] Append scenario steps: search `i-000004`, `click path=open_resource_graph`, `sleep_frames 60`, `snapshot polish-graph`. Verify full, look at the PNG (grid visible, selected node glows, lines are not jagged), commit.

### Task 6: Estate map GPU pass

**Files:** Modify `crates/cmdb-ui/src/dag/estate/mod.rs`, `paint.rs`, `input.rs`; append to `polish.makepad`.

**Interfaces:** Consumes Task 5's `DrawDagGrid`, `DrawDagNode.halo`, `DrawDagLine.{along,span,flow,phase}`, `flow_strength`, `advance_phase`.

- [ ] Failing test in `src/dag/estate/tests.rs`: `given_a_double_click_whose_second_tap_lands_on_another_dot_then_the_dot_under_the_second_tap_opens`.
- [ ] Implement that fix; draw the grid background with the estate camera; halo under the hovered dot (0.55 × fade) and selected dot (0.9), inflated by 14px; edges of the hovered/selected neighbourhood flow with the shared phase, stepped from the estate tick under the same rules as Task 5.
- [ ] Append scenario steps: `click path=estate_tab`, `sleep_frames 90`, `snapshot polish-estate`, `click path=table_tab`. Verify full, look at the PNG, commit.

### Task 7: Table motion and kind badges

**Files:** Modify `crates/cmdb-ui/src/table.rs`; create `crates/cmdb-ui/src/table/badge.rs`, `src/table/glide.rs`.

**Interfaces:** Produces `pub(crate) fn badge_colour(kind: &str) -> Vec4f` (hue chosen by the service part of the kind, e.g. `EC2` in `AWS::EC2::Instance`, from this fixed palette in order of a stable hash modulo 8: `#4ea1ff #55d9cb #f0b429 #c792ea #ff7a90 #7bd88f #ffa261 #9aa7ff`; unknown or empty kind → `#7d8696`) and `pub(crate) fn glide(current: f64, target: f64, dt: f64) -> f64` (exponential approach, rate 22/s; returns `target` exactly when within 0.5px or when `dt` is not finite and positive).

- [ ] Failing tests: `given_two_kinds_of_one_service_then_they_share_a_badge_colour`; `given_an_empty_kind_then_the_neutral_colour_is_used`; `given_a_distant_target_when_glided_then_it_moves_toward_it_without_overshoot`; `given_a_target_within_half_a_pixel_then_glide_lands_exactly`.
- [ ] Selection bar: the table draws one teal (`#42d6c4`) 3px bar plus a faint row tint as its own quad, and its vertical position glides to the selected row with `glide`; it snaps under Reduce motion and when the selection is scrolled in from off-screen. Remove the per-row selected tint/mark.
- [ ] Hover: hovered row gets a left-to-right sheen (teal at 10% alpha fading to 0 by 60% of the width) faded in/out at rate 12/s (snaps under Reduce motion); hover clears when the list scrolls.
- [ ] Kind column: a small rounded pill (radius 9, fill = badge colour at 18% alpha, 1px border at 55% alpha) behind the existing friendly kind text.
- [ ] Verify full, look at `polish-empty.png`'s neighbours or add `snapshot polish-table` after clearing filters; commit.

### Task 8: Table power features

**Files:** Modify `crates/cmdb-ui/src/table.rs`, `src/ui.rs` (header row), `src/app/actions.rs`, `src/app/workspace.rs`; create `crates/cmdb-ui/src/table/sort.rs`, `src/table/csv.rs`; append to `polish.makepad`.

**Interfaces:** Produces `pub(crate) enum SortKey { Name, Id, Kind, Region, Account }`, `pub(crate) enum SortDir { Asc, Desc }`, `pub(crate) fn sorted_order(rows: &[Row], sort: Option<(SortKey, SortDir)>) -> Vec<usize>` (stable; `None` → identity), `pub(crate) fn rows_to_csv(rows: impl Iterator<Item = &Row>, max_rows: usize, max_bytes: usize) -> (String, usize)` (RFC 4180: header `name,id,kind,region,account,first_seen_utc,last_changed_utc`; fields containing `,` `"` CR or LF are quoted with `"` doubled; returns text and rows written). Widget names `sort_name`, `sort_id`, `sort_kind`, `sort_region`, `sort_account`, `export_csv`.

- [ ] Failing tests: `given_rows_when_sorted_by_name_descending_then_order_is_reversed_and_stable`; `given_no_sort_then_order_is_identity`; `given_a_name_with_comma_quote_and_newline_then_csv_quotes_and_doubles`; `given_a_non_ascii_tag_free_row_then_csv_keeps_utf8_intact`; `given_a_row_cap_then_csv_stops_and_reports_rows_written`.
- [ ] Sorting: header cells become buttons; a click cycles ascending → descending → off; the active header shows ` ▲` or ` ▼`. Sorting is a display permutation over the loaded rows (the data store's order is untouched); the selected resource stays selected and is scrolled into view; the permutation is recomputed only when rows or the sort change.
- [ ] Keys (Table mode, when no text input has key focus): `ArrowUp`/`ArrowDown` move the selection by one, `PageUp`/`PageDown` by ten, `Home`/`End` to first/last loaded row, `Enter` opens Relationships for the selection. Alt+arrows keep working.
- [ ] `export_csv` (`Export CSV`, next to Refresh; hidden in compact layout) copies the loaded filtered rows in display order with caps 5,000 rows / 2 MiB and sets `table_status` to `Copied <n> rows as CSV`.
- [ ] Append scenario steps: `click path=sort_name`, `click path=sort_name`, `expect_text path=detail_name` unchanged selection check, `snapshot polish-sorted`, `click path=export_csv`, `expect_text path=table_status "Copied 1,206 rows as CSV"`, `click path=sort_name` (back to off). Verify full, commit.

### Task 9: Change tracking

**Files:** Create `crates/cmdb-ui/src/table/age.rs`; modify `src/table.rs`, `src/ui.rs` (rail), `src/chrome.rs`, `src/app/actions.rs`, `src/dag/estate/paint.rs`, `src/dag/widget/paint.rs`; append to `polish.makepad`.

**Interfaces:** Produces `pub(crate) enum AgeBucket { Day, Week, Month, Older }`, `pub(crate) fn age_bucket(now_ms: i64, last_changed_ms: i64) -> AgeBucket` (age = `now_ms - last_changed_ms`; ≤ 86,400,000 → Day; ≤ 604,800,000 → Week; ≤ 2,592,000,000 → Month; larger → Older; a future timestamp, `last_changed_ms > now_ms`, → Day), `pub(crate) fn relative_age(now_ms: i64, then_ms: i64) -> String` (`just now`, `5 minutes ago`, `3 hours ago`, `12 days ago`, `2 years ago`; singular forms `1 minute ago` etc.), `pub(crate) enum ChangedWithin { Any, Day, Week, Month }`. Widget names `changed_any`, `changed_24h`, `changed_7d`, `changed_30d`.

- [ ] Failing tests for every bucket boundary (exactly at, one below, one above), a future timestamp, and `relative_age` singular/plural plus `given_a_changed_within_filter_when_rows_are_filtered_then_only_newer_rows_remain`.
- [ ] Rail: new section `CHANGED` under KINDS with four chips (`Any time`, `Last 24 hours`, `Last 7 days`, `Last 30 days`); one is active at a time; the filter is applied in memory against the wall clock, combines with the other filters, is cleared by `all_button`/`clear_filters_empty`, and is not written to saved views.
- [ ] Marks: a 6px dot before the row name coloured by bucket (Day `#55d9cb`, Week `#3aa99f`, Month `#2b6f73`, Older none). Inspector `detail_last_changed` appends ` · <relative age>`. In the estate map and the graph, resources changed within a week get a 1.5px teal outer ring.
- [ ] Append scenario steps: `click path=changed_24h`, `expect_text path=table_empty_title "No resources match"`, `click path=changed_any`, `expect_text path=table_status "1,206 deployed"`. Verify full, commit.

### Task 10: Collection status ring and count-up

**Files:** Modify `crates/cmdb-ui/src/operations/ui.rs`, `src/operations.rs`, `src/operations/tests.rs`; create `crates/cmdb-ui/src/operations/ring.rs`; append to `polish.makepad`.

**Interfaces:** Produces `pub(crate) fn ring_fractions(counts: [u64; 6]) -> [f32; 6]` (order complete, partial, inaccessible, unsupported, failed, unobserved; sums to 1.0 within 1e-5, or all 0.0 when the total is 0) and `pub(crate) fn count_up(from: u64, to: u64, t: f64) -> u64` (ease-out cubic, clamped `t`, exact endpoints). Widget name `outcome_ring`.

- [ ] Failing tests: `given_all_zero_counts_then_every_fraction_is_zero`; `given_counts_then_fractions_sum_to_one`; `given_t_zero_and_one_then_count_up_returns_the_endpoints`; `given_t_out_of_range_then_count_up_clamps`.
- [ ] `outcome_ring`: a 72px donut (ring thickness 9px, 2° gaps) left of the six tiles, drawn by one custom shader quad whose six segment fractions are instance values; colours complete `#55d9cb`, partial `#f0b429`, inaccessible `#c792ea`, unsupported `#7d8696`, failed `#ff7a90`, unobserved `#4ea1ff`; total number of checks centred inside. It sweeps in clockwise over 0.6s (ease-out cubic) when a report first arrives or the database changes. Tile numbers count up over 0.4s. Both snap under Reduce motion (add `set_reduced_motion` to the panel and call it where the app sets it for the maps).
- [ ] Append scenario steps: `click path=collection_status`, `expect_text path=outcome_complete_count "1"`, `sleep_frames 60`, `snapshot polish-collection`, `click path=table_tab`. Verify full, look at the PNG, commit.

### Task 11: Overview dashboard

**Files:** Create `crates/cmdb-ui/src/overview.rs`, `src/overview/ui.rs`, `src/overview/model.rs`; modify `src/main.rs`, `src/lib.rs` (module wiring as the other panels do), `src/ui.rs`, `src/app.rs`, `src/app/workspace.rs`, `src/app/actions.rs`; append to `polish.makepad`.

**Interfaces:** Consumes Task 9's `age_bucket`, Task 7's `badge_colour`, Task 2's `active_top_control` (add `ViewMode::Overview -> TopControl::Overview`). Produces `pub(crate) struct OverviewModel { pub total: usize, pub accounts: Vec<(String, usize)>, pub regions: Vec<(String, usize)>, pub kinds: Vec<(String, usize)>, pub untagged: usize, pub tagged_fraction: f32, pub first_seen: [usize; 5], pub changed: [usize; 4] }` and `pub(crate) fn overview_model(rows: &[Row], now_ms: i64) -> OverviewModel` (lists sorted by count descending then name, truncated to 8 with the remainder summed into a final `("Other", n)` entry; `first_seen` buckets ≤7d, ≤30d, ≤90d, ≤365d, older; `changed` buckets as `AgeBucket`). Widget names `overview_tab`, `overview_total`, `overview_accounts`, `overview_regions`, `overview_kinds`, `overview_untagged`, `overview_isolated`, `overview_kind_0`..`overview_kind_7`, `overview_account_0`..`overview_account_7`, `overview_region_0`..`overview_region_7`.

- [ ] Failing tests: `given_no_rows_then_the_model_is_all_zero_and_fraction_is_zero`; `given_rows_then_kinds_are_ranked_by_count_then_name`; `given_more_than_eight_kinds_then_the_rest_fold_into_other`; `given_rows_with_and_without_tags_then_untagged_and_fraction_agree`; `given_first_seen_ages_then_each_lands_in_its_bucket`.
- [ ] Panel: third top tab `Overview` (`ViewMode::Overview`). Top row of five number cards (`Resources`, `Accounts`, `Regions`, `Kinds`, `Untagged`) plus `Isolated` (from the same read Collection status uses for `ops_isolated`; `—` when unavailable). Below: three ranked bar lists (kinds with badge colours, accounts, regions) whose bars are one shader quad each and grow from 0 over 0.5s (ease-out cubic, staggered 30ms per row, snap under Reduce motion); a tag-coverage ring (reuse the ring shader approach from Task 10 if present, otherwise a two-segment arc) and two small histograms (first seen, last changed). Clicking a bar row applies that account/region/kind filter and switches to Inventory. The model is rebuilt only when loaded rows change. Empty database: cards show `0` and one line `No resources loaded yet`.
- [ ] Append scenario steps: `click path=overview_tab`, `expect_text path=overview_total "1,206"`, `sleep_frames 60`, `snapshot polish-overview`, `click path=overview_kind_0`, `expect_text path=inventory_workspace_title "Inventory"`, `click path=all_button`. Verify full, look at the PNG, commit.

### Task 12: Command palette

**Files:** Create `crates/cmdb-ui/src/palette.rs`, `src/palette/ui.rs`, `src/palette/matcher.rs`; modify `src/main.rs`, `src/ui.rs`, `src/app.rs`, `src/app/actions.rs`; append to `polish.makepad`.

**Interfaces:** Produces `pub(crate) enum PaletteItem { Action(PaletteAction), Resource { index: usize, name: String, id: String } }`, `pub(crate) enum PaletteAction { GoInventory, GoEstate, GoOverview, GoCollectionStatus, GoSavedViews, Refresh, ToggleReduceMotion, ClearFilters, ExportCsv, FitMap }` with `fn label(self) -> &'static str` (`Go to Inventory`, `Go to Estate`, `Go to Overview`, `Go to Collection status`, `Go to Saved views`, `Refresh`, `Toggle reduce motion`, `Clear filters`, `Export CSV`, `Fit map`), and `pub(crate) fn palette_matches(query: &str, rows: &[Row]) -> Vec<PaletteItem>` (case-insensitive substring on action label, resource name and id; actions first in declaration order, then resources in row order; at most 8 items; empty query → the first 8 actions; comparison via `char` lowercase, never byte slicing). Widget names `palette`, `palette_input`, `palette_row_0`..`palette_row_7`, `palette_hint`.

- [ ] Failing tests: `given_an_empty_query_then_the_first_eight_actions_are_listed`; `given_a_query_matching_actions_and_resources_then_actions_come_first_and_the_list_is_capped_at_eight`; `given_a_mixed_case_non_ascii_query_then_matching_is_case_insensitive`; `given_no_match_then_the_list_is_empty`.
- [ ] Behaviour: `Ctrl+P` (and `Cmd+P`) toggles a centred overlay 560px wide over a 55% black scrim; typing filters; `ArrowUp`/`ArrowDown` move the highlighted row (wrapping); `Enter` runs it; `Escape` or a scrim click closes. Running a resource selects it in Inventory (switching mode if needed) and scrolls it into view. Opening/closing fades and scales from 0.97 over 0.12s (snap under Reduce motion). Empty result shows `palette_hint` = `No matches`. Ctrl+K keeps focusing the search box.
- [ ] Append scenario steps: `key p ctrl`, `text "overview"`, `expect_text path=palette_row_0 "Go to Overview"`, `snapshot polish-palette`, `key enter`, `expect_text path=overview_total "1,206"`, `key p ctrl`, `text "i-000004"`, `key enter`, `expect_text path=detail_id "i-000004"`. Verify full, look at the PNG, commit.

### Task 13: Control polish and scenario wiring

**Files:** Modify `crates/cmdb-ui/src/templates.rs`, `crates/cmdb-ui/tests/operations/run.sh`, `README.md` (the cmdb-ui section, if one exists; otherwise skip the README).

- [ ] `InventoryButton` shader: keep the anti-aliased rounded box; add a top-to-bottom light gradient (white at 6% alpha at the top to 0 at 60% height) scaled by `hover`, and a 3px outer focus glow in `theme.color_focus` at 35% alpha scaled by `focus` (the quad must not grow: draw the glow inside the existing bounds by insetting the box 3px only while `focus > 0`... if that shifts layout or text, use a 1px brighter inner ring instead). No behavioural change.
- [ ] Add a third block to `run.sh` that loads `fixture.sql` + `topology.sql` and runs `polish.makepad` exactly like the topology block does.
- [ ] Verify full; look at any three polish PNGs to confirm controls still read well. Commit.
