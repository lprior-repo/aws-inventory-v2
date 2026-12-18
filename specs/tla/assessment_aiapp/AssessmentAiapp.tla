---- MODULE AssessmentAiapp ----
EXTENDS Naturals, FiniteSets, TLC

Memberships == {"none", "catalog", "approved-map", "stack"}
CoverageStatuses == {"complete", "partial", "failed", "unobserved"}
CoverageSources == {"catalog", "mapping", "stack"}
Names == {"payments-api", "payments_api", "orders-api", "orders_api"}
Relations == {"ApplicationMember", "untrusted"}
Resources == {"111122223333/us-east-1/payments-api", "444455556666/eu-west-1/payments-api"}
Regions == {"us-east-1", "eu-west-1"}
VARIABLES priorAccepted, priorAdverse, evidence, relation, catalogCoverage, mappingCoverage,
  stackCoverage, serviceNames, applications, decision, members, regions
vars == <<priorAccepted, priorAdverse, evidence, relation, catalogCoverage, mappingCoverage,
  stackCoverage, serviceNames, applications, decision, members, regions>>

Init ==
  /\ priorAccepted = FALSE
  /\ priorAdverse = FALSE
  /\ evidence = "none"
  /\ relation = "untrusted"
  /\ catalogCoverage = "complete"
  /\ mappingCoverage = "complete"
  /\ stackCoverage = "complete"
  /\ serviceNames = <<"orders-api", "orders_api">>
  /\ applications = 0
  /\ members = {}
  /\ regions = {}
  /\ decision = "pending"

ObserveEvidence(e) ==
  /\ decision = "pending"
  /\ e \in Memberships
  /\ evidence' = e
  /\ UNCHANGED <<priorAccepted, priorAdverse, relation, catalogCoverage, mappingCoverage,
      stackCoverage, serviceNames, applications, decision, members, regions>>

ObserveCoverage(source, status) ==
  /\ decision = "pending"
  /\ source \in CoverageSources
  /\ status \in CoverageStatuses
  /\ IF source = "catalog" THEN catalogCoverage' = status ELSE catalogCoverage' = catalogCoverage
  /\ IF source = "mapping" THEN mappingCoverage' = status ELSE mappingCoverage' = mappingCoverage
  /\ IF source = "stack" THEN stackCoverage' = status ELSE stackCoverage' = stackCoverage
  /\ UNCHANGED <<priorAccepted, priorAdverse, evidence, relation, serviceNames,
      applications, decision, members, regions>>

ObserveRelation(r) ==
  /\ decision = "pending"
  /\ r \in Relations
  /\ relation' = r
  /\ UNCHANGED <<priorAccepted, priorAdverse, evidence, catalogCoverage, mappingCoverage,
      stackCoverage, serviceNames, applications, decision, members, regions>>

ObserveSimilarNames(index, name) ==
  /\ decision = "pending"
  /\ index \in 1..2
  /\ name \in Names
  /\ serviceNames' = [serviceNames EXCEPT ![index] = name]
  /\ UNCHANGED <<priorAccepted, priorAdverse, evidence, relation, catalogCoverage,
      mappingCoverage, stackCoverage, applications, decision, members, regions>>

ObserveApplicationCount(count) ==
  /\ decision = "pending"
  /\ count \in 0..3
  /\ applications' = count
  /\ UNCHANGED <<priorAccepted, priorAdverse, evidence, relation, catalogCoverage,
      mappingCoverage, stackCoverage, serviceNames, decision, members, regions>>

ObserveMembers(found) ==
  /\ decision = "pending"
  /\ found \subseteq Resources
  /\ members' = found
  /\ UNCHANGED <<priorAccepted, priorAdverse, evidence, relation, catalogCoverage,
      mappingCoverage, stackCoverage, serviceNames, applications, decision, regions>>

ObserveRegions(found) ==
  /\ decision = "pending"
  /\ found \subseteq Regions
  /\ regions' = found
  /\ UNCHANGED <<priorAccepted, priorAdverse, evidence, relation, catalogCoverage,
      mappingCoverage,
      stackCoverage, serviceNames, applications, decision, members>>

SelectedRank == CASE evidence = "approved-map" -> 3
  [] evidence = "stack" -> 4
  [] evidence = "catalog" -> 5
  [] OTHER -> 255

