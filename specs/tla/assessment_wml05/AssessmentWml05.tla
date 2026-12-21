---- MODULE AssessmentWml05 ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Check, Scenario
Checks == {"component", "vector"}
Scenarios == {"happy", "adverse", "boundary"}
CheckIds == {"wml05.unused_inference_component",
             "wml05.overprovisioned_vector_capacity"}
Cases == {"ComponentGood", "VectorGood", "ComponentMissingField", "VectorMissingField",
          "ComponentShortInterval", "VectorShortInterval", "ComponentZeroInterval", "VectorZeroInterval",
          "ComponentMissingScope", "VectorMissingScope", "ComponentActive", "VectorActive",
          "ComponentProtected", "VectorProtected", "ComponentUnsupported", "VectorUnsupported",
          "DuplicateComponent", "ComponentBelow", "ComponentAbove", "ComponentMultiSubject",
          "DuplicateVector", "VectorBelow", "VectorAbove", "ComponentSameIdDistinctResources",
          "ComponentProtectedInvalidRate", "ComponentProtectedOverflow",
          "VectorProtectedInvalidRate", "VectorProtectedOverflow",
          "ComponentRetentionBoundary", "VectorRetentionBoundary",
          "ComponentRetentionBoundaryPriced", "VectorRetentionBoundaryPriced",
          "ComponentInvalidRate", "VectorInvalidRate",
          "ComponentPriceOverflow", "VectorPriceOverflow"}
Phases == {"ready", "evaluate", "batch", "consume", "complete", "done"}
Statuses == {"priced", "below", "unknown", "ineligible"}
QuoteStates == {"catalog-bound", "unsupported"}
Reasons == {"none", "BelowThreshold", "MissingObservation", "InvalidLookback",
           "InvalidBinding", "MissingRate", "InvalidRate", "ArithmeticOverflow",
           "ActiveCounterexample", "ProtectedRetention", "ProtectedInvalidRate",
           "ProtectedOverflow", "DuplicateEvidence", "WrongKind"}

ComponentId == "wml05.unused_inference_component"
VectorId == "wml05.overprovisioned_vector_capacity"
CheckIdFor(check) == IF check = "component" THEN ComponentId ELSE VectorId
ComponentThreshold == 10
VectorThreshold == 24
MinimumLookbackDays == 14
MinimumIdleDays == 30
OverprovisionCeilingPct == 20
ComponentKind == "InferenceComponent"
VectorKind == "VectorIndex"

VARIABLES phase, round, request, coreItems, items, crossItems, recommendations,
          publication, pricedTotal, multiSubjectTotal, lastSuccess, accepted, successIds, history,
          everSuccess, repeatObserved
vars == <<phase, round, request, coreItems, items, crossItems, recommendations,
          publication, pricedTotal, multiSubjectTotal, lastSuccess, accepted, successIds, history,
          everSuccess, repeatObserved>>

EvidenceRow(check, kind, subject, evidence, amount, status, reason, scope, cleanup) ==
    [check |-> check, kind |-> kind, subject |-> subject, evidence |-> evidence,
     account |-> "123456789012", region |-> "us-east-1",
     source |-> IF check = ComponentId THEN "cw://sagemaker" ELSE "cw://vectors",
     stableId |-> <<check, kind, subject>>,
     amount |-> amount, status |-> status, reason |-> reason,
     scope |-> scope, cleanup |-> cleanup,
     quote |-> IF status \in {"priced", "below"} THEN "catalog-bound" ELSE "unsupported"]

ThresholdFor(check) == IF check = ComponentId THEN ComponentThreshold ELSE VectorThreshold
KindFor(check) == IF check = ComponentId THEN ComponentKind ELSE VectorKind

