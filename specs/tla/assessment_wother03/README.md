# WOTHER03 FSx/Kinesis hygiene model

`AssessmentWother03.tla` is a finite safety and reachability model for the two
actual finding IDs:

- `wother03.fsx_stale_capacity`
- `wother03.kinesis_empty_stream`

It models evidence binding, complete interval and dependency scope, required
fields, the FSx 80% free-capacity boundary, and the Kinesis empty-stream gate.
An observed Kinesis signal remains unpriced: provisioned mode has reason
`missing_price`, on-demand mode has reason `unsupported_dimension`, and the
modeled amount is always `none`. This is not a savings or deletion approval.

`Missing` is a TLC `CONSTANT` model value, not the string `"missing"` and not a
number. It represents an absent optional Rust measurement and keeps TLC
fingerprinting and comparisons type-correct.

## Production correspondence

`crates/assessment/src/waste/wother03.rs` includes
`crates/assessment/src/waste/wother03/core.rs`. The production FSx and Kinesis
classifiers call `free_capacity_at_least_eighty_percent` and
`kinesis_empty_signal` from that file. The standalone Verus artifact imports
the same file with `#[path]`; it does not contain a copied or stub decision
implementation. However, the harness imports only those helpers, not the
production classifier functions or their callers.

The TLA `Classifier` branches are an abstract policy model matching the
intended gates in production `classify_fsx` and `classify_kinesis`; TLC does not
verify either Rust classifier or the path that supplies its inputs. The model
abstracts the surrounding evidence and report types, exact CloudWatch byte
sources, price lookup, and CSV projection.
The production capture boundary requires each metric's exact fixed 30-day
interval, and publishes an `AssessmentBatch` only after preparing captures,
building the view, and binding results to the published finding ranks. A failed
batch returns no view or assessment result.
The Kinesis shard rule is the production rule: on-demand mode does not require
a positive shard count; provisioned mode does.

The Verus-only `Structural` derive on `StreamMode` connects its derived Rust
`PartialEq` with spec equality. It is active only with `inventory_verus`; the
executable enum, function signatures, and function bodies are unchanged.

## Finite bounds

The initial-state product uses two IDs, two resource kinds, two sources, three
modes, boolean binding/interval/scope flags, and these measurement domains:

- FSx free percentage: `{79, 80, Missing}`
- incoming bytes and records: `{0, 1, Missing}` each
- shards: `{0, 1, 3, Missing}`
- active consumers: `{0, 1, Missing}`
- deletion protection: `{TRUE, FALSE, Missing}`
- retention hours: `{24, 25, Missing}`

`Classify` is the single decision transition; the other transition is stuttering.
Thus the base run exhausts this finite product, not all possible `u64` values,
timestamps, evidence payloads, or AWS responses.

## TLC commands and results

Run from `specs/tla/assessment_wother03` (the commands below are shown from the
repository root for the Verus check separately):

```sh
JAVA_TOOL_OPTIONS='-Xmx1g -XX:+UseParallelGC' tlc -workers 1 -cleanup \
  -metadir /tmp/d19-wother03-base-meta \
  -config AssessmentWother03.cfg AssessmentWother03.tla
JAVA_TOOL_OPTIONS='-Xmx1g -XX:+UseParallelGC' tlc -workers 1 -cleanup \
  -metadir /tmp/d19-wother03-happy-meta \
  -config AssessmentWother03.happy.expect-violation.cfg AssessmentWother03.tla
JAVA_TOOL_OPTIONS='-Xmx1g -XX:+UseParallelGC' tlc -workers 1 -cleanup \
  -metadir /tmp/d19-wother03-failure-meta \
  -config AssessmentWother03.failure.expect-violation.cfg AssessmentWother03.tla
JAVA_TOOL_OPTIONS='-Xmx1g -XX:+UseParallelGC' tlc -workers 1 -cleanup \
  -metadir /tmp/d19-wother03-edge-meta \
  -config AssessmentWother03.edge.expect-violation.cfg AssessmentWother03.tla
JAVA_TOOL_OPTIONS='-Xmx1g -XX:+UseParallelGC' tlc -workers 1 -cleanup \
  -metadir /tmp/d19-wother03-missing-fields-meta \
  -config AssessmentWother03.missing-fields.expect-violation.cfg AssessmentWother03.tla
```

The final direct scoped runs produced:

| Config | Exit | Meaning | Generated / distinct states |
|---|---:|---|---:|
| `AssessmentWother03.cfg` | 0 | All four safety invariants held; queue empty | 1,679,616 / 1,119,744 |
| `.happy.expect-violation.cfg` | 12 | Expected `NotReachedKinesisHappy` counterexample | 1,112,549 / 1,112,549 |
| `.failure.expect-violation.cfg` | 12 | Expected `NotReachedIncompleteScope` counterexample | 1,102,249 / 1,102,249 |
| `.edge.expect-violation.cfg` | 12 | Expected `NotReachedActiveCounterexample` counterexample | 1,112,558 / 1,112,558 |

The base config checks `TypeOK`, `NoFalsePositive`,
`ObservedKinesisIsUnpriced`, and `UnpricedHasNoAmount`, with deadlock checking
enabled. Each expect-violation config intentionally adds a negated reachability
witness from `witnesses.tsv`; exit 12 is the expected reachability result, not a
safety failure, and those runs stop at the counterexample with states still on
the queue. The witness rows are reachability evidence only.

The repository-wide `scripts/verify-tla.sh` preflight also validates unrelated
area manifests. Its run was blocked by the unrelated shared
`assessment_savings/id` witness, so the direct commands above are the scoped
TLC evidence; no shared model or manifest was changed for this area.

## Standalone Verus command and scope

From the repository root:

```sh
verus --no-cheating --cfg inventory_verus \
  specs/tla/assessment_wother03/wother03_verus.rs
```

The proof harness imports only `core.rs`, not the production classifier
functions. Therefore its pure-helper witness results do not establish that
production `classify_fsx` or `classify_kinesis` call those helpers correctly.
The harness does not verify evidence adapters, pricing, report generation,
AWS behavior, or native end-to-end tests. No Kani evidence is claimed.

The assigned source scan found no `assume`, `admit`, `external_body`,
`assume_specification`, axiom, or `cfg(verus_only)` trust escape. The remaining
`cfg_attr` annotations are verification specifications/attributes or existing
native error derives, not runtime verification forks.