IncompleteAtOrAboveSelected ==
  \/ (mappingCoverage # "complete" /\ 3 <= SelectedRank)
  \/ (stackCoverage # "complete" /\ 4 <= SelectedRank)
  \/ (catalogCoverage # "complete" /\ 5 <= SelectedRank)
AnyCoverageGap == catalogCoverage # "complete" \/ mappingCoverage # "complete" \/ stackCoverage # "complete"

BeginNext ==
  /\ priorAccepted
  /\ decision \in {"grouped", "unknown", "unmatched", "rejected-bound"}
  /\ decision' = "pending"
  /\ evidence' = "none"
  /\ relation' = "untrusted"
  /\ catalogCoverage' = "complete"
  /\ mappingCoverage' = "complete"
  /\ stackCoverage' = "complete"
  /\ serviceNames' = <<"orders-api", "orders_api">>
  /\ applications' = 0
  /\ members' = {}
  /\ regions' = {}
  /\ UNCHANGED <<priorAccepted, priorAdverse>>

ResolvedDecision ==
  IF applications > 2 THEN "rejected-bound"
  ELSE IF evidence # "none" /\ applications > 0 /\ members # {}
      /\ (evidence # "stack" \/ relation = "ApplicationMember")
      /\ ~IncompleteAtOrAboveSelected THEN "grouped"
  ELSE IF IncompleteAtOrAboveSelected /\ evidence # "none" THEN "unknown"
  ELSE IF AnyCoverageGap /\ evidence = "none" THEN "unknown"
  ELSE "unmatched"


Resolve ==
  /\ decision = "pending"
  /\ decision' = ResolvedDecision
  /\ priorAdverse' = (priorAdverse \/ (priorAccepted /\ applications <= 2 /\ ResolvedDecision = "unknown"))
  /\ IF ResolvedDecision = "grouped"
      THEN priorAccepted' = TRUE
      ELSE priorAccepted' = priorAccepted
  /\ UNCHANGED <<evidence, relation, catalogCoverage, mappingCoverage, stackCoverage,
      serviceNames, applications, members, regions>>

Next == BeginNext \/ Resolve
    \/ (\E e \in Memberships : ObserveEvidence(e))
    \/ (\E source \in CoverageSources, status \in CoverageStatuses : ObserveCoverage(source, status))
    \/ (\E r \in Relations : ObserveRelation(r))
    \/ (\E index \in 1..2, name \in Names : ObserveSimilarNames(index, name))
    \/ (\E count \in 0..3 : ObserveApplicationCount(count))
    \/ (\E found \in SUBSET Resources : ObserveMembers(found))
    \/ (\E found \in SUBSET Regions : ObserveRegions(found))
    \/ (decision # "pending" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ priorAccepted \in BOOLEAN
  /\ priorAdverse \in BOOLEAN
  /\ evidence \in Memberships
  /\ relation \in Relations
  /\ catalogCoverage \in CoverageStatuses
  /\ mappingCoverage \in CoverageStatuses
  /\ stackCoverage \in CoverageStatuses
  /\ serviceNames \in [1..2 -> Names]
  /\ applications \in 0..3
  /\ members \subseteq Resources
  /\ regions \subseteq Regions
  /\ decision \in {"pending", "grouped", "unknown", "unmatched", "rejected-bound"}

Grounded == decision = "grouped" =>
  /\ evidence \in {"catalog", "approved-map", "stack"}
  /\ applications \in 1..2
  /\ members # {}
Bounded == decision = "rejected-bound" => applications > 2
NoNameMerge == serviceNames \in [1..2 -> Names] /\ evidence = "none" => decision # "grouped"
CoverageConsistent == decision = "grouped" => ~IncompleteAtOrAboveSelected
ReachedHappy == priorAccepted /\ decision = "grouped" /\ evidence = "catalog"
  /\ serviceNames = <<"payments-api", "payments-api">>
  /\ applications = 1 /\ members = Resources /\ regions = Regions
ReachedAdverse == priorAccepted /\ priorAdverse /\ decision = "unknown"
  /\ mappingCoverage = "partial" /\ evidence = "catalog"
  /\ serviceNames = <<"orders-api", "orders_api">>
  /\ members = {} /\ regions = {}
  /\ priorAccepted /\ catalogCoverage = "complete" /\ stackCoverage = "complete"
ReachedEdge == evidence = "stack" /\ relation = "ApplicationMember" /\ decision = "grouped"
  /\ applications = 2 /\ members = {"111122223333/us-east-1/payments-api"}
  /\ regions = {"us-east-1"}
ReachedRecovery == priorAccepted /\ priorAdverse /\ evidence = "catalog" /\ decision = "grouped"
  /\ mappingCoverage = "complete" /\ serviceNames = <<"payments-api", "payments-api">>
  /\ applications = 1 /\ members = Resources /\ regions = Regions
ReachedPartialEvidenceUnknown == priorAccepted /\ decision = "unknown"
  /\ evidence = "catalog" /\ mappingCoverage = "partial" /\ members = {}
ReachedLowerPrecedenceEvidenceSelected == priorAccepted /\ decision = "grouped"
  /\ evidence = "approved-map" /\ mappingCoverage = "complete"
  /\ stackCoverage = "partial" /\ catalogCoverage = "unobserved"
  /\ applications = 1 /\ members # {}
ReachedCompleteEvidenceSelected == priorAccepted /\ decision = "grouped"
  /\ evidence = "catalog" /\ mappingCoverage = "complete"
  /\ stackCoverage = "complete" /\ catalogCoverage = "complete"
  /\ applications = 1 /\ members # {}
ReachedFailedCatalogUnknown == priorAccepted /\ decision = "unknown"
  /\ evidence = "catalog" /\ catalogCoverage = "failed" /\ members = {}
ReachedUnobservedStackUnknown == priorAccepted /\ decision = "unknown"
  /\ evidence = "catalog" /\ stackCoverage = "unobserved" /\ members = {}
ReachedUnobservedCatalogUnknown == priorAccepted /\ decision = "unknown"
  /\ evidence = "catalog" /\ catalogCoverage = "unobserved" /\ members = {}
ReachedMissingEvidenceUnknown == priorAccepted /\ decision = "unknown"
  /\ evidence = "none" /\ AnyCoverageGap /\ members = {}
NotReachedHappy == ~ReachedHappy
NotReachedLowerPrecedenceEvidenceSelected == ~ReachedLowerPrecedenceEvidenceSelected
NotReachedCompleteEvidenceSelected == ~ReachedCompleteEvidenceSelected
NotReachedAdverse == ~ReachedAdverse
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
NotReachedPartialEvidenceUnknown == ~ReachedPartialEvidenceUnknown
NotReachedFailedCatalogUnknown == ~ReachedFailedCatalogUnknown
NotReachedUnobservedStackUnknown == ~ReachedUnobservedStackUnknown
NotReachedUnobservedCatalogUnknown == ~ReachedUnobservedCatalogUnknown
NotReachedMissingEvidenceUnknown == ~ReachedMissingEvidenceUnknown
====