RowForCase(c) ==
    CASE c = "ComponentGood" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;idle/45d;10-instance-hours", 10, "priced", "none", "current", TRUE)
      [] c = "VectorGood" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;idle/45d;24-capacity-unit-months", 24, "priced", "none", "current", TRUE)
      [] c = "ComponentMissingField" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "invocation-observation-missing", 0, "unknown", "MissingObservation", "current", FALSE)
      [] c = "VectorMissingField" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization-observation-missing", 0, "unknown", "MissingObservation", "current", FALSE)
      [] c = "ComponentShortInterval" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/13d", 0, "unknown", "InvalidLookback", "current", FALSE)
      [] c = "VectorShortInterval" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/13d", 0, "unknown", "InvalidLookback", "current", FALSE)
      [] c = "ComponentZeroInterval" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/0d", 0, "unknown", "InvalidLookback", "current", FALSE)
      [] c = "VectorZeroInterval" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/0d", 0, "unknown", "InvalidLookback", "current", FALSE)
      [] c = "ComponentMultiSubject" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;10-instance-hours", 10, "priced", "none", "current", TRUE)
      [] c = "ComponentMissingScope" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;binding-scope-missing", 10, "priced", "none", "missing", TRUE)
      [] c = "VectorMissingScope" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;binding-scope-missing", 24, "priced", "none", "missing", TRUE)
      [] c = "ComponentActive" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "invocations-positive", 0, "ineligible", "ActiveCounterexample", "current", FALSE)
      [] c = "VectorActive" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization-at-or-above-20pct", 0, "ineligible", "ActiveCounterexample", "current", FALSE)
      [] c = "ComponentProtected" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;age/29d;quote-unsupported", 0,
             "ineligible", "ProtectedRetention", "current", FALSE)
      [] c = "ComponentProtectedInvalidRate" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;age/29d;rate-invalid", 0,
             "ineligible", "ProtectedInvalidRate", "current", FALSE)
      [] c = "ComponentProtectedOverflow" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;age/29d;rate-product-overflow", 0,
             "ineligible", "ProtectedOverflow", "current", FALSE)
      [] c = "ComponentInvalidRate" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;age/45d;rate-invalid", 0,
             "unknown", "InvalidRate", "current", FALSE)
      [] c = "ComponentPriceOverflow" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;age/45d;rate-product-overflow", 0,
             "unknown", "ArithmeticOverflow", "current", FALSE)
      [] c = "ComponentRetentionBoundary" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;age/30d;catalog-quote-unsupported", 0,
             "unknown", "MissingRate", "current", FALSE)
      [] c = "ComponentRetentionBoundaryPriced" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;age/30d;10-instance-hours", 10,
             "priced", "none", "current", TRUE)
      [] c = "ComponentUnsupported" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;age/45d;catalog-quote-unsupported", 0,
             "unknown", "MissingRate", "current", FALSE)
      [] c = "VectorInvalidRate" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;age/45d;rate-invalid", 0,
             "unknown", "InvalidRate", "current", FALSE)
      [] c = "VectorPriceOverflow" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;age/45d;rate-product-overflow", 0,
             "unknown", "ArithmeticOverflow", "current", FALSE)
      [] c = "VectorRetentionBoundary" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;age/30d;catalog-quote-unsupported", 0,
             "unknown", "MissingRate", "current", FALSE)
      [] c = "VectorRetentionBoundaryPriced" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;age/30d;24-capacity-unit-months", 24,
             "priced", "none", "current", TRUE)
      [] c = "VectorUnsupported" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;age/45d;catalog-quote-unsupported", 0,
             "unknown", "MissingRate", "current", FALSE)
      [] c = "DuplicateComponent" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;10-instance-hours;duplicate", 10,
             "priced", "DuplicateEvidence", "current", FALSE)
      [] c = "ComponentBelow" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;9-instance-hours", 9, "below", "BelowThreshold", "current", FALSE)
      [] c = "ComponentAbove" -> EvidenceRow(ComponentId, ComponentKind, "ic-1",
             "zero-invocations/14d;11-instance-hours", 11, "priced", "none", "current", TRUE)
      [] c = "VectorProtected" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;age/29d;quote-unsupported", 0,
             "ineligible", "ProtectedRetention", "current", FALSE)
      [] c = "VectorProtectedInvalidRate" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;age/29d;rate-invalid", 0,
             "ineligible", "ProtectedInvalidRate", "current", FALSE)
      [] c = "VectorProtectedOverflow" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;age/29d;rate-product-overflow", 0,
             "ineligible", "ProtectedOverflow", "current", FALSE)
      [] c = "DuplicateVector" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;24-capacity-unit-months;duplicate", 24,
             "priced", "DuplicateEvidence", "current", FALSE)
      [] c = "VectorBelow" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;23-capacity-unit-months", 23, "below", "BelowThreshold", "current", FALSE)
      [] c = "VectorAbove" -> EvidenceRow(VectorId, VectorKind, "vi-1",
             "utilization/5pct/14d;25-capacity-unit-months", 25, "priced", "none", "current", TRUE)

