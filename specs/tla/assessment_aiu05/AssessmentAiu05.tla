---- MODULE AssessmentAiu05 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"shared", "adverse", "boundary", "unassigned", "conflict"}
ASSUME Scenario \in Scenarios
Status == {"empty", "assigned", "conflicting", "unavailable", "not-assigned", "na"}
VARIABLES phase, coverage, prior, published, publishedTeam, publishedGrouped, team, denominator, grouped, known, knownAttributed, inferred, inferredAttributed, conflicting, unmapped, unavailable, notAssigned
vars == <<phase, coverage, prior, published, publishedTeam, publishedGrouped, team, denominator, grouped, known, knownAttributed, inferred, inferredAttributed, conflicting, unmapped, unavailable, notAssigned>>

Init ==
  /\ phase = "ready"
  /\ coverage = "complete"
  /\ prior = "empty"
  /\ published = "empty"
  /\ publishedTeam = "none"
  /\ publishedGrouped = FALSE
  /\ team = "none"
  /\ denominator = 0
  /\ grouped = FALSE
  /\ known = 0
  /\ knownAttributed = 0
  /\ inferred = 0
  /\ inferredAttributed = 0
  /\ conflicting = 0
  /\ unmapped = 0
  /\ unavailable = 0
  /\ notAssigned = 0

ClassCount(assets, class) ==
  Cardinality({i \in 1..Len(assets): assets[i].class = class})

AttributedClassCount(assets, class) ==
  Cardinality({i \in 1..Len(assets): assets[i].class = class /\ assets[i].team = "team-blue"})

AttributedTeam(assets) ==
  IF AttributedClassCount(assets, "known") + AttributedClassCount(assets, "inferred") > 0
  THEN "team-blue"
  ELSE "none"

MixedAssets ==
  <<[class |-> "inferred", team |-> "team-blue"],
    [class |-> "conflicting", team |-> "none"],
    [class |-> "unavailable", team |-> "none"],
    [class |-> "not-assigned", team |-> "none"]>>

AcceptShared ==
  /\ Scenario \in {"shared", "adverse"}
  /\ phase = "ready"
  /\ published' = "assigned"
  /\ publishedTeam' = "team-blue"
  /\ publishedGrouped' = TRUE
  /\ team' = "team-blue"
  /\ denominator' = 1
  /\ grouped' = TRUE
  /\ inferred' = 1
  /\ inferredAttributed' = 1
  /\ phase' = "accepted"
  /\ prior' = "assigned"
  /\ UNCHANGED <<coverage, known, knownAttributed, conflicting, unmapped, unavailable, notAssigned>>

ReadConflict ==
  /\ Scenario = "conflict"
  /\ phase = "ready"
  /\ coverage' = "complete"
  /\ published' = "conflicting"
  /\ publishedTeam' = "none"
  /\ publishedGrouped' = FALSE
  /\ denominator' = 1
  /\ conflicting' = 1
  /\ phase' = "conflict"
  /\ UNCHANGED <<prior, team, grouped, known, knownAttributed, inferred, inferredAttributed, unmapped, unavailable, notAssigned>>

ReadFailedTag ==
  /\ Scenario = "adverse"
  /\ phase = "accepted"
  /\ prior = "assigned"
  /\ coverage' = "failed"
  /\ published' = "unavailable"
  /\ publishedTeam' = "none"
  /\ publishedGrouped' = FALSE
  /\ denominator' = 1
  /\ grouped' = FALSE
  /\ team' = "none"
  /\ inferred' = 0
  /\ inferredAttributed' = 0
  /\ conflicting' = 0
  /\ unavailable' = 1
  /\ phase' = "rejected"
  /\ UNCHANGED <<prior, known, knownAttributed, unmapped, notAssigned>>

