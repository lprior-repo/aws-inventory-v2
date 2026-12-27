---- MODULE PortableSnapshotX05 ----
EXTENDS FiniteSets, Naturals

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

RejectEmpty ==
    /\ phase = "replaced"
    /\ phase' = "empty-rejected"
    /\ UNCHANGED <<cli, desktop, tags, current, view, numeric_summary>>

Stutter ==
    /\ phase \in {"replaced", "tag-rejected", "mismatch-rejected", "empty-rejected"}
    /\ UNCHANGED vars

Next == PublishValid \/ RejectFailedTags \/ RejectCountMismatch \/ RejectEmpty \/ Stutter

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
