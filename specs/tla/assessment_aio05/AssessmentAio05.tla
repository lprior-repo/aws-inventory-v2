---- MODULE AssessmentAio05 ----
EXTENDS Naturals

Engines == {"testdb", "postgres", "TestDB"}
EngineOk(e) == e \in {"testdb", "postgres"}

ExactVersions == {"1.2.3", "1.2.4", "17.2.0"}
PostgresShortVersions == {"1.2"}
AmbiguousVersions == {"1.x", "1.*", "1.any"}
MalformedVersions == {"", "1.02.3", "1.2.3.4", "1..2", "1.2.two"}
Versions == ExactVersions \cup PostgresShortVersions \cup AmbiguousVersions \cup MalformedVersions

VersionState(engine, v) ==
    IF v \in ExactVersions THEN "exact"
    ELSE IF v \in PostgresShortVersions THEN
        IF engine = "postgres" THEN "exact" ELSE "ambiguous"
    ELSE IF v \in AmbiguousVersions THEN "ambiguous"
    ELSE "malformed"

Kinds == {"StandardSupportEnd", "ExtendedSupportEnd", "Deprecation", "Block"}
SupportedKinds == {"StandardSupportEnd", "ExtendedSupportEnd"}
KindOk(k) == k \in SupportedKinds

Dates == {"2031-04-05", "2031-10-05", "2032-02-29", "2031-02-30", "2031-13-01", ""}
DateOk(d) == d \in {"2031-04-05", "2031-10-05", "2032-02-29"}

Sources == {"lifecycle:source-1", ""}

Rows ==
    { [engine |-> e, version |-> v, kind |-> k, date |-> d, source |-> s] :
        e \in Engines,
        v \in Versions,
        k \in Kinds,
        d \in Dates,
        s \in Sources }

NoRow == [ engine |-> "none", version |-> "none", kind |-> "none", date |-> "none", source |-> "none" ]

ErrorFor(row) ==
    CASE ~EngineOk(row.engine) -> "InvalidEngineId"
      [] VersionState(row.engine, row.version) = "ambiguous" -> "AmbiguousEngineVersion"
      [] VersionState(row.engine, row.version) = "malformed" -> "InvalidEngineVersion"
      [] ~KindOk(row.kind) -> "UnsupportedMilestoneKind"
      [] ~DateOk(row.date) -> "InvalidDate"
      [] row.source = "" -> "MissingSourceId"
      [] OTHER -> "none"

OutcomeFor(row) ==
    IF ErrorFor(row) = "none" THEN "accepted" ELSE "rejected"

VARIABLES phase, current, outcome, error, published, standard, extended, sawAccepted
vars == <<phase, current, outcome, error, published, standard, extended, sawAccepted>>

Init ==
    /\ phase = "ready"
    /\ current = NoRow
    /\ outcome = "none"
    /\ error = "none"
    /\ published = NoRow
    /\ standard = "absent"
    /\ extended = "absent"
    /\ sawAccepted = FALSE

Attempt(row) ==
    /\ phase = "ready"
    /\ current' = row
    /\ outcome' = OutcomeFor(row)
    /\ error' = ErrorFor(row)
    /\ sawAccepted' = (sawAccepted \/ (OutcomeFor(row) = "accepted"))
    /\ (IF OutcomeFor(row) = "accepted"
        THEN /\ published' = row
             /\ standard' = (IF row.kind = "StandardSupportEnd" THEN row.date ELSE "absent")
             /\ extended' = (IF row.kind = "ExtendedSupportEnd" THEN row.date ELSE "absent")
        ELSE /\ published' = NoRow
             /\ standard' = "absent"
             /\ extended' = "absent")
    /\ phase' = "ready"

Finish ==
    /\ phase = "ready"
    /\ outcome # "none"
    /\ phase' = "done"
    /\ UNCHANGED <<current, outcome, error, published, standard, extended, sawAccepted>>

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
    /\ error \in {"none", "InvalidEngineId", "AmbiguousEngineVersion", "InvalidEngineVersion", "UnsupportedMilestoneKind", "InvalidDate", "MissingSourceId"}
    /\ (published \in Rows \cup {NoRow})
    /\ standard \in {"absent"} \cup Dates
    /\ extended \in {"absent"} \cup Dates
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
          /\ standard = "absent"
          /\ extended = "absent")

NoStalePublicationAfterSuccess ==
    (sawAccepted /\ outcome = "rejected") =>
        (published = NoRow /\ standard = "absent" /\ extended = "absent")

AcceptedExactRetention ==
    (IF outcome = "accepted"
     THEN /\ current # NoRow
          /\ published = current
          /\ standard = (IF current.kind = "StandardSupportEnd" THEN current.date ELSE "absent")
          /\ extended = (IF current.kind = "ExtendedSupportEnd" THEN current.date ELSE "absent")
     ELSE TRUE)

HappyRow ==
    [engine |-> "testdb", version |-> "1.2.3", kind |-> "StandardSupportEnd", date |-> "2031-04-05", source |-> "lifecycle:source-1"]

EdgeRow ==
    [engine |-> "testdb", version |-> "1.2.3", kind |-> "ExtendedSupportEnd", date |-> "2031-10-05", source |-> "lifecycle:source-1"]

ReachedHappy ==
    (outcome = "accepted") /\ (published = HappyRow) /\ (standard = "2031-04-05") /\ (extended = "absent")

ReachedFailure ==
    (IF current = NoRow
     THEN FALSE
     ELSE (sawAccepted
           /\ outcome = "rejected"
           /\ current.engine \in {"testdb", "postgres"}
           /\ current.version = "1.x"
           /\ error = "AmbiguousEngineVersion"
           /\ published = NoRow
           /\ standard = "absent"
           /\ extended = "absent"))

ReachedEdge ==
    (outcome = "accepted") /\ (published = EdgeRow) /\ (standard = "absent") /\ (extended = "2031-10-05")

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====
