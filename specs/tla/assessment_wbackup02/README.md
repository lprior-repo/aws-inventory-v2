# AssessmentWbackup02 — Backup hygiene assessment workflow

The finite TLA+ model follows the two recovery-point checks through sequential
classification and finding publication. Evidence is bounded to explicit
positive, near-miss, missing-signal, protected, and incomplete-coverage cases.

- `AssessmentWbackup02.tla` models expiry at 31 days and redundant copies only
  for the same recovery-point identity in a different region.
- The model carries no pricing: every result is `hygiene-only` with savings
  absent. `UnpricedDesignHoldsByConstruction` records that modelling choice; it
  is a design constant, not a pricing or overflow proof.
- Publication is not a separate state in the model. `ScopeCannotPublish` and
  `ProjectionIdentityContract` check the classifier output that intake gates
  on; intake sequencing, retirement and deduplication are covered by tests.
- `happy`, `edge`, `failure`, and `recovery` configurations each have a safety
  config and a `NotReached*` witness config. The edge scenario includes unknown
  copy protection so incomplete protection evidence is not silently accepted.
- `witnesses.tsv` names the expected invariant violation for each witness run.

Run the narrow model through `scripts/verify-tla.sh specs/tla/assessment_wbackup02`
with the repository's required TLA+ runtime. These are proposed validation
commands only; the model has not been run in this worktree.