RawCoreRows(c) ==
    IF c = "ComponentSameIdDistinctResources"
    THEN <<[RowForCase("ComponentGood") EXCEPT !.account = "123456789012",
                                             !.source = "cw://sagemaker-primary",
                                             !.stableId = "component-primary"],
           [RowForCase("ComponentGood") EXCEPT !.account = "210987654321",
                                             !.source = "cw://sagemaker-secondary",
                                             !.stableId = "component-secondary"]>>
    ELSE IF c = "DuplicateComponent" \/ c = "DuplicateVector"
    THEN <<RowForCase(c), RowForCase(c)>>
    ELSE IF c = "ComponentMultiSubject"
    THEN <<EvidenceRow(ComponentId, ComponentKind, "ic-1",
                "zero-invocations/14d;10-instance-hours", 10, "priced", "none", "current", TRUE),
          EvidenceRow(ComponentId, ComponentKind, "ic-2",
                "zero-invocations/14d;10-instance-hours", 10, "priced", "none", "current", TRUE)>>
    ELSE <<RowForCase(c)>>

SeqSet(s) == {s[i] : i \in 1..Len(s)}
Admit(row, c) ==
    IF (c = "ComponentMissingScope" \/ c = "VectorMissingScope")
       /\ row.status \in {"priced", "below"}
    THEN [row EXCEPT !.status = "unknown", !.amount = 0, !.reason = "InvalidBinding",
                    !.quote = "unsupported"]
    ELSE row
AdmittedRows(c, raw) == [i \in 1..Len(raw) |-> Admit(raw[i], c)]
SameIdentity(left, right) ==
    <<left.check, left.account, left.region, left.kind, left.subject, left.source, left.stableId>>
        = <<right.check, right.account, right.region, right.kind, right.subject, right.source,
            right.stableId>>
RECURSIVE DedupRows(_)
DedupRows(rows) ==
    IF Len(rows) = 0
    THEN <<>>
    ELSE
        LET first == Head(rows)
            rest == SelectSeq(Tail(rows), LAMBDA row : ~SameIdentity(first, row))
        IN <<first>> \o DedupRows(rest)

SavingsTotal(rs) ==
    Cardinality(UNION { {<<r, n>> : n \in 1..r.amount} : r \in rs})

OtherCheck == IF Check = "component" THEN VectorId ELSE ComponentId
OtherKind == KindFor(OtherCheck)
CrossRows(c) ==
    {EvidenceRow(OtherCheck, OtherKind, "cross-kind", "wrong-resource-kind",
                 0, "ineligible", "WrongKind", "current", FALSE)}

