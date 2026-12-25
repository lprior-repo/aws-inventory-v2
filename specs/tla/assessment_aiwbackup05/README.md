assessment_aiwbackup05 — Backup vault-lock cleanup exclusion and orphaned cluster snapshot

Source: `crates/assessment/src/waste/wbackup05.rs` (pure core: `classify`,
`classify_threshold`, `assess`, `priced_component`).

States

Two-phase caller loop (`ready` -> `done`) mirroring the single public consumer
path: `assess(evidence, threshold, lookback)` produces one finding per
registered check ID; `priced_component` projects the priced monthly savings;
`publication` carries exactly the priced savings of the latest call.

Invariants

- `TypeOK` / `EvidenceTypes`: bounded evidence and result domains, missing
  fields modelled as sentinels never as zeros.
- `EligibilityIsolatesCheck`: each stable ID matches only its own eligible
  subject; the other ID on the same evidence is not-eligible and can never be
  priced on the same record. Active cluster ownership is not-matched before
  known lock, protection, or retention exclusions.
- `ThresholdEitherSide`: exact-threshold fixture (10 GiB x 10 minor units/GiB = 100) is priced;
  one GiB below (9 GiB x 10 minor units/GiB = 90) is below-threshold; priced iff cost > 0 and >= threshold.
- `NotAssessedHasNoSavings`: missing field, short lookback window, missing
  rate, or unknown observation/protection/retention/vault-lock state, trusted
  cluster-absence proof, or cluster ownership yields `not-assessed` with no
  savings — unknown, never a negative, zero, exclusion, or completed proof.
  Fixtures missing both the size or storage class and the measured charge or
  quote pin the gate order: the charge and quote outcomes come first.
- `ExclusionsNeverPriced`: an active vault lock or unexpired retention yields
  an explicit exclusion with no savings or cleanup guidance. Orphan pricing
  requires trusted absence, absent ownership, and a disabled vault lock.
- `HistoryMatchesCalls`, `ConsumerBoundaryMatchesPublic`,
  `NoUnverifiedPublication`: the consuming boundary preserves the public
  result; only priced outcomes publish; a rejected case immediately after a
  valid one leaves publication empty (no stale success).

Configs

- `*.safety.cfg` — all invariants, exhaustive over the bounded fixtures.
- `*.expect-violation.cfg` — same plus `NotReached*` witness negation for the
  happy (excluded + priced 500), failure (valid then missing-scope unknown)
  and edge (at/below threshold plus retention exclusion) witnesses.
- `witnesses.tsv` records expected TLC exit 12 for each witness config.
