---- MODULE AsOfQuery ----
EXTENDS Naturals, FiniteSets, Integers

CONSTANT ModelCase
Cases == {"happy", "failure", "edge", "recovery", "partial", "uncovered", "filtered-empty"}
Ids == {1, 2}
Offsets == {0, 1}
LocalTimes == 0..3
Rows == {"asset"}
NoSelected == [kind |-> "none", tag |-> "no-selection", id |-> 0, time |-> 0, hasAsset |-> FALSE]
NoSource == <<0, 0>>
SourceValues == {NoSource, <<1, 0>>, <<1, 1>>, <<1, 2>>, <<2, 0>>, <<2, 1>>, <<2, 2>>}
CoverageUnknown == "unknown"
NoCoverage == "no-coverage"
CoverageComplete == "complete-coverage"
CoveragePartial == "partial-coverage"
CoverageUncovered == "uncovered-coverage"
CoverageStates == {CoverageComplete, CoveragePartial, CoverageUncovered}

Old == [kind |-> "revision", tag |-> "revision", id |-> 1, time |-> 1, hasAsset |-> TRUE, coverage |-> CoverageComplete, filteredEmpty |-> FALSE]
New == [kind |-> "revision", tag |-> "revision", id |-> 2, time |-> 2, hasAsset |-> FALSE, coverage |-> CoverageComplete, filteredEmpty |-> FALSE]
PartialRevision == [kind |-> "revision", tag |-> "revision", id |-> 1, time |-> 1, hasAsset |-> TRUE, coverage |-> CoveragePartial, filteredEmpty |-> FALSE]
UncoveredRevision == [kind |-> "revision", tag |-> "revision", id |-> 1, time |-> 1, hasAsset |-> TRUE, coverage |-> CoverageUncovered, filteredEmpty |-> FALSE]
FilteredEmptyRevision == [kind |-> "revision", tag |-> "revision", id |-> 1, time |-> 1, hasAsset |-> TRUE, coverage |-> CoverageComplete, filteredEmpty |-> TRUE]
TieLow == [kind |-> "revision", tag |-> "revision", id |-> 1, time |-> 1, hasAsset |-> TRUE, coverage |-> CoverageComplete, filteredEmpty |-> FALSE]
TieHigh == [kind |-> "revision", tag |-> "revision", id |-> 2, time |-> 1, hasAsset |-> FALSE, coverage |-> CoverageComplete, filteredEmpty |-> FALSE]
IsRevision(record) == record.kind = "revision" /\ record.tag = "revision"
IsNoSelection(record) == record.kind = "none" /\ record.tag = "no-selection"
History == IF ModelCase = "edge" THEN {TieLow, TieHigh} ELSE IF ModelCase = "partial" THEN {PartialRevision} ELSE IF ModelCase = "uncovered" THEN {UncoveredRevision} ELSE IF ModelCase = "filtered-empty" THEN {FilteredEmptyRevision} ELSE {Old, New}

VARIABLES phase, requestedLocal, offset, requestCount, selected, source, outcome, rows, coverage, integrity, hadUnavailable, recoveredSource, recoveredRows
vars == <<phase, requestedLocal, offset, requestCount, selected, source, outcome, rows, coverage, integrity, hadUnavailable, recoveredSource, recoveredRows>>
RequestUTC == requestedLocal - offset
Eligible(revision) == IsRevision(revision) /\ revision.time >= 1 /\ revision.time <= RequestUTC
Preferred(candidate, current) == IsRevision(candidate) /\ IsRevision(current) /\ (candidate.time > current.time \/ (candidate.time = current.time /\ candidate.id > current.id))
IsLatest(candidate) == \A other \in History : Eligible(other) => ~Preferred(other, candidate)

