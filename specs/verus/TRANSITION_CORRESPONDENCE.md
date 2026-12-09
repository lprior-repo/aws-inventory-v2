# TLA+ / Rust / Verus correspondence status

A bounded trace match is not a proof that two entire state machines refine one
another. Use **source-checked** only when the verification harness extracts the
identified production code, and **two-way bounded** only when both the projected
input set and each result match. Proving a formula separately in Verus does not
prove the TLA+ action that uses it, or its production caller.

| Protocol / boundary | Checked correspondence | Remaining obligation |
| --- | --- | --- |
| Loaded TSV clipboard | [Exact byte-cap guard](loaded_tsv_byte_budget/README.md): bounded table in both directions; Verus arithmetic under the stated byte-length/cap preconditions. | Row construction and order, receiver/revision semantics, I/O and feedback outcomes. |
| Fleet coordinator | [Exact strict-expiry comparison](fleet_lease_live_bridge/README.md): actual TLA+ `Live` and both extracted Rust comparisons; bounded comparison in both directions plus i64 Verus proof. | Deadline overflow correspondence, owner and epoch checks, admission, DB locking, settlement and ambiguous replies. The separate checked-add proof is not a TLA+ bridge. |
| Sweep release receipt | [Exact post-release match](sweep_release_bridge/README.md): native/TLC category bijection and Verus proof preserving opaque work errors. | Uncancelled return, release ordering/deadline/error precedence and ambiguous durable outcomes. |
| Graph clear versus copy | Source-audited TLA+ only. | Split short-page termination from the final one-row exhaustion probe; bind the predicate before modeling the snapshot/ack relation. |
| ZIP package receipt | Source-audited TLA+ only. | Bind payload/entry checks and distinguish durable publication from equal bytes and process crashes. |
| Controller restart / retry | [Exact recovery classifier](control_recovery_bridge/README.md): 200 native/TLC decisions with complete state/event/code; Verus proves the extracted branching over its integer types. | Acquisition wiring, reachable changed-budget restart, queued retirement and PostgreSQL event/commit receipt. |
| D7 Region exclusion counter | Source-audited TLA+ only. | Bind queue counters separately from the success marker and durable publication; establish production reachability before claiming traces across those layers. |
| D12 scope retirement | Scoped actual PostgreSQL regression and bounded TLA+ model, not a Verus bridge. | Bind exact authoritative-miss predicates without treating SQL lock, commit errors or receipts as pure Rust. |
| Export checkpoint receipt | Source-audited TLA+ only. | Match resume/validation and file rename/sync outcomes under explicit filesystem assumptions. |
| Catalog bootstrap receipt | Source-audited TLA+ only. | Model ordered artifacts and cached byte reuse, then bind observation and failure receipts without assuming atomic publish. |
| Saved workspace receipt | Source-audited TLA+ only. | Bind equal-filter no-op and result classification separately from persistence/CAS and another writer's effects. |

The checked bridges do not establish whole-program, one-for-one refinement. For a
new boundary, pin the working inputs, enumerate or justify the projection
domain, run an independent exact executable check, and demonstrate that a
small plausible wrong implementation fails in both tools. Track asynchronous
and durable external effects as separate obligations.

### Sweep release reply accumulation

`execution/draining/settlement.rs::settle_owned` normalizes raw successful and
stale release replies to success, wraps other store errors, then retains the
first hard error with `prior.and(next)`. The production model's
`SweepReleaseReceipt!Release` projects the prior error, raw reply, and next
error; the initial and second attempted releases exercise all 12 scoped
triples. `moon run :formal-sweep-release-fold` checks set equality with native
Rust and proves the exact match and composed precedence using a Verus adapter
with an explicit `and` contract. Stale-as-hard and last-hard-wins are negative
controls in both checks. This does not prove the stream, lease I/O, or the
separate timeout action. See [the bridge](sweep_release_bridge/README.md).
