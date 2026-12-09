# Fleet coordinator claim decision correspondence

This standalone, bounded bridge covers `decide` and its checked `deadline`
helper in `crates/engine/src/inventory/postgres/fleet/coordinate.rs:97–140` at
main `4dab443bcd953d2a62a06a56b15ee74096411831`. The 44 extracted source
lines have SHA-256
`a621d5fab5518c861bacc643cbe4b1eab313b11e9f6015cc5583b27990e7cb90`.
Keep extracting rather than committing a copy of these production functions.

The projection has absent, expired, exactly-at-expiry and live row phases;
matching/unmatched owner; matching/unmatched contract; active/inactive sweep;
ordinary/maximum previous epoch; ordinary/near-overflow DB time.
Absent-row cases intentionally include duplicate semantic situations but
retain all six input labels. The bounded TLC numerical sentinel 1,000,000 represents
`i64::MAX`; ordinary cases do not use that sentinel, and the native and Verus
receipt adapters reject the raw numeric value 1,000,000. Native/Verus arithmetic
actually receives the i64 edge. Both compiled adapters project success identity
through the canonical requested owner/account/hash; the native adapter first
checks those exact fields returned by the production function.

| Outcome | Receipt code | Count | Production mapping |
|---|---:|---:|---|
| Contract mismatch | 1 | 44 | Early active-sweep invariant, or same-owner live contract mismatch (105–112, 119–121) |
| Busy under foreign owner | 2 | 12 | Live matching-active-contract or inactive, other owner (113–118) |
| Replay prior fence | 3 | 8 | Same live owner and same contract, exact previous epoch/deadline (113–122) |
| Epoch exhaustion | 4 | 24 | Fresh path checked epoch increment (124–127) |
| Deadline overflow | 5 | 20 | Fresh path checked time addition after epoch increment succeeds (128–140) |
| New or replacement fence | 6 | 20 | Accepted fresh path; exact new epoch/deadline (124–134) |

Official TLC 1.8.0: 256 generated, 128 distinct, depth 1. Executable Rust
1.100.0 includes the exact source with thin account/owner/error/state identity
types. Official Verus `0.2026.12.06.d8ac11a` on toolchain 1.100.1 proves an
independently specified case relation over its executable **scalar** classifier
with input guards `now >= 0`, `lease_ms > 0`, and `old_epoch >= 0`;
one verified, zero errors. The compiled Verus and exact-source native receipts
match byte-for-byte and compare both directions with TLC on all 128 keys.
Identical TSV-like comma-delimited receipt SHA-256:
`d5fba790d7f32ecfe2570355ad31f3b9ddb00111d65400a71ad9ea20dc1fb0f3`.

Native mutations distinguish exact expiry (`>=` yields 24 receipt changes)
and precedence (foreign-owner Busy before active contract mismatch yields 4).
Each also fails the independently written Verus postcondition and TLC
invariant on the intended witness. TLC invariant guards independent of Decision
reject a replay at exact expiry and require contract rejection for active absent
or mismatched retained rows. A matching live prior fence may retain a maximum epoch
without overflow; epoch increment is only tested after fresh path selection.

This is one isolated receipt correspondence, not Verus verification of the
`FleetLease` Rust type, compiled production function, SQL, or async runtime.
`claim_fleet` validates the supplied duration before the DB call, locks the
lifecycle gate and current coordinator row, uses DB time after the lock,
queries active sweep, writes iff new, commits, then returns. Neither the
DB transaction nor these boundary effects are in this decision table.
`FleetLease.tla` guards abstract admission/takeover and currently lacks active
hash mismatch or SQL lock intervals; an already accepted write retains its
shared coordinator row lock through settlement and may write after wall-clock
expiry while takeover waits. Work-item renew/release does not share the same
coordinator check. Those require their own model and real PostgreSQL checks.

Holzmann references read: `references/nasa-jpl-standards.md`,
`references/zero-cost-abstractions.md`.

Run `moon run :formal-fleet-claim-decision` with `TLA2TOOLS_JAR` and
`VERUS_BIN` set to absolute paths and the repository Rust toolchain on PATH.
The runner pins the reviewed Rust source fragment, checks the entire input
domain and outcome frequencies, and checks specific failures for each checker.
The independent review confirmed the boundary mapping for the modeled inputs.
The executed cases cover rejecting overflow, not a new deadline landing exactly
at `i64::MAX` or incrementing `i64::MAX - 1` to `i64::MAX`; those native
receipt edges are separate follow-ups.