ReadNotAssigned ==
  /\ Scenario = "unassigned"
  /\ phase = "ready"
  /\ coverage = "complete"
  /\ LET assets == MixedAssets
     IN /\ published' = "not-assigned"
        /\ publishedTeam' = "none"
        /\ publishedGrouped' = FALSE
        /\ team' = AttributedTeam(assets)
        /\ grouped' = (AttributedTeam(assets) # "none")
        /\ denominator' = Len(assets)
        /\ known' = ClassCount(assets, "known")
        /\ knownAttributed' = AttributedClassCount(assets, "known")
        /\ inferred' = ClassCount(assets, "inferred")
        /\ inferredAttributed' = AttributedClassCount(assets, "inferred")
        /\ conflicting' = ClassCount(assets, "conflicting")
        /\ unmapped' = ClassCount(assets, "unmapped")
        /\ unavailable' = ClassCount(assets, "unavailable")
        /\ notAssigned' = ClassCount(assets, "not-assigned")
        /\ phase' = "not-assigned"
        /\ UNCHANGED <<coverage, prior>>

RecoverTag ==
  /\ Scenario = "adverse"
  /\ phase = "rejected"
  /\ coverage = "failed"
  /\ coverage' = "complete"
  /\ published' = "assigned"
  /\ publishedTeam' = "team-blue"
  /\ publishedGrouped' = TRUE
  /\ team' = "team-blue"
  /\ denominator' = 1
  /\ grouped' = TRUE
  /\ inferred' = 1
  /\ inferredAttributed' = 1
  /\ conflicting' = 0
  /\ unavailable' = 0
  /\ notAssigned' = 0
  /\ phase' = "recovered"
  /\ prior' = "assigned"
  /\ UNCHANGED <<known, knownAttributed, unmapped>>

RepeatAccepted ==
  /\ Scenario \in {"shared", "adverse"}
  /\ phase \in {"accepted", "recovered"}
  /\ published' = "assigned"
  /\ publishedTeam' = "team-blue"
  /\ publishedGrouped' = TRUE
  /\ denominator' = 1
  /\ phase' = "repeated"
  /\ UNCHANGED <<coverage, prior, team, grouped, known, knownAttributed, inferred, inferredAttributed, conflicting, unmapped, unavailable, notAssigned>>

EmptyBoundary ==
  /\ Scenario = "boundary"
  /\ phase = "ready"
  /\ denominator' = 0
  /\ published' = "na"
  /\ publishedTeam' = "none"
  /\ publishedGrouped' = FALSE
  /\ team' = "none"
  /\ grouped' = FALSE
  /\ phase' = "boundary"
  /\ UNCHANGED <<coverage, prior, known, knownAttributed, inferred, inferredAttributed, conflicting, unmapped, unavailable, notAssigned>>

Finish ==
  /\ phase \in {"repeated", "boundary"}
  /\ UNCHANGED vars

Next == AcceptShared \/ ReadConflict \/ ReadFailedTag \/ ReadNotAssigned \/ RecoverTag \/ RepeatAccepted \/ EmptyBoundary \/ Finish
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"ready", "accepted", "conflict", "rejected", "recovered", "repeated", "not-assigned", "boundary"}
  /\ coverage \in {"complete", "failed"}
  /\ prior \in Status
  /\ published \in Status
  /\ publishedTeam \in {"none", "team-blue"}
  /\ publishedGrouped \in BOOLEAN
  /\ team \in {"none", "team-blue"}
  /\ denominator \in 0..4
  /\ grouped \in BOOLEAN
  /\ known \in 0..3
  /\ knownAttributed \in 0..3
  /\ inferred \in 0..3
  /\ inferredAttributed \in 0..3
  /\ conflicting \in 0..3
  /\ unmapped \in 0..3
  /\ unavailable \in 0..4
  /\ notAssigned \in 0..4

CoverageClassCountedOnce == denominator = known + inferred + conflicting + unmapped + unavailable + notAssigned
PerClassAttribution ==
  /\ known = knownAttributed
  /\ inferred = inferredAttributed
  /\ (known + inferred = 0 => (team = "none" /\ ~grouped))
  /\ (known + inferred > 0 => (team = "team-blue" /\ grouped))