Init == /\ ModelCase \in Cases /\ phase = "idle" /\ requestedLocal = 0 /\ offset = 0 /\ requestCount = 0 /\ selected = NoSelected /\ source = NoSource /\ outcome = "none" /\ rows = {} /\ coverage = NoCoverage /\ integrity = [id \in Ids |-> TRUE] /\ hadUnavailable = FALSE /\ recoveredSource = NoSource /\ recoveredRows = {}
Request ==
    /\ phase \in {"idle", "unavailable", "complete", "failed", "cancelled"}
    /\ requestCount < (IF ModelCase = "recovery" THEN 3 ELSE 1)
    /\ requestCount' = requestCount + 1
    /\ requestedLocal' =
        (IF ModelCase = "happy" THEN 1
         ELSE IF ModelCase = "failure" THEN 0
         ELSE IF ModelCase = "edge" THEN 2
         ELSE IF requestCount = 0 THEN 1
         ELSE IF requestCount = 1 THEN 0
         ELSE IF requestCount = 2 THEN 1
         ELSE 2)
    /\ offset' = (IF ModelCase = "edge" THEN 1 ELSE 0)
    /\ phase' = "selecting"
    /\ selected' = NoSelected
    /\ source' = NoSource
    /\ outcome' = "none"
    /\ rows' = {}
    /\ coverage' = CoverageUnknown
    /\ UNCHANGED <<integrity, hadUnavailable, recoveredSource, recoveredRows>>
PinRevision == /\ phase = "selecting" /\ \E candidate \in History : /\ Eligible(candidate) /\ IsLatest(candidate) /\ selected' = candidate /\ phase' = "pinned" /\ source' = NoSource /\ outcome' = "none" /\ rows' = {} /\ coverage' = CoverageUnknown /\ UNCHANGED <<requestedLocal, offset, requestCount, integrity, hadUnavailable, recoveredSource, recoveredRows>>
NoRevision == /\ phase = "selecting" /\ \A candidate \in History : ~Eligible(candidate) /\ phase' = "unavailable" /\ selected' = NoSelected /\ source' = NoSource /\ outcome' = "unavailable" /\ rows' = {} /\ coverage' = NoCoverage /\ hadUnavailable' = TRUE /\ UNCHANGED <<requestedLocal, offset, requestCount, integrity, recoveredSource, recoveredRows>>
ValidateSelected == /\ phase = "pinned" /\ integrity[selected.id] /\ phase' = "validated" /\ source' = NoSource /\ outcome' = "none" /\ rows' = {} /\ UNCHANGED <<requestedLocal, offset, requestCount, selected, coverage, integrity, hadUnavailable, recoveredSource, recoveredRows>>
IntegrityFailure == /\ phase = "pinned" /\ ~integrity[selected.id] /\ phase' = "failed" /\ selected' = NoSelected /\ source' = NoSource /\ outcome' = "failure" /\ rows' = {} /\ coverage' = NoCoverage /\ UNCHANGED <<requestedLocal, offset, requestCount, integrity, hadUnavailable, recoveredSource, recoveredRows>>
PublishQuery ==
    /\ phase = "validated"
    /\ phase' = "complete"
    /\ source' = <<selected.id, selected.time>>
    /\ outcome' = "complete"
    /\ rows' = (IF (selected.hasAsset /\ ~selected.filteredEmpty) THEN Rows ELSE {})
    /\ coverage' = selected.coverage
    /\ UNCHANGED <<requestedLocal, offset, requestCount, selected, integrity,
                   hadUnavailable, recoveredSource, recoveredRows>>
RememberRecovery ==
    /\ ModelCase = "recovery"
    /\ requestCount = 3
    /\ phase = "complete"
    /\ recoveredSource' = source
    /\ recoveredRows' = rows
    /\ UNCHANGED <<phase, requestedLocal, offset, requestCount, selected, source,
                   outcome, rows, coverage, integrity, hadUnavailable>>
Terminal ==
    /\ phase \in {"unavailable", "failed", "complete", "cancelled"}
    /\ (phase = "unavailable" => hadUnavailable)
    /\ UNCHANGED <<phase, requestedLocal, offset, requestCount, selected, source,
                   outcome, rows, coverage, integrity, hadUnavailable,
                   recoveredSource, recoveredRows>>
