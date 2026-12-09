# Backlog #36: NativeSnapshot ownership and cursor binding

Source pinned at 7294d32f4685577e08d9d2655b8878f3f43467ed. Model is a finite, independent slice with 12 initial identities. Each trace models a single handle and symbolic incoming cursor, with two snapshot identities plus the distinct Live mode, two query fingerprints and two contracts.

| Boundary | Source under crates/inventory-read/src/ |
| --- | --- |
| Create owned Option transaction + deadline | native.rs:53–57,80–95; pg.rs:85–103 |
| Pre-take layout/filter/size/replay validation and filter miss | native.rs:149–153,168–174,201–209; reader.rs:211–215; cursor.rs:57–73,83–108 |
| Token already cancelled (biased select), or drops an in-flight native future | error.rs:68–85; reader.rs:186–199,216–220 |
| Take for page/detail/details; success restores; nested errors return before restore | native.rs:143–183,194–226 |
| Reader encodes the next cursor after native page has already restored | reader.rs:216–230; cursor.rs:32–54 |
| Consuming finish, deadline, and SQL commit | reader.rs:198–200; native.rs:186–192; pg/snapshot.rs:15–18 |
| Live uses None nonce and an independent transaction each page; Snapshot pins UUID and query | reader.rs:117–143,170–184; cursor.rs:57–73 |
| Contract hashes host/port, database name/OID, collation metadata and catalog digest | cursor.rs:125–147 |

## Checked behavior

- Transaction ownership moves from the caller's Option to the in-flight frame and is never duplicated. Successful native read restores it before wrapper encoding.
- Cancellation before take and rejected input preserve previously held ownership. Cancellation after take drops the in-flight future and leaves the handle exhausted. An ordinary backend error after take also exhausts the handle: the inner error in double-question-mark returns before assignment. Deadline timeout at the await similarly exhausts it, while elapsed wall time alone can leave the transaction latent until the next take or drop.
- A wrapper cursor-encoding error after native success does not poison ownership. A subsequent *valid* read on exhausted state reports SnapshotExpired; preflight errors and outside-filter detail can short-circuit before this.
- A consuming finish cannot be tried again via the same Rust value, even if cancelled before the inner future runs or while commit is pending. Terminal caller state does not prove a commit outcome or synchronous rollback.
- No accepted cursor with wrong query, contract, live/snapshot context, different snapshot identity or outside-filter key. Live compatibility across distinct queries/commits means only that the checked tuple matches; it is not a repeatable-read claim across pages. Cursor integrity/checksum parsing is abstracted; no implication of authentication or authorization beyond the modeled filter check.

## Evidence

Pinned TLC ee917f6:
- NativeSnapshot.cfg: 44,712 generated, 2,220 distinct, zero errors; checks ownership, binding, lifetime, and action properties.
- NativeSnapshot_ignore_nonce.cfg: cross-context cursor acceptance violates CursorBinding at 19 distinct.
- NativeSnapshot_reinsert_error.cfg: returning an ordinary post-take error with restored ownership violates source-fidelity invariant PostTakeErrorExhausts at 155 distinct.

Re-run with java -jar tla2tools.jar -workers 1 -config CONFIG NativeSnapshot.tla. No database, cancellation-timing harness, AWS, or native build run. Time is symbolic; completion at the deadline is nondeterministic. Does not assert driver cancellation completion, PostgreSQL cleanup timing, serialization correctness, cryptographic guarantees, frame/pool resource release timing or full-crate parity.

## Separate live-page receipt boundary

`LivePageDelivery` checks one public `Reader::live_page` call. The native ownership model above does not prove when an encoded page becomes a public result. `reader.rs:117–127` opens an internal snapshot, builds the page and next cursor (`reader.rs:211–230`), then awaits the consuming `native.rs:186–192` finish before returning `Ok(result)`. The biased cancellation branch in `error.rs:74–85` can withhold the page before or during finish; that does not tell the caller the database transaction outcome.

The positive configuration passed TLC (8 distinct states). `LivePageDelivery_early.cfg` reports the expected `ReceiptRequiresFinish` violation for exposing the page at encode; `LivePageDelivery_reach.cfg` intentionally negates reachability and confirms the finished success path. This finite abstraction does not prove timeout bounds, release behavior, or stable data across separate calls. Cursor compatibility remains in NativeSnapshot. No Rust behavior changed.
