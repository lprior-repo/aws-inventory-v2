# cmdb-ui: ontology layer and Makepad idiom pass (design)

## Intent
The viewer should let someone see how an AWS estate wires together and explore it without losing their place,
and every screen should use what Makepad 2.0 ships today instead of hand-built stand-ins.

## Findings (2026-12-16, main at 06423de6)
- Relationships loads one hop in PostgreSQL mode (a star; neighbour-to-neighbour edges never load), and
  selecting a neighbour discards the graph. No type-level view, legend, in-graph search, kind filter,
  selectable edges, or grouping; a hub of 200 neighbours lays out as one column about 11,000px tall.
- The pinned Makepad revision already is upstream head. The gap is idioms: fixed-width panes, no tooltips,
  no icons, about 350 raw hex colours, hand-built tabs, chips, dropdowns, empty and loading states.
- The engine emits about 166 uppercase relation names across 397 kinds with three sources
  (`model`, `reviewed-rule`, `inferred-exact`); the UI fixtures hold six lowercase triples.

## Goals (owner-approved 2026-12-16: both ontology levels; built-ins where safe; branch + draft PR)
1. Ontology tab, schema level: kinds as nodes (count, service colour), relation types as counted edges,
   with detail panels listing the real resources behind a kind or an edge.
2. Explorer, resource level (replaces today's Relationships behaviour): a persistent graph grown by expanding
   nodes in place; collapse, pin, folded stacks for large same-kind groups, legend toggles for kinds and
   relations, find-in-graph, trail, selectable edges with plain-language provenance, neighbour list.
3. Makepad pass on every screen: resizable panes, tooltips, icons, theme tokens, Select, Toolbar/Tabs, chips,
   empty states, spinners; visual work on Configuration and Saved views.
4. A realistic demo fixture generated from the catalog's relation table.

## Non-goals
Scraper, schema or read-layer SQL changes (existing reads only). Replacing the custom table, configuration tree,
command palette or map canvases with Makepad's DataGrid, TreeView, CommandPalette or charts. Dock. Custom window
chrome. TLA/Verus spec updates.

## Anti-goals
Idle frame burn; motion that ignores Reduce motion; unbounded reads (every scan is capped and says when it
truncated); breaking the existing scenarios; new dependencies; relaxed lints.

## Approaches
- A (chosen): reuse the existing DagView canvas for both levels. The schema map is a DagGraph whose nodes are
  kinds; the explorer is an accumulator that merges the neighbourhoods the existing loader already returns.
  Least new rendering code, keeps Path and Impact, inherits the effects and tests already in place.
- B: a new force-directed canvas for the ontology. Prettier for dense graphs, but a second renderer to maintain
  and verify headlessly, and it discards the layered left-to-right reading that suits "uses / in" relations.
- C: FalkorDB-only ontology via Cypher. Rejected: FalkorDB is optional at runtime; PostgreSQL must be enough.

## Builder's calls (not owner decisions)
The inspector's "Relationships" button keeps its name and opens the explorer. A plain click selects; expanding
is explicit. Kind counts come from loaded rows; relation counts from one capped pass over stored edges. Tall
layers wrap into sub-columns. Limits: 600 explorer nodes, 200,000 edges scanned for the schema map.
