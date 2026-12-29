# cmdb-ui Ontology Layer and Makepad Pass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a two-level ontology (schema map + expandable resource explorer) to the viewer and move every screen onto current Makepad 2.0 built-ins where that loses no behaviour.

**Architecture:** Everything lives in `crates/cmdb-ui`. Both ontology levels reuse the existing `DagView` canvas: the schema map feeds it a kind-level graph folded from one capped pass over stored edges; the explorer is a pure accumulator (`src/explore/`) that merges the neighbourhoods the existing loader already returns. The Makepad pass swaps hand-built controls for built-ins and raw hex for named tokens.

**Tech Stack:** Rust 1.100, Makepad 2.0 (`script_mod!` DSL, pinned rev 15cf31c = upstream head), PostgreSQL fixture, Makepad HAL offscreen automation scripts.

**Spec:** `docs/superpowers/specs/2026-12-16-cmdb-ui-ontology-design.md`

## Global Constraints

- Work only in `crates/cmdb-ui` (plus this plan's files and the README viewer section). No new dependencies. No read-layer or SQL changes outside test fixtures: use existing functions of `inventory-read` / `cmdb-view`.
- Workspace lints are `deny` and must stay satisfied without new `#[allow]`: no `unwrap`/`expect`/`panic`, no `as` casts, no `[]` indexing or slicing, no unchecked integer arithmetic, no `unsafe`, no `todo!`/`dbg!`.
- Read `/home/claude/uitest/MAKEPAD_CHEATSHEET.md` before writing DSL or shaders. DSL errors only show at runtime as `[E]` lines or missing widgets. Before using a Makepad built-in widget, read its source under `~/.cargo/git/checkouts/makepad-*/15cf31c/widgets/` and copy a usage that exists there. Inside a `script_mod!` block, `use mod.widgets.*` is a snapshot: a widget registered later must be referred to by its full `mod.widgets.Name`.
- No shader reads `self.draw_pass.time`. Motion is NextFrame-driven, settles, stops requesting frames, and snaps under "Reduce motion". Pixel shaders return premultiplied colour.
- Every read is bounded and every truncation is shown to the user in words.
- Existing widget names and the scenarios in `crates/cmdb-ui/tests/operations/{operator,restart,library,topology,polish,polish-b,tour}.makepad` must keep passing; edit a step only where this plan changes the text or behaviour it asserts, and say so in your report.
- Tests are written first, named `given_..._when_..._then_...`, return `Result<(), Box<dyn std::error::Error>>` where they can fail, and live beside the code they test.
- Verify with `/home/claude/uitest/verify.sh quick` while iterating and, before reporting, `/home/claude/uitest/verify.sh full <repo>/crates/cmdb-ui/tests/operations/{polish,polish-b,tour}.makepad` plus `ontology.makepad` once it exists (scenario files whose name starts with `ontology` run against `fixture.sql` + `ontology.sql`; the others against `fixture.sql` + `topology.sql`). Every stage must print PASS. Open each new `snapshot` PNG (under `/home/claude/uitest/v/<scenario>/snap/`) with the Read tool and judge it as a product screen.
- Colours: background `#071522`, rail `#0c1c29`, accent teal `#55d9cb`, selection teal `#42d6c4`, amber `#f0b429`. Service hues come from `table/badge.rs` `badge_colour`.
- One commit per task (fix rounds add commits), message one imperative sentence, adding only files you changed. Never push. Do not schedule reminders. Do not dispatch subagents. Write your report file as instructed.

## Review Focus

- A hub: one node with 500+ neighbours of one kind (the demo fixture has one). The explorer must stay readable (folded stack), bounded (node limit with a message), and responsive.
- An empty or edge-less database: schema map and explorer each show one calm empty state; no divide-by-zero, no NaN to a shader.
- Cycles and self-relations (A uses B, B uses A; a kind related to itself): layout terminates, both edges visible, no duplicate nodes.
- Hiding a kind or relation in the legend while a hidden node is selected or pinned: selection clears cleanly, nothing dangling is drawn, un-hiding restores it.
- Non-ASCII names and 128-byte relation labels: no byte slicing; long labels ellipsize.
- Window at 960x600: new panels collapse or scroll cleanly; split panes keep their minimums.

---

### Task 1: Realistic ontology demo fixture

**Files:** Create `crates/cmdb-ui/tests/operations/ontology.sql`, `crates/cmdb-ui/tests/operations/ontology.makepad`.

- [ ] Read `fixture.sql` and `topology.sql` in that directory to learn exactly how kinds, per-kind tables, resources, tags, edges and the deployed-kind catalog entry are inserted so the viewer lists a resource as deployed. `ontology.sql` is loaded after `fixture.sql` (run with `-v items=60 -v dense_map=off`) and must not break it.
- [ ] Generate with `generate_series`, in 2 accounts (`111111111111`, `222222222222`) and 3 regions (`us-east-1`, `eu-west-1`, `ap-southeast-2`): at least 36 kinds across at least 12 services (EC2 Instance, NetworkInterface, Subnet, VPC, SecurityGroup, Volume, RouteTable, InternetGateway, NatGateway, TransitGateway; ElasticLoadBalancingV2 LoadBalancer, TargetGroup, Listener; AutoScaling AutoScalingGroup; Lambda Function; ECS Cluster, Service, TaskDefinition; EKS Cluster, Nodegroup; RDS DBInstance, DBCluster, DBSubnetGroup; DynamoDB Table; S3 Bucket; KMS Key; IAM Role, InstanceProfile, Policy; SecretsManager Secret; SNS Topic; SQS Queue; Logs LogGroup; CloudFront Distribution; Route53 HostedZone; ACM Certificate; WAFv2 WebACL), about 3,000 resources in total with plausible names.
- [ ] Edges: at least 30 distinct uppercase relation labels taken from `catalog/relations.generated.tsv` at the repository root (for example `IN_VPC`, `IN_SUBNET`, `USES_SECURITY_GROUP`, `USES_SUBNET`, `USES_NETWORK_INTERFACE`, `USES_VOLUME`, `ENCRYPTED_BY`, `ASSUMES_ROLE`, `MEMBER_OF`, `IN_CLUSTER`, `USES_LOAD_BALANCER`, `USES_CERTIFICATE`, `USES_SECRET`, `USES_TOPIC`, `LOGS_TO`, `FOR_HOSTED_ZONE`, `FOR_WEB_ACL`, `USES_ROUTE_TABLE`, `USES_TRANSIT_GATEWAY`, `REFERENCES`), about 8,000 edges, wired plausibly (instances in subnets in VPCs; ENIs; security groups; load balancer → target group → instances; Lambda → role, subnet, security group, key; RDS → subnet group, key, security group; buckets → key; and so on). `source` values spread over exactly `model`, `reviewed-rule`, `inferred-exact`. Include: one hub (a single VPC `vpc-hub` that 600 resources point at with `IN_VPC`), one two-node cycle (`role-a` ASSUMES_ROLE `role-b` and back), one kind related to itself (Role → Role), 40 resources with no edges at all, a few names with non-ASCII characters, and tags on about 70% of resources. Give 5% of resources a `last_changed` within the past 3 days (relative to `now()`).
- [ ] End the file with a comment block stating the exact totals (resources, kinds, edges, distinct relation labels, distinct `(from_kind, relation, to_kind)` triples) as produced by the script; verify them with `psql` and paste the numbers.
- [ ] `ontology.makepad`: `wait_frame`, `wait_gpu`, `expect_text path=table_status "<exact deployed count text the app shows>"`, `sleep_frames 20`, `snapshot ontology-inventory`. Verify full with it; look at the PNG; commit.

### Task 2: Wrap tall layers in the graph layout

**Files:** Modify `crates/cmdb-ui/src/dag/layout/` (`mod.rs`, `place.rs`, `order.rs` as needed), `property_tests.rs`.

**Interfaces:** Produces `pub(crate) const WRAP_ROWS: usize = 14;` and the rule: a layer holding more than `WRAP_ROWS` nodes is placed as side-by-side sub-columns of at most `WRAP_ROWS` rows each (column-major, preserving the layer's order), sub-column gap 24, and later layers shift right by the extra width. Layers with `WRAP_ROWS` or fewer nodes are placed exactly as today.

- [ ] Failing tests: `given_a_layer_of_fourteen_when_placed_then_positions_match_the_unwrapped_layout`; `given_a_layer_of_two_hundred_when_placed_then_no_column_is_taller_than_fourteen_rows`; `given_a_wrapped_layer_when_placed_then_no_two_nodes_overlap_and_the_next_layer_starts_to_its_right`; a property test over random DAGs that node rectangles never overlap.
- [ ] Implement; keep every existing layout test passing. Edges to wrapped nodes keep attaching to the node's own left/right centre. Verify full; in `v/topology/snap/*.png` confirm small graphs are unchanged. Commit.

### Task 3: Explorer model (pure)

**Files:** Create `crates/cmdb-ui/src/explore.rs` (module root; register it beside the other modules), `crates/cmdb-ui/src/explore/model.rs`, `crates/cmdb-ui/src/explore/fold.rs`.

**Interfaces:** Produces (all `pub(crate)`):
`const MAX_NODES: usize = 600; const FOLD_OVER: usize = 12; const FOLD_KEEP: usize = 8; const UNFOLD_STEP: usize = 24;`
`struct Hood { root: String, nodes: Vec<HoodNode>, edges: Vec<HoodEdge>, truncated: bool }`, `struct HoodNode { id: String, name: String, kind: String }`, `struct HoodEdge { from: String, to: String, relation: String, source: String }` — a neutral copy of what the existing neighbourhood loader returns (add `From`/builder from the existing loaded-graph type the worker hands to `Data`).
`struct ExploreGraph` with: `fn seed(&mut self, hood: &Hood)` (clears, then merges; root is expanded and first on the trail); `fn merge(&mut self, hood: &Hood) -> Merge` where `Merge { added_nodes: usize, added_edges: usize, folded: usize, limit_reached: bool }` (marks `hood.root` expanded; nodes/edges already present are not duplicated; when one expansion brings more than `FOLD_OVER` new neighbours sharing kind, relation and direction, keep the first `FOLD_KEEP` by name and represent the rest as one stack node with id `stack:<root>:<relation>:<direction>:<kind>` and label `+<n> more`; never exceed `MAX_NODES`, set `limit_reached`); `fn unfold(&mut self, stack_id: &str) -> usize` (moves up to `UNFOLD_STEP` members out of the stack, removing the stack when empty); `fn collapse(&mut self, id: &str) -> usize` (un-expands `id`; removes nodes that were introduced only by `id`'s expansion and are not the seed, pinned, expanded or on the trail's last entry; returns nodes removed); `fn toggle_pin(&mut self, id: &str) -> bool`; `fn visit(&mut self, id: &str)` (append to trail, dropping an immediate repeat, trail capped at 32); `fn trail(&self) -> &[String]`; `fn set_kind_hidden(&mut self, kind: &str, hidden: bool)`; `fn set_relation_hidden(&mut self, relation: &str, hidden: bool)`; `fn legend(&self) -> Legend` where `Legend { kinds: Vec<LegendRow>, relations: Vec<LegendRow> }`, `LegendRow { name: String, count: usize, hidden: bool }` sorted by count descending then name; `fn find(&self, query: &str) -> Vec<String>` (case-insensitive substring over name and id via `char`s, visible nodes only, at most 50); `fn visible(&self) -> View` where `View { nodes: Vec<ViewNode>, edges: Vec<ViewEdge> }` excludes hidden kinds, hidden relations and edges with a hidden endpoint; `ViewNode { id, name, kind, expanded: bool, pinned: bool, stack: Option<usize> }`, `ViewEdge { from, to, relation, source }`; `fn neighbours(&self, id: &str) -> Vec<NeighbourGroup>` (`{ relation: String, outgoing: bool, kind: String, members: Vec<String> }`, including folded members); `fn node_count(&self) -> usize`, `fn is_empty(&self) -> bool`.
`fn source_words(source: &str) -> &'static str`: `model` → `Stated by the AWS API model`; `reviewed-rule` → `From a reviewed reference rule`; `inferred-exact` → `Inferred from an exact identifier match`; anything else → `Recorded by the collector`.

- [ ] Failing tests (one behaviour each): seed marks root expanded and on the trail; merging the same hood twice adds nothing; two hoods sharing a neighbour keep one node and both edges; 13 same-kind same-relation neighbours fold to 8 + a stack of 5, 12 do not fold; unfold moves 24 then removes the emptied stack; collapse removes only nodes introduced solely by that expansion and keeps pinned, expanded and seed nodes; collapse then re-merge restores them; the 600-node limit sets `limit_reached` and adds nothing beyond it; hiding a kind removes its nodes and their edges from `visible()` but not from `legend()`; hiding a relation keeps its endpoints; a two-node cycle and a self-edge are kept once each; `find` is case-insensitive on non-ASCII names; trail drops immediate repeats and caps at 32; `source_words` for each case; an empty graph yields empty view and legend.
- [ ] Implement. Nothing in this task touches DSL or widgets. Verify quick + the unit stage of full. Commit.

### Task 4: Named theme tokens

**Files:** Modify `crates/cmdb-ui/src/templates.rs` (token definitions) and every file under `crates/cmdb-ui/src` that has a `script_mod!` block with raw hex colours.

- [ ] Read `/home/claude/makepad-skills/skills/makepad-2.0-theme/SKILL.md` and how the pinned Makepad defines and overrides theme values (`widgets/core/src/theme_desktop_dark.rs`); pick the mechanism that works for app-level named colours in this revision (prove it with a two-line trial that renders) and define the palette once, with names by role (for example surface, surface raised, surface sunken, border, border strong, text, text muted, text faint, accent, selection, warning, danger, info, plus the service hues).
- [ ] Replace raw hex literals in DSL blocks with those tokens. Same rendered colours: this task changes no pixel on purpose. Where two literals differ by an imperceptible amount for the same role, unify on one and list those in your report. Leave Rust-side colour constants (paint code) alone except to point them at one shared constants module if trivial.
- [ ] Acceptance: `grep -c '#[0-9a-fA-F]\{6\}' ` over DSL blocks drops by at least 80% (report before/after counts); `verify.sh full` passes; compare three before/after tour screenshots by eye (`01-inventory`, `12-overview`, `13-collection-status`) and report any visible difference. Commit.

### Task 5: Shell on Makepad built-ins

**Files:** Modify `crates/cmdb-ui/src/ui.rs`, `src/templates.rs`, `src/chrome.rs`, `src/app/workspace.rs`, `src/app/actions.rs`; create `crates/cmdb-ui/src/tips.rs` if a helper is needed.

- [ ] Resizable panes: the facet rail and the inspector become split panes using Makepad's `Splitter` (read `widgets/core/src/splitter.rs` first). Defaults 192px and 260px, minimums 150px and 220px, maximum 40% of the window each; the compact layout (below 1100px wide) keeps today's behaviour. Sizes persist for the session. Existing widget names inside the panes keep working in scenarios.
- [ ] Top bar: a Makepad `Toolbar`-style row if the built-in fits, with the view tabs as one tab group; keep names `table_tab`, `estate_tab`, `overview_tab`, `collection_status` and the active-control logic and tests. Add a fifth tab `ontology_tab` (`Ontology`) that for now shows an empty workspace `ontology_workspace` with the single line `Ontology loads here` (Task 8 fills it) and `ViewMode::Ontology` wired through `active_top_control` and its tests.
- [ ] Icons: use Makepad's `Icon` with the bundled SVGs (`widgets/resources/icons`) for the logo mark, search, refresh, sort direction, and the inspector actions where a fitting icon exists; text stays beside icons on primary actions.
- [ ] Tooltips: add Makepad `Tooltip` (or `CalloutTooltip`) support and show the full text on hover for ellipsized labels in the rail (kind chips), the table (name, id, kind) and the inspector (hash, name). One shared helper; a tooltip never steals key focus and hides on scroll.
- [ ] Graph toolbar: `map_direction` becomes a Makepad `Select` with options `All directions`, `Incoming`, `Outgoing` (same name, same behaviour; update any scenario step that clicked it to cycle).
- [ ] Verify full; open `01-inventory`, `06-relationships`, `15-inventory-compact` from the tour and confirm layout is intact, icons read, nothing overlaps; add tour steps `click path=ontology_tab`, `snapshot 17-ontology-placeholder`. Commit.

### Task 6: Explorer in the Relationships view

**Files:** Modify `crates/cmdb-ui/src/graph_view.rs`, `src/data/mod.rs`, `src/app/requests.rs`, `src/app/actions.rs`, `src/app/workspace.rs`, `src/app/frame_harness.rs`, `src/dag/builder.rs`, `src/dag/widget/` (`input.rs`, `mod.rs`, `paint.rs`), `src/worker/graph_tasks.rs`, `src/ui.rs` (graph workspace only); append to `ontology.makepad`.

**Interfaces:** Consumes Task 3's `ExploreGraph`, `Hood`, `Merge`, `View`. Produces widget names `explore_expand`, `explore_collapse`, `explore_pin`, `explore_reset`, `explore_status`, `explore_trail`, and the status wording below.

- [ ] Failing tests for the pure pieces you add (which action a click, double-click, Enter or button maps to; status wording; `View` → drawable graph conversion keeps ids stable).
- [ ] Behaviour: opening Relationships for a resource seeds the explorer with that resource's neighbourhood (the existing loader). In PostgreSQL mode the loader additionally fetches wiring among the nodes it returns using the existing `edge_frontier` read in chunks of its node cap, so neighbour-to-neighbour edges appear (bounded; note truncation). A plain click on a node selects it (inspector follows) and never reloads the graph. Expanding a node (`explore_expand` `Expand`, double-click, or Enter with a node selected) loads that node's neighbourhood and merges it in place; the camera keeps its position and eases only enough to show new nodes; new nodes fade in. `explore_collapse` (`Collapse`), `explore_pin` (`Pin` / `Unpin`), `explore_reset` (`Start over`, back to just the seed). Expanded nodes show a small filled marker, pinned nodes a pin mark, stacks draw as a stacked-card node labelled `+<n> more · <kind>` and unfold on double-click.
- [ ] `explore_status` reads `<n> resources · <m> relationships · <k> expanded` plus ` · some neighbours not loaded` when any load was truncated and ` · limit of 600 reached` when applicable. `explore_trail` is a row of up to 8 clickable crumbs (most recent last, older ones behind a leading `…`) that select and centre that node; `Back` steps the trail.
- [ ] Path, Impact, Fit, Trace, direction and relationship filter keep working on the accumulated graph. Existing scenario assertions about the one-hop status text may change: update them to the new truthful text and list each change.
- [ ] Append to `ontology.makepad`: search `vpc-hub`, open Relationships, `expect_text path=explore_status` (exact text after seeding the hub: it must show folded stacks, not 600 nodes), `snapshot ontology-explorer-hub`; select an instance via search, open Relationships, `click path=explore_expand` on a neighbour chosen by raw coordinates or by keyboard, `snapshot ontology-explorer-expanded`, `click path=explore_reset`. Verify full; judge both PNGs (readable, no 11,000px column, wiring visible); commit.

### Task 7: Explorer side panel and selectable edges

**Files:** Create `crates/cmdb-ui/src/explore/panel.rs`, `src/explore/ui.rs`, `src/dag/widget/edge_hit.rs`; modify `src/dag/widget/input.rs`, `mod.rs`, `paint.rs`, `src/graph_view.rs`, `src/ui.rs` (graph workspace), `src/app/actions.rs`; append to `ontology.makepad`.

**Interfaces:** Produces `pub(crate) fn nearest_edge(point: Vec2d, edges: &[EdgeCurve], tolerance: f64) -> Option<usize>` (distance to the sampled bezier, tolerance 6px in screen space) and widget names `explore_find`, `explore_legend`, `legend_kind_0..15`, `legend_relation_0..15`, `explore_neighbours`, `neighbour_add_all`, `edge_card`, `edge_card_relation`, `edge_card_source`, `edge_card_explore_from`, `edge_card_explore_to`.

- [ ] Failing tests: `nearest_edge` (hit within tolerance, miss outside, nearest of two, empty list); legend row toggling maps to `set_kind_hidden` / `set_relation_hidden`; selection clears when its node becomes hidden.
- [ ] A collapsible panel on the right of the graph (inside the graph workspace, 280px, a split pane if Task 5's splitter fits, hidden in map focus and compact layout) with three sections using Makepad `FoldHeader`: **Legend** (kinds with colour swatch, count and a visibility toggle; relations with count and toggle; up to 16 rows each, then `+ n more`), **Find** (`explore_find` text input; matches highlight in the graph, Enter cycles and centres), **Neighbours** of the selected node grouped by relation and direction as a virtualized list with an `Add` button per row and `neighbour_add_all` (adds through the same merge path, respecting the node limit).
- [ ] Edges are selectable: clicking within 6px of an edge selects it (amber, wider) and shows `edge_card`: `<from name> — <RELATION> → <to name>`, `edge_card_source` = `source_words(source)`, and two buttons that select the endpoint.
- [ ] Append to `ontology.makepad`: toggle a legend kind off and on, type in `explore_find`, click an edge by raw coordinates, `expect_text path=edge_card_source "<expected words>"`, `snapshot ontology-explorer-panel`. Verify full; judge the PNG; commit.

### Task 8: Schema map (Ontology tab)

**Files:** Create `crates/cmdb-ui/src/ontology.rs`, `src/ontology/model.rs`, `src/ontology/ui.rs`, `src/worker/ontology.rs`; modify `src/ui.rs` (ontology workspace), `src/app.rs`, `src/app/actions.rs`, `src/app/workspace.rs`, `src/worker.rs`; append to `ontology.makepad` and `tour.makepad`.

**Interfaces:** Produces `pub(crate) struct OntologyModel { pub kinds: Vec<KindNode>, pub relations: Vec<KindRelation>, pub edges_scanned: usize, pub truncated: bool }`, `KindNode { kind: String, service: String, resources: usize }`, `KindRelation { from_kind: String, relation: String, to_kind: String, count: usize, by_source: Vec<(String, usize)> }`, `pub(crate) const MAX_EDGES_SCANNED: usize = 200_000;`, `pub(crate) fn fold_ontology(edges: impl Iterator<Item = (String, String, String, String)>, kind_counts: &[(String, usize)], cap: usize) -> OntologyModel` (items are from_kind, relation, to_kind, source; relations sorted by count descending then names; kinds include every kind with resources or appearing in a relation), and widget names `ontology_status`, `ontology_canvas`, `ontology_fit`, `ontology_find`, `ontology_panel`, `ontology_kind_title`, `ontology_relation_title`, `ontology_rows`, `ontology_explore_0..9`.

- [ ] Failing tests: empty input → empty model; counts fold per triple and per source; a kind with resources but no relations still appears; the cap stops the scan and sets `truncated`; self-relation kept; ordering is deterministic.
- [ ] Worker: one pass over stored edges with the existing `visit_edges` read on the worker thread (never the UI thread), capped at `MAX_EDGES_SCANNED`, cancellable, started when the Ontology tab first opens and on Refresh; kind counts come from the loaded rows.
- [ ] Canvas: a second `DagView` instance fed a graph whose nodes are kinds (title = friendly kind name, subtitle = resource count with thousands separators, coloured by `badge_colour`, grouped so kinds of one service sit together where the layout allows) and whose edges are relations labelled `<RELATION> · <count>`; pan, zoom, hover lighting, Fit and find (`ontology_find` highlights matching kinds) work as in the explorer; relation labels thin out when zoomed out.
- [ ] `ontology_status`: `<k> kinds · <r> relationship types · <e> relationships scanned` plus ` · scan stopped at 200,000` when truncated; while loading show Makepad's `LoadingSpinner` and `Reading relationships…`; with no edges show one empty state `No relationships recorded yet`.
- [ ] Panel (right, 320px): selecting a kind shows its count, its outgoing and incoming relation types with counts, and the first 10 loaded resources of that kind, each with an `Explore` button (`ontology_explore_n`) that opens the explorer seeded with it and a `Show in Inventory` action that applies the kind filter. Selecting a relation shows `<from kind> — <RELATION> → <to kind>`, counts per source in words (`source_words`), and the first 10 real pairs (read on the worker with a bounded scan) each with `Explore`.
- [ ] Append to `ontology.makepad`: `click path=ontology_tab`, `expect_text path=ontology_status "<exact text for the fixture>"`, `snapshot ontology-schema`, select a kind (find `Subnet`, Enter), `snapshot ontology-schema-kind`, `click path=ontology_explore_0`, `expect_text path=inventory_workspace_title "Relationships"`, `snapshot ontology-explorer-from-schema`. Update the tour's page 17 to the real schema map. Verify full; judge the PNGs as product screens (legible at fit, hubs wrapped, labels not piled up); commit.

### Task 9: Table, Overview and palette on built-ins

**Files:** Modify `crates/cmdb-ui/src/table.rs`, `src/table/`, `src/overview.rs`, `src/overview/ui.rs`, `src/palette/ui.rs`, `src/app/command_palette.rs`, `src/templates.rs`.

- [ ] Table: loading state uses Makepad's `LoadingSpinner` with the existing text; the empty state uses the built-in empty-state widget if its look fits the app, otherwise restyle ours with an icon; sort headers show an `Icon` caret instead of a text glyph (header text and scenario assertions on header text: update truthfully).
- [ ] Overview: the three ranked bar lists become virtualized lists (Makepad `PortalList`) fed from the model instead of hand-numbered rows, keeping the first eight rows addressable by their existing names `overview_kind_0..7`, `overview_account_0..7`, `overview_region_0..7` for scenarios (if a virtualized list cannot expose stable names, keep the fixed rows and say why); number cards get an icon each; kind rows get a tooltip with the full kind.
- [ ] Palette: result rows become a virtualized list with the same row names for the first eight; each row shows a leading icon by item type (action vs resource) and, for actions with a shortcut, a Makepad `Kbd` chip.
- [ ] Verify full; judge `01-inventory`, `03-inventory-no-match`, `05-command-palette`, `12-overview` from the tour; commit.

### Task 10: Collection status, Configuration and Saved views

**Files:** Modify `crates/cmdb-ui/src/operations/ui.rs`, `src/operations.rs`, `src/investigate/ui.rs`, `src/investigate.rs`, `src/workflows/panel.rs`, `src/workflows.rs` (only if a label changes).

- [ ] Collection status: the search box uses the shared input template; outcome labels in rows become Makepad `Badge`/chip-style pills coloured by outcome; filter toggles become one chip group; a spinner shows while a refresh is in flight; row text that ellipsizes gets a tooltip.
- [ ] Configuration: restyle as a product screen in the app's visual language — header card with the resource identity and facts as labelled chips, the search box with an icon and clear button, the tree with Makepad `FoldButton`-style expanders (keep the custom virtualized tree and its names), type badges per value kind (string, number, boolean, null, object, array) in distinct quiet hues, search hits highlighted, the selected-value pane as a card with a copy button icon; the comparison bar shows added / removed / changed counts as coloured pills.
- [ ] Saved views: restyle — two cards with clear headers and counts as badges, rows with a leading icon, hover state and the selection bar, primary action per card emphasised and secondary actions quiet, disabled buttons visibly disabled, the long button labels kept; empty lists show a one-line empty state.
- [ ] No behaviour or widget-name changes; all existing scenarios pass untouched. Verify full; judge `10-configuration`, `13-collection-status`, `14-saved-views`, `16-collection-status-compact` from the tour against the other screens (same density, spacing and type scale); commit.

### Task 11: Estate map tooltips and scope trail

**Files:** Modify `crates/cmdb-ui/src/dag/estate/` (`mod.rs`, `input.rs`, `paint.rs`), `src/ui.rs` (estate workspace only), `src/app/workspace.rs`.

- [ ] Hovering a dot for 300ms shows a tooltip (shared helper from Task 5) with the resource name, friendly kind, account and region; it follows no faster than the hover fade and hides on pan, zoom or leave.
- [ ] The service legend at top-left becomes clickable chips: clicking a service dims every other service's dots and lines (click again to clear); a `Breadcrumb`-style scope line above the map reads `All services` or `All services › <service>`.
- [ ] `View relationships` opens the explorer (Task 6) for the selected dot. Verify full; judge `11-estate`; commit.

### Task 12: Scenario wiring, tour and README

**Files:** Modify `crates/cmdb-ui/tests/operations/run.sh`, `tour.makepad`, `README.md` (viewer section).

- [ ] `run.sh`: add a block that loads `fixture.sql` (items 60) + `ontology.sql` and runs `ontology.makepad`, mirroring the existing blocks (syntax-check with `bash -n`; it cannot be executed here).
- [ ] Tour: pages for the schema map, schema kind panel, explorer hub, explorer expanded with panel, in addition to the existing pages (the tour runs against `fixture.sql` + `topology.sql`; add the ontology pages to `ontology.makepad` as `snapshot tour-*` instead if they need the ontology fixture).
- [ ] README viewer section: add Ontology and Explorer (what they show, how to expand, collapse, pin, fold, legend, find, edge details), resizable panes, tooltips. Plain sentences. Verify full; commit.