Next == Request \/ PinRevision \/ NoRevision \/ ValidateSelected \/ IntegrityFailure \/ PublishQuery \/ RememberRecovery \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"idle", "selecting", "pinned", "validated", "unavailable", "failed", "complete", "cancelled"} /\ requestedLocal \in LocalTimes /\ offset \in Offsets /\ requestCount \in 0..4 /\ (IsRevision(selected) \/ IsNoSelection(selected)) /\ source \in SourceValues /\ outcome \in {"none", "complete", "unavailable", "failure"} /\ rows \subseteq Rows /\ coverage \in CoverageStates \cup {NoCoverage, CoverageUnknown} /\ integrity \in [Ids -> BOOLEAN] /\ hadUnavailable \in BOOLEAN /\ recoveredSource \in SourceValues /\ recoveredRows \subseteq Rows
AsOfSafety ==
    /\ (source = NoSource => rows = {})
    /\ (phase = "complete" =>
        /\ source = <<selected.id, selected.time>>
        /\ selected.kind = "revision"
        /\ selected.tag = "revision"
        /\ selected.time >= 1
        /\ selected.time <= RequestUTC
        /\ selected.coverage = coverage
        /\ coverage \in CoverageStates
        /\ (selected.hasAsset /\ ~selected.filteredEmpty => Rows \subseteq rows)
        /\ (~selected.hasAsset \/ selected.filteredEmpty => rows = {}))
    /\ (phase = "unavailable" =>
        /\ outcome = "unavailable"
        /\ source = NoSource
        /\ rows = {}
        /\ IsNoSelection(selected))
    /\ (phase = "failed" =>
        /\ outcome = "failure"
        /\ source = NoSource
        /\ rows = {}
        /\ IsNoSelection(selected))
    /\ (phase \in {"idle", "selecting", "pinned", "validated"} => source = NoSource)
    /\ (coverage = CoverageUncovered => selected.coverage = CoverageUncovered)
    /\ (coverage = CoveragePartial => selected.coverage = CoveragePartial)
    /\ (coverage = CoverageComplete => selected.coverage = CoverageComplete)
    /\ (ModelCase = "happy" /\ phase = "complete" => selected.id = 1)
    /\ (ModelCase = "failure" /\ phase = "unavailable" => outcome = "unavailable")
    /\ (ModelCase = "edge" /\ phase = "complete" => selected.id = 2)
    /\ (ModelCase = "partial" /\ phase = "complete" => coverage = CoveragePartial)
    /\ (ModelCase = "uncovered" /\ phase = "complete" => coverage = CoverageUncovered)
    /\ (ModelCase = "filtered-empty" /\ phase = "complete" => rows = {})
    /\ (ModelCase = "recovery" /\ requestCount = 3 /\ phase = "complete" =>
        (hadUnavailable /\
         ((recoveredSource = NoSource /\ recoveredRows = {})
          \/ (source = recoveredSource /\ rows = recoveredRows))))
NotReachedHappy == ModelCase = "happy" => ~(phase = "complete" /\ selected.id = 1 /\ Rows \subseteq rows)
NotReachedFailure == ModelCase = "failure" => ~(phase = "unavailable" /\ source = NoSource /\ rows = {})
NotReachedEdge == ModelCase = "edge" => ~(phase = "complete" /\ selected.id = 2)
NotReachedRecovery == ModelCase = "recovery" => ~(hadUnavailable /\ phase = "complete" /\ source = recoveredSource /\ rows = recoveredRows /\ recoveredRows = Rows)
NotReachedPartial == ModelCase = "partial" => ~(phase = "complete" /\ coverage = CoveragePartial)
NotReachedUncovered == ModelCase = "uncovered" => ~(phase = "complete" /\ coverage = CoverageUncovered)
NotReachedFilteredEmpty == ModelCase = "filtered-empty" => ~(phase = "complete" /\ rows = {} /\ coverage = CoverageComplete)
====