UnassignedExempt ==
  published = "not-assigned" => (publishedTeam = "none" /\ ~publishedGrouped /\ notAssigned = 1)
PublishedOwnerHasGroup == published = "assigned" => (publishedTeam = "team-blue" /\ publishedGrouped)
FailedReadNeverClaimsUnowned == coverage = "failed" => published = "unavailable"
FailedReadClearsPriorGroup == phase = "rejected" => (published = "unavailable" /\ publishedTeam = "none" /\ ~publishedGrouped)
EmptyIsNACase == phase = "boundary" => (denominator = 0 /\ published = "na")
RepeatedSharedPreservesResult == phase = "repeated" => (published = "assigned" /\ publishedTeam = "team-blue" /\ publishedGrouped)
ConflictHasNoTeam == phase = "conflict" => (published = "conflicting" /\ publishedTeam = "none")
RecoveredEvidenceCanPublishFreshly == phase = "recovered" => (coverage = "complete" /\ published = "assigned" /\ publishedGrouped)
MixedCoverageDerived ==
  phase = "not-assigned" =>
    /\ denominator = Len(MixedAssets)
    /\ known = ClassCount(MixedAssets, "known")
    /\ knownAttributed = AttributedClassCount(MixedAssets, "known")
    /\ inferred = ClassCount(MixedAssets, "inferred")
    /\ inferredAttributed = AttributedClassCount(MixedAssets, "inferred")
    /\ conflicting = ClassCount(MixedAssets, "conflicting")
    /\ unmapped = ClassCount(MixedAssets, "unmapped")
    /\ unavailable = ClassCount(MixedAssets, "unavailable")
    /\ notAssigned = ClassCount(MixedAssets, "not-assigned")
    /\ team = AttributedTeam(MixedAssets)
    /\ grouped = (AttributedTeam(MixedAssets) # "none")
ReachedShared == Scenario = "shared" /\ phase = "repeated" /\ published = "assigned" /\ publishedTeam = "team-blue" /\ publishedGrouped /\ team = "team-blue" /\ grouped
ReachedAdverse == Scenario = "adverse" /\ phase = "rejected" /\ published = "unavailable" /\ publishedTeam = "none" /\ ~publishedGrouped /\ denominator = 1 /\ inferred = 0 /\ inferredAttributed = 0 /\ team = "none" /\ ~grouped /\ conflicting = 0 /\ unavailable = 1
ReachedNotAssigned == phase = "not-assigned" /\ denominator = 4 /\ notAssigned = 1 /\ inferred = 1 /\ inferredAttributed = 1 /\ team = "team-blue" /\ grouped /\ publishedTeam = "none" /\ ~publishedGrouped /\ conflicting = 1 /\ unavailable = 1
ReachedBoundary == phase = "boundary" /\ denominator = 0 /\ published = "na"
NotReachedShared == ~ReachedShared
NotReachedAdverse == ~ReachedAdverse

ValidThenFailedWithoutStaleSuccess ==
  phase = "rejected" =>
    /\ prior = "assigned"
    /\ published = "unavailable"
    /\ publishedTeam = "none"
    /\ ~publishedGrouped
    /\ coverage = "failed"
    /\ denominator = 1
    /\ inferred = 0
    /\ inferredAttributed = 0
    /\ conflicting = 0
    /\ unavailable = 1
    /\ team = "none"
    /\ ~grouped

RecoveryReplacesFailedPublication ==
  phase = "recovered" =>
    /\ coverage = "complete"
    /\ published = "assigned"
    /\ publishedTeam = "team-blue"
    /\ publishedGrouped
    /\ unavailable = 0
    /\ inferred = 1
NotReachedNotAssigned == ~ReachedNotAssigned
NotReachedConflict == ~(Scenario = "conflict" /\ phase = "conflict" /\ published = "conflicting" /\ publishedTeam = "none" /\ denominator = 1)
NotReachedBoundary == ~ReachedBoundary

THEOREM Spec => []TypeOK
====
