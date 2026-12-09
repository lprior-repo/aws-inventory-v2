# Scope freshness and pending-work report

Bounded independent specification on source main
`9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. The existing export checkpoint
model's README already identifies this as an unmodeled read-side boundary.
Do not treat it as a state machine in the SQL writer.

| Model operation | Rust/SQL mapping |
| --- | --- |
| Begin and retain one read view for both query phases | `crates/inventory-read/src/pg.rs:85–101` (`afa8a81e04ec9871c71e6cf0bb0429d08d77a67f`); `crates/inventory-read/src/pg/freshness.rs:80–95` (`ec7799d0494bd30c84d330d1a8873ac2abf6ad09`) |
| Select each scope's latest outcome, then compute global totals and apply filters | `pg/freshness.rs:11–31,47–68` |
| Preserve the observed timestamp for display and look up the latest complete timestamp separately | `pg/freshness.rs:57–62,186–215,229–231` |
| Global queue/lease counts do not become scope observations | `pg/freshness.rs:70–95`; modeled as independent queue changes, not a work-queue lifecycle proof |
| Keep totals on an empty page and check counts before returning | `pg/freshness.rs:64–68,134–182` |

Two scope identities, five possible persisted observations, three report modes
(all, unobserved only, no match), page limits 1 and 2, and one optional pending
queue/lease count. An omitted scope can outrank a newer displayed timestamp
because it ranks by the greater of its observation timestamp and omitting
sweep's start, while its display timestamp remains the original value. Equal
ranking timestamps use the symbolic ascending sweep identities in place of
C-collated sweep IDs. Last-complete time scans the entire same-snapshot
history; display age is clamped to zero for a future timestamp. The visible
report's history and pending-work counts use the same captured view, even when
both underlying relations can change before the second read.

The five preconstructed history rows are unordered synthetic snapshots,
not a proof of write-side ordering, retirement semantics, or the generation
of omitted rows. Remaining outcome values, key decoding, text search,
collation, counts overflow, query/transaction errors, SQL runtime,
and cancellation or driver cleanup are outside this bounded model.
No PostgreSQL or Rust execution/refinement is claimed.

Official TLC 1.8.0 (`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`):
run `java -jar tla2tools.jar -workers 1 -config CONFIG ScopeCoverage.tla`.

| Config suffix | Result |
| --- | --- |
| ok | 17,592 generated, 6,366 distinct; no errors |
| raw | expected LatestAndPersistentAge violation, 253 distinct |
| totals | expected SummaryIndependence violation, 30 distinct |
| new_snapshot | expected SameSnapshot violation, 585 distinct |
| omitted | expected failure of negated omitted-row witness, 371 distinct |
| empty | expected failure of negated empty-filter witness, 154 distinct |
