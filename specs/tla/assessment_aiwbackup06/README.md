# assessment_aiwbackup06 — temporary migration backup / expired AMI archive

Source: `crates/assessment/src/waste/wbackup06.rs`. This bounded TLA+ transition
model covers the pure classification and its savings-publication boundary.

## Policy evidence

- `wbackup06.temporary_migration_backup`: EC2 EBS snapshot, migration purpose
  and completed migration explicitly evidenced, at least 30 days old, observed
  for 30 days. Size is in GiB. There is no typed authoritative price binding,
  so savings remain unpriced. Exclude snapshots with live dependencies or
  incomplete/unknown migration status. Remediation: verify migration completion
  and review for deletion.
- `wbackup06.expired_ami_archive`: archived AMI and associated EBS snapshot size,
  explicit expired lifecycle signal, at least 90 days old, 30-day
  observation. No typed authoritative price binding exists, so savings remain
  unpriced. Exclude live dependencies and active retention, legal hold or
  protection. Remediation: verify recovery and dependency scope before review
  for deletion.
- Hygiene flags alone never create a billing claim. No Backup price-source
  binding exists; bare currency/rate numbers are not authority. Backup findings
  remain unpriced, distinctly from missing subject evidence, and never create
  savings.

## Bounded states and witnesses

`happy`, `failure`, `edge`, and `recovery` scenarios run through deterministic
transition sequences. Invariants isolate policy IDs and assert both sides of
policy age thresholds, exercise candidate quantity/rate values without
monetary-cutoff assumptions, and prevent unpriced or excluded results from
claiming savings. Failure results carry a reason distinct from their outcome:
missing interval and missing scope report missing evidence, short interval
reports insufficient lookback, missing candidate rate reports missing price,
and negative quantity/rate report invalid values; a candidate rate above 100,000
remains unpriced rather than rejected by an arbitrary cap.
Both successful-classification scenarios retain explicit missing-price results.
The recovery sequence checks missing-scope rejection and subsequent identified
unpriced results for both policies without stale savings. There is no typed
Backup price binding; neither GiB-month rates nor USD savings are inferred from
bare candidate rates or currency fields. `witnesses.tsv` records expected
model-checker statuses; no TLC run is claimed for this change.

Safety configs check invariants. `*.expect-violation.cfg` add the corresponding
`NotReached*` invariant to witness reachable states, including rejection then
recovery for both policies. See `witnesses.tsv` for expected TLC statuses (not
run for this assignment).

## Consumer

`crates/assessment/tests/wbackup06_boundary.rs` passes both policy IDs through
public `consume_savings_csv` and the share-safe savings CSV encoder. It checks
no fabricated rows without an authoritative typed price, duplicate collapse,
conflict and missing-scope rejection, and recovery after rejection without stale
publication.
