# Standalone assessment HTML rendering

This bounded model checks validation before publication for a deterministic HTML renderer. It models artifact parts, not arbitrary Rust strings or browser execution; Rust tests exercise escaping and consumer behavior.

## State and transitions

- `render` chooses a selected section set and a bounded payload, then records escapedness, external-reference presence, anchor counts, action windows, controls, and document parts.
- `validate` either publishes a self-contained candidate or clears it and marks recovery pending. This is the transactional boundary corresponding to `render_standalone_html` returning `Ok` only after `external_assets_absent_in` in `crates/assessment/src/report/html.rs:152-184`.
- `retry` increments the bounded attempt counter and clears the candidate. `failed` is terminal and publishes nothing.
- `shared` and `failed` stutter. `recovery_pending` is consumed only during validation; recovered publication is marked only after a later candidate passes.

The renderer assembles the document in `write_document` (`html.rs:206-242`), emits available evidence targets in `write_evidence_targets` (`html.rs:245-280`), and verifies each selected action in `write_action_plan` (`html.rs:533-625`). The core invariants are that only validated documents are published, selected sections carry their local evidence references, all selected action rows are emitted, and the empty selection retains its explicit empty-state part. Hostile input is modeled by `HostilePayload`; `append_escaped` (`html.rs:128-149`) and `markup_significant_characters_are_escaped_and_cannot_inject_script` exercise real escaping.

## Bounds and witnesses

`Sections` has four values, attempts are 2 or 3, and actions, anchors, and windows are bounded to three; filter dimensions are four. The `near-miss` mode first proposes an incomplete controls set and must reject it before the complete retry can be shared. There are no fairness assumptions and no liveness claims. The finite model uses abstract booleans/counts for HTML parser behavior and does not prove the Rust implementation.

Run `scripts/verify-tla.sh specs/tla/assessment_air15_html/AssessmentAir15Html.cfg` with `TLC_WORKERS=1`. The base configuration exhaustively checks type and safety invariants. The `.expect-violation.cfg` configurations separately require reachability of successful publication, hostile rejection, the empty-section boundary, recovery, incomplete-controls rejection, and terminal failure; `witnesses.tsv` records expected TLC exit codes and diagnostics, not results executed in this campaign slice. These are reachability probes, not safety counterexamples.
