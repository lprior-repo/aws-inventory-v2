# Fleet renew and release receipts

This check complements the full host-state model in `specs/tla/fleet_lease`.
Its scope is one normalized transaction decision after obtaining a row, not a
replacement for that model or a PostgreSQL integration test.

| Receipt | Production slice at main `4dab443bcd953d2a62a06a56b15ee74096411831` |
| --- | --- |
| Lost, no write | `state.rs:68–73,89–98` for renewal; `coordinate.rs:44–50` for release. Reject missing rows or any account/owner/epoch/contract mismatch; for renewal reject persisted expiry less than or equal to DB time. |
| Released, no write | `coordinate.rs:44–57`: matching row already has zero expiry, successful idempotent commit. |
| Released, write zero | Same slice: matching nonzero row can be live or expired. No live requirement, and write preserves owner, account, epoch and contract. |
| Renewed, write and return the same lease | `coordinate.rs:82–95,137–140` and `types.rs:63–70`: validate interval, require a live persisted row, write the maximum of its expiry and the checked proposed expiry. Cached expiry in the lease token does not grant or revoke permission. |

The checker compiles those exact Rust function bodies with immediate-result
adapters for database row acquisition, write, and commit; it also confirms the
identity fields in any captured write and return/write equality on native
renewal. Some combinations (e.g. returning another account from a query keyed
on the expected account) are deliberately defensive branch tests, not claimed
reachable PostgreSQL states. The source-pinned model treats unsupported
durability and transaction outcomes as out of scope, not as successes.

TLC and the separately specified executable Verus adapter project identical
receipts in both directions over 384 tuples: two operations, six persisted
phases, four Boolean identity fields, and two cached deadline values. Renewal
proposes 100000 using DB time 70000 and the legal 30000 ms interval. Verus proves
the generic receipt contract for the adapter independently of the finite input
matrix, taking the proposed deadline as an already computed input. This is not
a proof of the Rust async executor, SQL clock/locks, checked arithmetic at all
inputs, commit ambiguity, retries, or liveness.

TLC: 768 distinct states, 384 terminal receipts (370 Lost, 2 release no-write,
8 release writes, 4 renew writes). Identical compiled Rust/Verus receipt SHA-256
`243fc41c43e9e387cd5c9bf624f17fb6217b3fb1ede96ac8e0bfe9ec07f2895b`.
TLC's named invariant and Verus's postcondition reject each independent fault:
ignore contract (14 changed native receipts), require a live release (6),
needlessly rewrite zero (2), authorize from the cached expiry (5), and shorten
the lease on renewal (2).

Run with pinned Rust 1.100.0 on PATH, Java and official TLC 1.8.0 in
`TLA2TOOLS_JAR`, plus `VERUS_BIN` pointing to a verifier wrapper using Verus
`0.2026.12.06.d8ac11a` and its separate pinned Rust 1.100.1 toolchain. Use
`python3 specs/verus/fleet_lease_receipts/check.py` from the checkout.
