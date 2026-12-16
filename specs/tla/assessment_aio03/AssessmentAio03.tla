---- MODULE AssessmentAio03 ----
EXTENDS Naturals

Runtimes == {"python3.test", "nodejs22.x", "provided.al2", "runtime.unknown", "Python3.13", "python", ""}
SupportedRuntimes == {"python3.test", "nodejs22.x", "provided.al2"}
RuntimeOk(r) == r \in SupportedRuntimes

Kinds == {"Deprecation", "Block", "StandardSupportEnd", "ExtendedSupportEnd"}
SupportedKinds == {"Deprecation", "Block"}
KindOk(k) == k \in SupportedKinds

Dates == {"2031-04-05", "2031-10-05", "2032-02-29", "2031-02-30", "2031-13-01", ""}
DateOk(d) == d \in {"2031-04-05", "2031-10-05", "2032-02-29"}

Sources == {"lifecycle:source-1", ""}

Rows ==
    { [runtime |-> r, kind |-> k, date |-> d, source |-> s] :
        r \in Runtimes,
        k \in Kinds,
        d \in Dates,
        s \in Sources }

NoRow == [ runtime |-> "none", kind |-> "none", date |-> "none", source |-> "none" ]

ErrorFor(row) ==
    CASE ~RuntimeOk(row.runtime) -> "UnsupportedRuntime"
      [] ~KindOk(row.kind) -> "UnsupportedMilestoneKind"
      [] ~DateOk(row.date) -> "InvalidDate"
      [] row.source = "" -> "MissingSourceId"
      [] OTHER -> "none"

OutcomeFor(row) ==
    IF ErrorFor(row) = "none" THEN "accepted" ELSE "rejected"

VARIABLES phase, current, outcome, error, published, deprecation, block, sawAccepted
vars == <<phase, current, outcome, error, published, deprecation, block, sawAccepted>>

Init ==
    /\ phase = "ready"
    /\ current = NoRow
    /\ outcome = "none"
    /\ error = "none"
    /\ published = NoRow
    /\ deprecation = "absent"
    /\ block = "absent"
    /\ sawAccepted = FALSE

Attempt(row) ==
    /\ phase = "ready"
    /\ current' = row
    /\ outcome' = OutcomeFor(row)
    /\ error' = ErrorFor(row)
    /\ sawAccepted' = (sawAccepted \/ (OutcomeFor(row) = "accepted"))
    /\ (IF OutcomeFor(row) = "accepted"
        THEN /\ published' = row
             /\ deprecation' = (IF row.kind = "Deprecation" THEN row.date ELSE "absent")
             /\ block' = (IF row.kind = "Block" THEN row.date ELSE "absent")
        ELSE /\ published' = NoRow
             /\ deprecation' = "absent"
             /\ block' = "absent")
    /\ phase' = "ready"

Finish ==
    /\ phase = "ready"
    /\ outcome # "none"
    /\ phase' = "done"
    /\ UNCHANGED <<current, outcome, error, published, deprecation, block, sawAccepted>>

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next ==
    \/ \E row \in Rows : Attempt(row)
    \/ Finish
    \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ (current \in Rows \cup {NoRow})
    /\ outcome \in {"none", "accepted", "rejected"}
    /\ error \in {"none", "UnsupportedRuntime", "UnsupportedMilestoneKind", "InvalidDate", "MissingSourceId"}
    /\ (published \in Rows \cup {NoRow})
    /\ deprecation \in {"absent"} \cup Dates
    /\ block \in {"absent"} \cup Dates
    /\ sawAccepted \in BOOLEAN

OutcomeMatchesInput ==
    (IF current = NoRow
     THEN /\ outcome = "none"
          /\ error = "none"
     ELSE /\ outcome = OutcomeFor(current)
          /\ error = ErrorFor(current))

NoStalePublication ==
    (IF outcome = "accepted"
     THEN published # NoRow /\ current # NoRow
     ELSE /\ published = NoRow
          /\ deprecation = "absent"
          /\ block = "absent")

NoStalePublicationAfterSuccess ==
    (sawAccepted /\ outcome = "rejected") =>
        (published = NoRow /\ deprecation = "absent" /\ block = "absent")

AcceptedExactRetention ==
    (IF outcome = "accepted"
     THEN /\ current # NoRow
          /\ published = current
          /\ deprecation = (IF current.kind = "Deprecation" THEN current.date ELSE "absent")
          /\ block = (IF current.kind = "Block" THEN current.date ELSE "absent")
     ELSE TRUE)

HappyRow ==
    [runtime |-> "python3.test", kind |-> "Deprecation", date |-> "2031-04-05", source |-> "lifecycle:source-1"]

EdgeRow ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation", date |-> "2031-10-05", source |-> "lifecycle:source-1"]

ReachedHappy ==
    (outcome = "accepted") /\ (published = HappyRow) /\ (deprecation = "2031-04-05") /\ (block = "absent")

ReachedFailure ==
    (IF current = NoRow
     THEN FALSE
     ELSE (sawAccepted
           /\ outcome = "rejected"
           /\ current.runtime = "runtime.unknown"
           /\ error = "UnsupportedRuntime"
           /\ published = NoRow
           /\ deprecation = "absent"
           /\ block = "absent"))

ReachedEdge ==
    (outcome = "accepted") /\ (published = EdgeRow) /\ (deprecation = "2031-10-05") /\ (block = "absent")

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====
