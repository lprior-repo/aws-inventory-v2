# PostgreSQL completion-marker receipt correspondence

At main `4dab443bcd953d2a62a06a56b15ee74096411831`, the exact
`crates/engine/src/inventory/postgres/completion/success.rs:4,11–15`
runs one parameterized UPDATE. This companion to
`../postgres_sweep_completion` tests that statement, not transaction or
reader refinement. The source hash includes the wrapper and binds the fixture
to the original query text. The fixture extracts that literal and production
DDL, but does not call the Rust SQLx wrapper.

| Boundary | SQL behavior tested |
| --- | --- |
| Prior completed flag | Only zero can transition; nonzero 1 and 2 preserve both fields. |
| Current authority | A work row with current positive equal generation vetoes success unless its outcome is complete; a missing row is partial for this check. Authority mismatch and generation zero cannot veto. |
| Timestamp | Maximum signed observed timestamp over all same-sweep queue-matched outcomes, independent of authority or outcome class. Unmatched same-sweep outcome or other-sweep matching key cannot contribute. Empty join uses the caller timestamp. No assumption that nonnegative timestamps are enforced. |

TLC explores all 38,400 states and emits 19,200 keyed single-statement
receipts. The independently seeded PostgreSQL 18.7 database evaluates the exact
statement on all 19,200 cases, and a separately specified executable
two-slot Verus projection returns the same complete keyed set. All three
receipt streams match both ways:

`a7798bb77af030cb26d1c2e46bac1c3fbda273288c92f805196f82b2a2bc5c68`

Three Verus obligations cover the join contribution, signed maximum/fallback
and prior/veto/update separation. The model has two work keys, three signed
timestamp classes and a fixed fallback timestamp, and does not model SQL
engine evaluation, absent manifest, arbitrary wide data, asynchronous SQLx
execution, lock acquisition, other staged/retirement effects, ambiguous
commit, PG wire/security properties, or physical durability. Distinct input
value counts are fixture-specific, not assertions about reachable production
data. The model does not promise liveness.

Five deliberate faulty TLA variants violate `Safety` (authoritative mismatch,
missing-as-complete, authority-only aggregate, join leak and rewrite). Three
expected reachability witnesses check claimed missing, generation-zero maximum,
and negative maximum. The same missing-as-complete change alters exactly
268 PostgreSQL outputs, violates the original TLA property, and falsifies
the Verus veto postcondition. These mutants do not change production code.

Run `bash check.sh` in a separate scratch environment with absolute
`INVENTORY_SOURCE_ROOT`, `TLA_TOOLS_JAR`, `VERUS_BIN`, `PG18_ROOT`.
Use pinned TLC 1.8.0 and Verus `0.2026.12.06.d8ac11a` with its own Rust
1.100.1 toolchain. `PG18_ROOT` is an independently checksum-verified
PostgreSQL 18.7 package extraction, not a database directory. Verified
server package: `18.7-1.pgdg13+5`,
SHA-256 `c3c67b3eff04872768ba8f001dfd1c71486ec0f0c77d67afc0fe7943930ce3c7`.
Fixture PG is ephemeral, local-only, TLS verify-full, with no production
credentials; fsync and synchronous commit are checked, not a media-durability
proof. A test-only mutate-and-rerun database is separate.

Run with `moon run :formal-postgres-completion-receipts` from the checkout;
`TLA2TOOLS_JAR` is also accepted. The disposably started database accepts
only loopback TLS connections and uses an ephemeral SCRAM password.