RoundLimit == IF Scenario = "happy" THEN 3 ELSE IF Scenario = "adverse" THEN 16 ELSE 7
CaseAt(n) ==
    IF Scenario = "happy" THEN
        IF Check = "component" THEN "ComponentUnsupported" ELSE "VectorUnsupported"
    ELSE IF Scenario = "adverse" THEN
        CASE n = 0 -> IF Check = "component" THEN "ComponentGood" ELSE "VectorGood"
          [] n = 1 -> IF Check = "component" THEN "ComponentMissingField" ELSE "VectorMissingField"
          [] n = 2 -> IF Check = "component" THEN "ComponentShortInterval" ELSE "VectorShortInterval"
          [] n = 3 -> IF Check = "component" THEN "ComponentZeroInterval" ELSE "VectorZeroInterval"
          [] n = 4 -> IF Check = "component" THEN "ComponentMissingScope" ELSE "VectorMissingScope"
          [] n = 5 -> IF Check = "component" THEN "ComponentActive" ELSE "VectorActive"
          [] n = 6 -> IF Check = "component" THEN "ComponentProtected" ELSE "VectorProtected"
          [] n = 7 -> IF Check = "component" THEN "ComponentProtectedInvalidRate" ELSE "VectorProtectedInvalidRate"
          [] n = 8 -> IF Check = "component" THEN "ComponentProtectedOverflow" ELSE "VectorProtectedOverflow"
          [] n = 9 -> IF Check = "component" THEN "ComponentRetentionBoundary" ELSE "VectorRetentionBoundary"
          [] n = 10 -> IF Check = "component" THEN "ComponentRetentionBoundaryPriced" ELSE "VectorRetentionBoundaryPriced"
          [] n = 11 -> IF Check = "component" THEN "ComponentInvalidRate" ELSE "VectorInvalidRate"
          [] n = 12 -> IF Check = "component" THEN "ComponentPriceOverflow" ELSE "VectorPriceOverflow"
          [] n = 13 -> IF Check = "component" THEN "ComponentUnsupported" ELSE "VectorUnsupported"
          [] OTHER -> IF Check = "component" THEN "ComponentUnsupported" ELSE "VectorUnsupported"
     ELSE
         CASE n = 0 -> IF Check = "component" THEN "DuplicateComponent" ELSE "DuplicateVector"
          [] n = 1 -> IF Check = "component" THEN "ComponentBelow" ELSE "VectorBelow"
          [] n = 2 -> IF Check = "component" THEN "ComponentAbove" ELSE "VectorAbove"
          [] n = 3 -> IF Check = "component" THEN "ComponentMultiSubject" ELSE "VectorAbove"
          [] n = 4 -> IF Check = "component" THEN "ComponentSameIdDistinctResources" ELSE "VectorAbove"
          [] n = 5 -> IF Check = "component" THEN "ComponentProtected" ELSE "VectorProtected"
          [] n = 6 -> IF Check = "component" THEN "ComponentRetentionBoundaryPriced" ELSE "VectorRetentionBoundaryPriced"
          [] OTHER -> IF Check = "component" THEN "ComponentProtected" ELSE "VectorProtected"

Init ==
    /\ Check \in Checks
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ round = 0
    /\ request = "ComponentGood"
    /\ coreItems = <<>>
    /\ items = <<>>
    /\ crossItems = {}
    /\ recommendations = {}
    /\ publication = {}
    /\ pricedTotal = 0
    /\ multiSubjectTotal = 0
    /\ lastSuccess = {}
    /\ accepted = {}
    /\ successIds = {}
    /\ history = {}
    /\ everSuccess = FALSE
    /\ repeatObserved = FALSE

Submit ==
    /\ phase = "ready"
    /\ round < RoundLimit
    /\ request' = CaseAt(round)
    /\ coreItems' = <<>>
    /\ items' = <<>>
    /\ crossItems' = {}
    /\ recommendations' = {}
    /\ publication' = {}
    /\ pricedTotal' = 0
    /\ phase' = "evaluate"
    /\ UNCHANGED <<round, multiSubjectTotal, lastSuccess, accepted, successIds, history,
                    everSuccess, repeatObserved>>

Evaluate ==
    /\ phase = "evaluate"
    /\ coreItems' = RawCoreRows(request)
    /\ phase' = "batch"
    /\ UNCHANGED <<round, request, items, crossItems, recommendations,
                    publication, pricedTotal, multiSubjectTotal, lastSuccess, accepted, successIds,
                    history, everSuccess, repeatObserved>>

Batch ==
    /\ phase = "batch"
    /\ items' = DedupRows(AdmittedRows(request, coreItems))
    /\ crossItems' = CrossRows(request)
    /\ phase' = "consume"
    /\ UNCHANGED <<round, request, coreItems, recommendations, publication, pricedTotal,
                    multiSubjectTotal, lastSuccess, accepted, successIds, history, everSuccess,
                    repeatObserved>>

Consume ==
    /\ phase = "consume"
    /\ recommendations' = {r \in SeqSet(items) : r.scope = "current" /\ r.status # "ineligible"}
    /\ publication' = {r \in recommendations' : r.status = "priced"}
    /\ pricedTotal' = SavingsTotal(publication')
    /\ phase' = "complete"
    /\ UNCHANGED <<round, request, coreItems, items, crossItems, lastSuccess,
                    multiSubjectTotal, accepted, successIds, history, everSuccess, repeatObserved>>

