# PostgreSQL projection outbox capacity and sentinel revision

Source pin: main `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`.
The production queue cap is 100,000 (`crates/engine/src/inventory.rs:63`).
This bounded companion models the overflow branch omitted from
[ProjectionOutbox](../projection_outbox/README.md), not its delivery protocol.

| Model action or predicate | Production anchor and correspondence |
| --- | --- |
| `Stage` | `crates/engine/src/inventory/postgres/outbox.rs:21–43`: a duplicate keeps the latest deletion flag; a new key when already at the cap clears the local map and records sticky full rebuild. After promotion, further enqueues are ignored by the local outbox accumulator. |
| `Commit` | `outbox.rs:10–11,45–65,128–141`: under the transaction-owned revision fence, local promotion resets the queue. Otherwise count input keys not already present; replace with a rebuild sentinel if one is already pending or the union would exceed the cap. Otherwise update existing delta keys and insert new ones. Every successful nonempty commit while the sentinel is present assigns a fresh sentinel revision. |
| `Rollback` | `commit.rs:214–235`: resource writes and pending flush use the same transaction; explicit rollback on either lock-plan fallback leaves durable outbox state intact. Failures before COMMIT likewise cannot make the modeled writes durable. |
| `Drain`, `Ack` | `outbox.rs:69–79,98–117`: select the sentinel ahead of deltas; delete only by key and matching revision. Zero affected rows leave a newer sentinel intact. |

For current delta keys `D`, input keys `P`, and cap `C`, the SQL counts
`a = |P \\ D|`. If `a > C`, it promotes immediately. Otherwise, testing for
a row after `OFFSET C - a` means `|D| > C-a`, not `|D| >= C-a`.
Thus a duplicate at exact capacity overwrites without promoting, while a
new key beyond the cap triggers the rebuild. The existing-sentinel
branch covers the state in which ordinary deltas are absent. The model
checks the expanded arithmetic against an independent set-union oracle
and checks that an old sentinel receipt cannot remove a newer sentinel.

## TLC checks

Run under Java with the pinned official TLA+ tools v1.8.0 JAR, SHA-256
`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`:

```sh
java -XX:+UseSerialGC -Xmx192m -cp "$TLA2TOOLS" tlc2.TLC \
  -workers 1 -cleanup -config Positive.cfg OutboxCapacity.tla
```

All configurations use cap 2, three keys, at most six staging actions,
and at most three successful commits. Expected results
(first failing search counter for negative configurations):

| Configuration | Result | Distinct states |
| --- | --- | ---: |
| Positive | Capacity and exact-decision/ack checks pass | 13,488 |
| DoubleCount | Counting existing keys as additions falsely promotes | 573 |
| ExactCap | Promoting at equality falsely clears deltas | 47 |
| StaleAck | A drained old revision removes a newer sentinel | 7,057 |
| Rotate | Reachability: a newer sentinel coexists with an older receipt | 3,747 |
| Local | Reachability: local unique-key limit promotes | 44 |
| Exact | Reachability: the committed delta queue reaches capacity without promotion | 47 |

## Boundaries

The model covers transaction-local enqueue, committed delta/sentinel
shape, and exact sentinel acknowledgement. Durable resource rows are not
modeled; neither are per-key revision numbers, ordinary delta ACKs,
projection destinations, graph delivery, or the report-only rebuild
marker. It uses one symbolic pending transaction and permits sentinel
drain and ack before that transaction commits. The revision number
abstracts freshness, not PostgreSQL sequence gaps. Abort and commit are
separate atomic state transitions; concurrent SQL isolation, uncertain
commit acknowledgement, a native PostgreSQL threshold run, and Rust/Verus
refinement are not claimed.
