# Incremental projection: one resource's graph replacement and receipt

Source pin: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This is the **present-resource, non-deletion, non-rebuild** path for one outbox revision. It fills the tag/edge and intermediate-publication gap explicitly excluded by `projection_outbox/README.md`. It is not a duplicate of the full-rebuild page-budget model or the graph ownership fence work.

| Model action | Source mapping |
| --- | --- |
| Start / Node | `crates/engine/src/inventory/projection/runner.rs:178–187,192–207`: use the resource key, open a read snapshot, find the resource, upsert graph node. `crates/engine/src/inventory/postgres/projection_read.rs:17–25`: materialize the repeatable-read snapshot on opening. |
| ClearTags / AddTag | `runner.rs:208–209`, `runner/tags.rs:6–34` and `runner/tag_pages.rs:5–24`: clear old tags and consume upserts page/row by page/row, propagating errors. `crates/graph-store/src/falkor.rs:186–191`: these are separate graph requests, including a bounded paged clear. |
| ClearEdges / AddEdge | `runner.rs:210,215–250` validates incident rows/provenance, chunks the stream and submits replacement. `falkor.rs:145–159,232–248`: start by clearing incident edges, then issue graph writes for the chunks in order. |
| Finish / Ack | `runner.rs:211,186–189`, `projection_read.rs:65–67`, `crates/engine/src/inventory/postgres/outbox.rs:98–117`: finish the read snapshot before attempting the separate revision-matched receipt. |
| Fail / restart | The awaits above can return errors; `runner.rs:144–169` reports offline or returns the error. Before a receipt that commits, it is possible to leave one partial graph with the row retained. A subsequent delivery of that row starts at the node again, not with a saved graph cursor. |

Production blobs: runner `8e3022813f0fb00a3c1c17d5ec0fa84ecdbbf7c1`; tag runner `77f59d65125d1be90fd67649cb373f6ec1898d82`; page iterator `259bd4b39e4ad2eb834be5cb03e45a4091261307`; Falkor adapter `4266db5509626d561ecc41819a671f917ce8caeb`; snapshot `6fbb5322d91f86f5e274adce51e65d859e023ce6`; outbox `ed1899cf420bc4900ea52e4db07acacd08882ba7`.

Two starts, one stable resource, one fixed SQL query snapshot's logical contents, two abstract tag operations and edge chunks. A stable destination and owner, available edge endpoints, valid decoded rows, and intended effects from successful graph requests are assumptions. Fail models a stop between operations or a failed operation that does not take effect; effect-with-lost-response, alternate revisions/snapshots, fixed page bounds, partial clears, other resource writes, and deletion are outside this slice. No fairness/guaranteed convergence, production incident, graph-reader consistency, runtime validation or Verus refinement claim. In particular, the separate graph mutations are not an atomic write; the receipt means the ordered steps completed for the modeled stable key, not that graph reads during delivery cannot see partial results.

TLC 1.8.0, one worker:

| Configuration | Result | Distinct states |
| --- | --- | ---: |
| Good | PASS: type and complete/finished-before-ack invariants | 82 |
| EarlyAck | Expected violation of `AckNeedsComplete` with deliberate premature receipt | 39 |
| Partial | Expected reachability: new node, one new tag and old edge after failure, no receipt | 14 |
| Retry | Expected reachability: after that partial graph, a new attempt replaces all content and acknowledges | 81 |
| FailedFinish | Expected reachability: graph replacement complete but SQL snapshot finish not observed and no receipt | 39 |