Complete ==
    /\ phase = "complete"
    /\ history' = history \cup SeqSet(items) \cup crossItems
    /\ repeatObserved' = IF (\E r \in recommendations : r \in accepted) THEN TRUE ELSE repeatObserved
    /\ accepted' = accepted \cup recommendations
    /\ successIds' = successIds \cup {r.check : r \in recommendations}
    /\ everSuccess' = IF recommendations = {} THEN everSuccess ELSE TRUE
    /\ lastSuccess' = IF recommendations = {} THEN lastSuccess ELSE recommendations
    /\ multiSubjectTotal' =
         IF request \in {"ComponentMultiSubject", "ComponentSameIdDistinctResources"}
         THEN pricedTotal ELSE multiSubjectTotal
    /\ round' = round + 1
    /\ phase' = IF round + 1 = RoundLimit THEN "done" ELSE "ready"
    /\ UNCHANGED <<request, coreItems, items, crossItems, recommendations, publication, pricedTotal>>

Next == Submit \/ Evaluate \/ Batch \/ Consume \/ Complete \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

AllRows ==
    UNION {SeqSet(RawCoreRows(c)) \cup SeqSet(AdmittedRows(c, RawCoreRows(c)))
           \cup CrossRows(c) : c \in Cases}
TypeOK ==
    /\ Check \in Checks
    /\ Scenario \in Scenarios
    /\ phase \in Phases
    /\ round \in 0..RoundLimit
    /\ request \in Cases
    /\ \A i \in 1..Len(coreItems) : coreItems[i] \in AllRows
    /\ \A i \in 1..Len(coreItems) : coreItems[i].quote \in QuoteStates
    /\ Len(coreItems) <= 2
    /\ items \in Seq(AllRows)
    /\ \A i \in 1..Len(items) : items[i].quote \in QuoteStates
    /\ crossItems \subseteq AllRows
    /\ recommendations \subseteq AllRows
    /\ \A r \in recommendations : r.quote \in QuoteStates
    /\ publication \subseteq AllRows
    /\ pricedTotal \in 0..50
    /\ multiSubjectTotal \in 0..50
    /\ (phase \in {"complete", "done"} => pricedTotal = SavingsTotal(publication))
    /\ lastSuccess \subseteq AllRows
    /\ accepted \subseteq AllRows
    /\ successIds \subseteq CheckIds
    /\ history \subseteq AllRows
    /\ everSuccess \in BOOLEAN
    /\ repeatObserved \in BOOLEAN

BatchMatchesCore ==
    (phase \in {"consume", "complete", "done"}) =>
        items = DedupRows(AdmittedRows(request, coreItems))

PublishedSound ==
    /\ publication \subseteq recommendations
    /\ (phase \in {"ready", "evaluate", "complete", "done"} =>
         publication = {r \in SeqSet(items) : r.scope = "current" /\ r.status = "priced"})
    /\ (phase \in {"evaluate", "batch", "consume"} => pricedTotal = 0)
    /\ (phase \in {"ready", "complete", "done"} => pricedTotal = SavingsTotal(publication))
    /\ \A r \in publication : r.amount > 0 /\ r.amount >= ThresholdFor(r.check)

IdentifierAndKindIsolation ==
    /\ \A i \in 1..Len(items) : (items[i].check = ComponentId => items[i].kind = ComponentKind)
    /\ \A i \in 1..Len(items) : (items[i].check = VectorId => items[i].kind = VectorKind)
    /\ \A r \in crossItems : r.check = OtherCheck /\ r.status = "ineligible"
    /\ crossItems \cap recommendations = {}
    /\ crossItems \cap publication = {}

UnknownNeverPrices ==
    /\ \A i \in 1..Len(items) :
         (items[i].status = "unknown" => items[i].amount = 0 /\ items[i].quote = "unsupported")
    /\ \A r \in recommendations : (r.status = "unknown" => r.amount = 0 /\ r.quote = "unsupported")
    /\ \A r \in publication : r.status = "priced" /\ r.quote = "catalog-bound"

