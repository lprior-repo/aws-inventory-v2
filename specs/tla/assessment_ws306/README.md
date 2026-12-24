# AssessmentWs306 — S3 duplicate replicas and temporary exports

Stable ID: `aws-inventory-v2-aiws306`. The Rust consumer is
`crates/assessment/src/waste/ws306.rs`; pure production predicates are in
`ws306/flux_core.rs` and the typed decision is in `ws306/consumer.rs`.

## Contract checks

- `s3.duplicate_replica_tier_premium`: positive duplicate GB-month for the same
  object/version in the same recovery domain, absent a required distinct DR
  region. Identity, owner, quantity, and complete inventory are required.
- `s3.temporary_export_expiry`: a matching export prefix has an expiry at least
  31 days before observation and complete owner and consumer-closure evidence.
  The family-level retention exclusion also prevents cleanup guidance while
  retention is active.

Neither signal is a billing claim. The bounded model checks classification,
sequential result isolation, and one finding per check/subject. Its
expect-violation configs are reachability witnesses, not safety checks.

The Flux and Verus witnesses call the same production scalar predicates;
behavior tests exercise the public assessment boundary.
