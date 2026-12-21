# assessment_aiwbackup06 — temporary migration backup / expired AMI archive

Source: `crates/assessment/src/waste/wbackup06.rs`. This bounded TLA+ transition
model covers the pure classification and its savings-publication boundary.

## Policy evidence

- `wbackup06.temporary_migration_backup`: EC2 EBS snapshot, migration purpose
  and completed migration explicitly evidenced, at least 30 days old, observed
  for 30 days. Size is in GiB and the resolved regional price is currency
  minor units per GiB-month. Exclude snapshots with live dependencies or
  incomplete/unknown migration status. Remediation: verify migration completion
  and review for deletion.
- `wbackup06.expired_ami_archive`: archived AMI and associated EBS snapshot
  size, explicit expired lifecycle signal, at least 90 days old, 30-day
  observation. Exclude live dependencies and active retention, legal hold or
  protection. Remediation: verify recovery and dependency scope before review
  for deletion.
- Hygiene flags alone never create a billing claim. Pricing requires both
  proven stored GiB and a resolved per-GiB-month rate. Missing price remains
  distinct from missing subject evidence and never creates savings.

## Bounded states and witnesses

`happy`, `failure`, and `edge` scenarios run through deterministic transition
sequences. Invariants isolate the policy IDs and age thresholds, test exact and
adjacent price thresholds, and prevent unpriced or excluded results from
claiming savings. Failure results carry a reason distinct from their outcome:
missing interval and missing scope report missing evidence, short interval
reports insufficient lookback, missing rate reports missing price, and negative
quantity/rate plus out-of-range price/quantity/cost report invalid values. The
failure sequence proves a priced result, distinct adverse reasons, and recovery
to a priced result without stale savings. `witnesses.tsv` records the expected
TLC violation status; no TLC run is claimed for this change.

Safety configs check invariants. `*.expect-violation.cfg` add the corresponding
`NotReached*` invariant to witness reachable states. See `witnesses.tsv` for
recorded expected TLC statuses (not run for this assignment).

## Consumer

`crates/assessment/tests/wbackup06_boundary.rs` passes both policy IDs through
`priced_recommendation` and the real savings CSV encoder. It checks valid rows,
missing subject/price and dependency rejections, preserves recovery-point/scope
identity for unknown outcomes, and recovers publication once evidence returns.