OneItemPerIdentity ==
    /\ Len(items) = Cardinality(SeqSet(items))
    /\ \A i, j \in 1..Len(items) :
         (i # j => ~SameIdentity(items[i], items[j]))
    /\          (request = "ComponentMultiSubject" /\ phase \in {"consume", "complete", "done"}
        => Len(items) = 2
           /\ Cardinality({items[i].subject : i \in 1..Len(items)}) = 2)
    /\ (request = "ComponentSameIdDistinctResources" /\ phase \in {"consume", "complete", "done"}
        => Len(items) = 2
           /\ Cardinality({items[i].subject : i \in 1..Len(items)}) = 1
           /\ Cardinality({<<items[i].account, items[i].region, items[i].kind,
                             items[i].source, items[i].stableId>> : i \in 1..Len(items)}) = 2)
    /\ (request = "DuplicateComponent" /\ phase \in {"consume", "complete", "done"}
        => Len(AdmittedRows(request, coreItems)) = 2 /\ Len(items) = 1)
    /\ (request = "DuplicateVector" /\ phase \in {"consume", "complete", "done"}
        => Len(AdmittedRows(request, coreItems)) = 2 /\ Len(items) = 1)

NoStaleRejectedResult ==
    (phase \in {"consume", "complete", "done"}
     /\ request \in {"ComponentMissingField", "VectorMissingField",
                      "ComponentShortInterval", "VectorShortInterval",
                      "ComponentZeroInterval", "VectorZeroInterval",
                      "ComponentMissingScope", "VectorMissingScope",
                      "ComponentActive", "VectorActive", "ComponentProtected", "VectorProtected",
                      "ComponentProtectedInvalidRate", "ComponentProtectedOverflow",
                      "VectorProtectedInvalidRate", "VectorProtectedOverflow",
                      "ComponentRetentionBoundary", "VectorRetentionBoundary",
                      "ComponentInvalidRate", "VectorInvalidRate",
                      "ComponentPriceOverflow", "VectorPriceOverflow",
                      "ComponentUnsupported", "VectorUnsupported"})
      => publication = {}

ProtectionBlocksCleanup ==
    \A i \in 1..Len(items) :
        (items[i].reason \in {"ProtectedRetention", "ProtectedInvalidRate", "ProtectedOverflow"}
         => ~items[i].cleanup)

ProtectedNeverRecommended ==
    \A r \in recommendations :
        r.reason \notin {"ProtectedRetention", "ProtectedInvalidRate", "ProtectedOverflow"}

UnknownEligibleRemainsVisible ==
    (phase = "done"
     /\ Scenario = "happy"
     /\ request \in {"ComponentUnsupported", "VectorUnsupported"})
      => /\ Len(items) = 1
         /\ Head(items).status = "unknown"
         /\ Head(items).reason = "MissingRate"
         /\ Head(items).quote = "unsupported"
         /\ Head(items).amount = 0
         /\ \E r \in recommendations :
              r.evidence = Head(items).evidence
              /\ r.status = "unknown" /\ r.reason = "MissingRate"
              /\ r.quote = "unsupported" /\ r.amount = 0

UnknownRetentionBoundaryRemainsVisible ==
    (phase = "complete"
     /\ Scenario = "adverse"
     /\ request \in {"ComponentRetentionBoundary", "VectorRetentionBoundary"})
      => /\ Len(items) = 1
         /\ Head(items).status = "unknown"
         /\ Head(items).reason = "MissingRate"
         /\ Head(items).quote = "unsupported"
         /\ Head(items).amount = 0
         /\ \E r \in recommendations :
              r.evidence = Head(items).evidence
              /\ r.status = "unknown" /\ r.reason = "MissingRate"
              /\ r.quote = "unsupported" /\ r.amount = 0

ProtectedRetentionRemainsIneligible ==
    (phase \in {"complete", "done"}
     /\ Scenario = "boundary"
     /\ request \in {"ComponentProtected", "VectorProtected"})
      => /\ Len(items) = 1
         /\ Head(items).status = "ineligible"
         /\ Head(items).reason = "ProtectedRetention"
         /\ ~Head(items).cleanup
         /\ recommendations = {}

RetentionBeforeMissingRate ==
    Scenario = "adverse" /\ phase = "done"
      => \E r \in history :
           r.evidence \in {"zero-invocations/14d;age/30d;catalog-quote-unsupported",
                           "utilization/5pct/14d;age/30d;catalog-quote-unsupported"}
           /\ r.reason = "MissingRate" /\ r.status = "unknown" /\ r.amount = 0

UnknownEvidenceFailuresRemainVisible ==
    (phase \in {"complete", "done"}
     /\ request \in {"ComponentMissingField", "VectorMissingField",
                       "ComponentShortInterval", "VectorShortInterval",
                       "ComponentZeroInterval", "VectorZeroInterval"})
      => \E r \in recommendations :
           r.status = "unknown"
           /\ r.reason \in {"MissingObservation", "InvalidLookback"}
           /\ r.quote = "unsupported"

InvalidBindingStaysUnpublished ==
    (phase \in {"complete", "done"}
     /\ request \in {"ComponentMissingScope", "VectorMissingScope"})
      => /\ Len(items) = 1
         /\ Head(items).status = "unknown"
         /\ Head(items).reason = "InvalidBinding"
         /\ Head(items).scope = "missing"
         /\ recommendations = {}
         /\ publication = {}

UnknownInvalidPricingRemainsVisible ==
    (phase = "complete"
     /\ request \in {"ComponentInvalidRate", "VectorInvalidRate",
                       "ComponentPriceOverflow", "VectorPriceOverflow"})
      => /\ Len(items) = 1
         /\ Head(items).status = "unknown"
         /\ Head(items).reason = (IF request \in {"ComponentInvalidRate", "VectorInvalidRate"}
                                  THEN "InvalidRate" ELSE "ArithmeticOverflow")
         /\ Head(items).amount = 0
         /\ Head(items).quote = "unsupported"
         /\ \E r \in recommendations :
              r.evidence = Head(items).evidence
              /\ r.status = "unknown" /\ r.reason = Head(items).reason
              /\ r.amount = 0 /\ r.quote = "unsupported"

ProtectedRateWitnesses ==
    (phase \in {"consume", "complete", "done"}
     /\ request \in {"ComponentProtectedInvalidRate", "ComponentProtectedOverflow",
                        "VectorProtectedInvalidRate", "VectorProtectedOverflow"})
      => /\ Len(items) = 1
         /\ Head(items).status = "ineligible"
         /\ Head(items).reason =
              IF request \in {"ComponentProtectedInvalidRate", "VectorProtectedInvalidRate"}
              THEN "ProtectedInvalidRate" ELSE "ProtectedOverflow"
         /\ recommendations = {}
         /\ publication = {}

RepeatedSuccessIsFresh ==
    repeatObserved => everSuccess /\ accepted # {} /\ lastSuccess # {}

MultiRowSumWitness ==
    /\ (request = "ComponentMultiSubject" /\ phase \in {"complete", "done"}
        => /\ pricedTotal = 20
           /\ Cardinality(publication) = 2
           /\ Cardinality({r.subject : r \in publication}) = 2)
    /\ (request = "ComponentSameIdDistinctResources" /\ phase \in {"complete", "done"}
        => /\ pricedTotal = 20
           /\ Cardinality(publication) = 2
           /\ Cardinality({r.subject : r \in publication}) = 1
           /\ Cardinality({<<r.account, r.region, r.kind, r.source, r.stableId>>
                             : r \in publication}) = 2)

ReachHappy ==
    Scenario = "happy" /\ phase = "done" /\ repeatObserved
    /\ Check \in Checks /\ successIds = {CheckIdFor(Check)}
    /\ publication = {} /\ lastSuccess # {}
    /\ \E r \in lastSuccess :
         r.check = CheckIdFor(Check) /\ r.status = "unknown"
         /\ r.reason = "MissingRate" /\ r.amount = 0 /\ r.quote = "unsupported"
ReachAdverse ==
    Scenario = "adverse" /\ phase = "done" /\ everSuccess
    /\ IF Check = "component"
       THEN {"zero-invocations/14d;idle/45d;10-instance-hours",
             "zero-invocations/14d;age/29d;rate-invalid",
             "zero-invocations/14d;age/29d;rate-product-overflow",
             "zero-invocations/14d;age/30d;catalog-quote-unsupported",
             "zero-invocations/14d;age/30d;10-instance-hours"}
              \subseteq {r.evidence : r \in history}
       ELSE {"utilization/5pct/14d;idle/45d;24-capacity-unit-months",
             "utilization/5pct/14d;age/29d;rate-invalid",
             "utilization/5pct/14d;age/29d;rate-product-overflow",
             "utilization/5pct/14d;age/30d;catalog-quote-unsupported",
             "utilization/5pct/14d;age/30d;24-capacity-unit-months"}
              \subseteq {r.evidence : r \in history}
     /\ {"MissingObservation", "InvalidLookback", "InvalidBinding", "MissingRate",
         "InvalidRate", "ArithmeticOverflow", "ActiveCounterexample", "ProtectedRetention",
         "ProtectedInvalidRate", "ProtectedOverflow"} \subseteq {r.reason : r \in history}
     /\ publication = {} /\ lastSuccess # {}
     /\ \A r \in lastSuccess : r.status = "unknown" /\ r.amount = 0

ReachBoundary ==
    Scenario = "boundary" /\ phase = "done"
    /\ IF Check = "component"
       THEN /\ \E r \in history : r.check = ComponentId /\ r.amount = 10
                                            /\ r.status = "priced" /\ r.reason = "DuplicateEvidence"
                                            /\ ~r.cleanup
            /\ \E r \in history : r.check = ComponentId /\ r.amount = 9 /\ r.status = "below"
            /\ \E r \in history : r.check = ComponentId /\ r.amount = 11 /\ r.status = "priced"
            /\ \E r \in history : r.check = ComponentId /\ r.reason = "ProtectedRetention"
                                            /\ r.status = "ineligible" /\ ~r.cleanup
            /\ Len(RawCoreRows("DuplicateComponent")) = 2
            /\ \E r1, r2 \in history :
                 /\ r1.check = ComponentId /\ r1.subject = "ic-1" /\ r1.amount = 10 /\ r1.status = "priced"
                 /\ r2.check = ComponentId /\ r2.subject = "ic-2" /\ r2.amount = 10 /\ r2.status = "priced"
            /\ multiSubjectTotal = 20
            /\ \E r \in history : r.check = ComponentId
                 /\ r.evidence = "zero-invocations/14d;age/30d;10-instance-hours"
                 /\ r.status = "priced" /\ r.amount = ComponentThreshold
            /\ \E r1, r2 \in history :
                 /\ r1.check = ComponentId /\ r2.check = ComponentId
                 /\ r1.subject = r2.subject /\ r1.account # r2.account
                 /\ r1.source # r2.source /\ r1.stableId # r2.stableId
                 /\ r1.status = "priced" /\ r2.status = "priced"
       ELSE /\ \E r \in history : r.check = VectorId /\ r.amount = 24
                                            /\ r.status = "priced" /\ r.reason = "DuplicateEvidence"
                                            /\ ~r.cleanup
            /\ \E r \in history : r.check = VectorId /\ r.amount = 23 /\ r.status = "below"
            /\ \E r \in history : r.check = VectorId /\ r.amount = 25 /\ r.status = "priced"
            /\ \E r \in history : r.check = VectorId /\ r.reason = "ProtectedRetention"
                                            /\ r.status = "ineligible" /\ ~r.cleanup
            /\ Len(RawCoreRows("DuplicateVector")) = 2
            /\ \E r \in history : r.check = VectorId
                 /\ r.evidence = "utilization/5pct/14d;age/30d;24-capacity-unit-months"
                 /\ r.status = "priced" /\ r.amount = VectorThreshold

SafetySpec == Init /\ [][Next]_vars

SafetyInvariants ==
    /\ ProtectionBlocksCleanup
    /\ ProtectedNeverRecommended
    /\ UnknownEligibleRemainsVisible
    /\ UnknownRetentionBoundaryRemainsVisible
    /\ ProtectedRetentionRemainsIneligible
    /\ RetentionBeforeMissingRate
    /\ UnknownEvidenceFailuresRemainVisible
    /\ InvalidBindingStaysUnpublished
    /\ UnknownInvalidPricingRemainsVisible
    /\ ProtectedRateWitnesses
NotReachedHappy == ~ReachHappy
NotReachedAdverse == ~ReachAdverse
NotReachedBoundary == ~ReachBoundary
====
