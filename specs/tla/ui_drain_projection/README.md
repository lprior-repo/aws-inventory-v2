# CMDB worker drain receipt projection

The queue can deliver worker events in arrival order while the app consumes a coalesced order. This check fixes the meaning of **one drain of a fixed revision state**. It does not repeat the panel state, worker shutdown, or revision-lane models: equality filtering is an input to a different obligation, reduction of the accepted stream to a single UI delivery list.

| Contract | Pinned source |
| --- | --- |
| Page and graph revisions are distinct after a refresh followed by expansion; an unrevisioned event passes this filter. Stale revisioned events do not update a slot. | `crates/cmdb-ui/src/worker/protocol.rs:27–37,53–66` |
| The first 64 **raw** outputs are eligible for examination; a stale item consumes a slot in that prefix. | `worker/protocol.rs:5,79–85` |
| The last accepted event wins per slot. A normal graph and a harness graph share a slot; a snapshot clears accepted appends earlier in the same drain but not a later append. Other slots do not reset on a snapshot. | `worker/protocol.rs:86–99` |
| Delivery order is status, graph, replacement snapshot, append, estate, not arrival order. These events feed the application's ordered `apply_worker_event` calls. | `worker/protocol.rs:100–106`, `app.rs:206–214` |

TLC enumerates all sequences of at most three arrivals across six event variants and three revision classes (stale, exact for its own lane, and unrevisioned). The stateful fold is checked independently against a last-occurrence specification, including the append reset and final order. For each input, TLC emits an encoded sequence of selected arrival indices (not just a count). The checker compares the complete input/output map against a native harness compiled from the exact pinned Rust module, with projected distinct event IDs and otherwise abstract payloads. The native harness also verifies that 64 stale arrivals exclude a fresh 65th arrival, and that an accepted 64th arrival still excludes a 65th arrival.

Official TLC 1.8.0 explores 18,525 generated / 12,350 distinct states, with 6,175 distinct drain receipts matching native Rust 1.100.0. Wrong stale acceptance, keeping an append across a snapshot, and wrong slot ordering fail the named `Exact` invariant and the native oracle. TLC deliberately negates before/after append witnesses to confirm reachability. The extra native control moves the raw cap below the filter (after filtering) and fails at the real 64/65 boundary.

Run in an exact checkout with pinned Rust and release-verified TLC jar:

```sh
TLA2TOOLS_JAR=/path/to/tla2tools.jar PYTHONOPTIMIZE=1 python3 specs/tla/ui_drain_projection/check.py
```

Receipt pin: production protocol blob `4dc3d04844db8a9d011d8ad09a798e465a97758c` at `4dab443bcd953d2a62a06a56b15ee74096411831`. The checker verifies the complete source bytes before including the module. The model abstracts the thread schedule, revision changes during iteration, remaining queue contents across multiple drains, application widget state after dispatch, and event payloads (apart from identity by arrival index). The 64/65 results are targeted native boundary controls rather than exhaustive TLC at production capacity. No live GUI, SQL, or Verus claim.
