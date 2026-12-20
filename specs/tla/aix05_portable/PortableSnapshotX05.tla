---- MODULE PortableSnapshotX05 ----
EXTENDS FiniteSets, Naturals

\* Source map (also indexed in sources.tsv):
\* crates/assessment/src/experience/x05/decision.rs implements SameCounts,
\* failed-tag rejection, invalid-input rejection, and publication decisions.
\* crates/cmdb-ui/src/worker/portable.rs maps those decisions to snapshots.
\* crates/cmdb-ui/src/table/state.rs clears unavailable counts on fatal input.
\* crates/cmdb-ui/src/data/mod.rs and chrome.rs render "Inventory counts
\* unavailable" and hide account columns; empty input preserves the old view.
\* specs/verus/proofAix05.rs includes the production decision module directly.
\* crates/assessment/tests/aix05.rs exercises its public consumer API.
\* tests/integration/aix05_portable.rs compares the real CLI and desktop readers.
\* crates/cmdb-ui/src/app/integration_tests/interaction.rs checks rendered labels.

\* ID-specific bounded model for aws-inventory-v2-aix05. Naturals supplies the
\* integer range used by CountValues; each denominator is bounded to 0..2.
CountValues == 0..2
Counts == [
    deployed: CountValues,
    excluded: CountValues,
    unclassified: CountValues,
    unreadable: CountValues
]
ZeroCounts == [deployed |-> 0, excluded |-> 0, unclassified |-> 0, unreadable |-> 0]
TagStates == {"verified", "incomplete", "unobserved", "failed-visible"}
Phases == {"start", "replaced", "tag-rejected", "mismatch-rejected", "empty-rejected"}
Views == {"old-success", "new-success", "cleared"}
NumericSummaries == {"verified", "unavailable"}

VARIABLES phase, cli, desktop, tags, current, view, numeric_summary
vars == <<phase, cli, desktop, tags, current, view, numeric_summary>>

SameCounts ==
    /\ cli.deployed = desktop.deployed
    /\ cli.excluded = desktop.excluded
    /\ cli.unclassified = desktop.unclassified
    /\ cli.unreadable = desktop.unreadable

Init ==
    /\ phase = "start"
    /\ cli = ZeroCounts
    /\ desktop = ZeroCounts
    /\ tags = "unobserved"
    /\ current = "old"
    /\ view = "old-success"
    /\ numeric_summary = "verified"

\* Runtime refinement: a completely read native v2 input reaches the real
\* PortableDeployment::new publication decision only when actual consumer
\* counts agree and failed_tag_read_visible is false.
PublishValid ==
    /\ phase = "start"
    /\ \E c \in Counts, t \in (TagStates \ {"failed-visible"}):
        /\ cli' = c
        /\ desktop' = c
        /\ tags' = t
    /\ phase' = "replaced"
    /\ current' = "new"
    /\ view' = "new-success"
    /\ numeric_summary' = "verified"

\* The adverse input immediately follows a valid publication. The previous
\* current generation remains identifiable, but its successful view is cleared.
RejectFailedTags ==
    /\ phase = "replaced"
    /\ tags # "failed-visible"
    /\ tags' = "failed-visible"
    /\ phase' = "tag-rejected"
    /\ view' = "cleared"
    /\ numeric_summary' = "unavailable"
    /\ UNCHANGED <<cli, desktop, current>>

RejectCountMismatch ==
    /\ phase = "replaced"
    /\ \E d \in Counts:
        /\ d # cli
        /\ desktop' = d
    /\ phase' = "mismatch-rejected"
    /\ view' = "cleared"
    /\ numeric_summary' = "unavailable"
    /\ UNCHANGED <<cli, tags, current>>

\* Empty input is invalid, not an empty successful inventory. It leaves the
\* current view, numeric summary, selection denominators, and generation intact.
RejectEmpty ==
    /\ phase = "replaced"
    /\ phase' = "empty-rejected"
    /\ UNCHANGED <<cli, desktop, tags, current, view, numeric_summary>>

Stutter ==
    /\ phase \in {"replaced", "tag-rejected", "mismatch-rejected", "empty-rejected"}
    /\ UNCHANGED vars

Next == PublishValid \/ RejectFailedTags \/ RejectCountMismatch \/ RejectEmpty \/ Stutter

\* Safety-only specification: no fairness or liveness claim is made.
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ cli \in Counts
    /\ desktop \in Counts
    /\ tags \in TagStates
    /\ current \in {"old", "new"}
    /\ view \in Views
    /\ numeric_summary \in NumericSummaries

ValidReplacement ==
    phase = "replaced" =>
        /\ SameCounts
        /\ tags # "failed-visible"
        /\ current = "new"
        /\ view = "new-success"
        /\ numeric_summary = "verified"

FailedTagRejected ==
    phase = "tag-rejected" =>
        /\ tags = "failed-visible"
        /\ view = "cleared"
        /\ numeric_summary = "unavailable"
        /\ current = "new"

MismatchRejected ==
    phase = "mismatch-rejected" =>
        /\ cli # desktop
        /\ view = "cleared"
        /\ numeric_summary = "unavailable"

EmptyRejectedPreservesView ==
    phase = "empty-rejected" =>
        /\ SameCounts
        /\ current = "new"
        /\ view = "new-success"
        /\ numeric_summary = "verified"

NoPartialPublication ==
    phase \in {"tag-rejected", "mismatch-rejected"} =>
        /\ view = "cleared"
        /\ numeric_summary = "unavailable"

NumericSummaryAvailability ==
    phase \in {"tag-rejected", "mismatch-rejected"} =>
        numeric_summary = "unavailable"

ReachedHappy ==
    phase = "replaced" /\ SameCounts /\ current = "new" /\ numeric_summary = "verified"
ReachedFailure ==
    phase = "tag-rejected" /\ tags = "failed-visible" /\ view = "cleared" /\
        numeric_summary = "unavailable" /\ current = "new"
ReachedEdge ==
    phase = "empty-rejected" /\ view = "new-success" /\ current = "new" /\
        numeric_summary = "verified"
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
