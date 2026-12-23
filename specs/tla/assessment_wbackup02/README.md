# AssessmentWbackup02 — Backup hygiene assessment workflow

The finite TLA+ model follows the two recovery-point checks through sequential
classification and finding publication. Evidence is bounded to explicit
positive, near-miss, missing-signal, protected, and incomplete-coverage cases.

- `AssessmentWbackup02.tla` models expiry at 31 days and redundant copies only
  for the same recovery-point identity in a different region.
- The model represents economics as `hygiene-only` and savings as absent for
  every result; a finding may be published, but it does not assert savings.
- `happy`, `edge`, `failure`, and `recovery` configurations each have a safety
  config and a `NotReached*` witness config. The edge scenario includes unknown
  copy protection so incomplete protection evidence is not silently accepted.
- `witnesses.tsv` names the expected invariant violation for each witness run.

Run the narrow model through `scripts/verify-tla.sh specs/tla/assessment_wbackup02`
with the repository's required TLA+ runtime. These are proposed validation
commands only; the model has not been run in this worktree.
