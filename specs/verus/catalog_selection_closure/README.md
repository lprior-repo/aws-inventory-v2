# Catalog service-selection correspondence

Source pin: `4dab443bcd953d2a62a06a56b15ee74096411831`. This fixture does not modify runtime source.

| Boundary | Exact Rust source | Finite projection |
| --- | --- | --- |
| Empty selection preserves current catalog | `runtime/service_selection.rs:5–8` | Case zero preserves all eight nodes without traversal. |
| Explicit service and operation selectors produce roots | `service_selection.rs:9–11,37–65` | All 16 masks over four deliberately distinct root operations. Native-only guards cover a service-wide selector, duplicate selector, unknown later selector, and first-colon splitting. |
| Dependencies are child to producer | `service_selection.rs:67–105`; `runtime/decode/plans/context.rs:174–210` | Real production traversal executes plain/branch/tag sources and transformed alternatives in the eight-node fixture. A missing producer on an unselected plan is also checked natively; the index of links is built globally before traversal. |
| Keep explicit roots and every reachable producer | `service_selection.rs:117–135` | TLA+ adds any as-yet-unselected adjacent producer. The Verus executable uses the fixture’s fixed topological order; its final result is proved against an independently written per-root set relation. |
| Bootstrap is unioned after traversal | `service_selection.rs:12–34` | The bootstrap operation remains visible without including its dependency, except when the operation itself is among the roots. |
| Preserve original plan order, rebuild index | `service_selection.rs:12–21` | Native receipts assert that the chosen indices remain strictly ordered, and the adapter rebuilds its fixture index. TLC and Verus compare membership, not representation order or production index internals. |

Verifier imports the exact pinned Rust selector file and actual producer extraction bodies into a temporary native adapter. It compares all 16 receipt keys in both directions. TLC explores 151 distinct states. Reversing edges, omitting branch or tag parents, and adding bootstrap to traversal roots fail the TLC invariant and have matching exact mutated Rust witnesses. The Verus adapter proves equality for all 4-bit masks; mutations omitting branch or tag steps or adding bootstrap to roots update corresponding operational assumptions and fail the unchanged proof goal.

This is bounded correspondence for final selection over one fixture graph. Plan/index accessor and decoded-input boundaries are test adapters. It does not prove arbitrary graphs, the real decoder, full producer variant coverage, indexes, SQL, permissions, or termination/liveness. Each complete set is compared without claiming every internal worklist transition or Rust BFS effect is one-for-one with the TLA+ state machine.

Use Rust 1.100.0 for native Rust, official TLC 1.8.0, and official Verus 0.2026.12.06.d8ac11a with a separate Rust 1.100.1 home. Set `TLA2TOOLS_JAR`, `VERUS_BIN`, and `VERUS_RUSTUP_HOME` to absolute paths. Then run `moon run aws-inventory:formal-catalog-selection-closure`. The checker validates tool hashes and exact production source pins before running.
