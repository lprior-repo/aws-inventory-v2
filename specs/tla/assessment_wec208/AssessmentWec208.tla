---- MODULE AssessmentWec208 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"accepted", "adverse", "usage-boundary"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec208"
Checks == {"ec2.unscoped_savings_plan_coverage"}
PlanKinds == {"savings-plan", "ec2-instance", "compute", "ignored"}
Scopes == {"unscoped", "subject-scoped", "unknown"}
Outcomes == {"flagged", "no-finding", "not-assessed", "not-eligible"}
CostStates == {"incurred", "no-economic-claim", "none"}
Periods == {"202612", "202611", "missing"}
ResourceIDs == {"i-0abc1234", "i-0def4567", "missing"}
ResourceKinds == {"ec2", "other"}
InstanceTypes == {"m7i.large", ""}
EmptyInput ==     [id |-> "", plan |-> "", scope |-> "unknown", coverage |-> 0,
               interval |-> 0, billedHours |-> 0, quotedHours |-> 0,
               instanceType |-> "missing", hasUsage |-> FALSE, coveragePeriod |-> "missing",
               usagePeriod |-> "missing", priceMatches |-> FALSE,
               usageResource |-> "missing", exclusion |-> "none", account |-> "account-a",
               region |-> "us-east-1", resourceKind |-> "ec2",
               resourceId |-> "missing", subjectKey |-> "missing",
               observedAt |-> 0, reference |-> 0, publicationPeriod |-> "missing"]
NoResultRecord ==
    [id |-> "", account |-> "", region |-> "", resourceKind |-> "",
     subject |-> "", outcome |-> "", cost |-> "",
     unpricedReason |-> "", notAssessedReason |-> "",
     coverageClass |-> "", reasonCode |-> "", amountBasis |-> "",
     nextAction |-> "", observedCents |-> 0, observedMicros |-> 0,
     observedAt |-> 0, reference |-> 0, savingsClaim |-> 0,
     input |-> EmptyInput]
Subject == "i-0abc1234"

Lookback == 720
Input(id, plan, scope, coverage, interval, billedHours, quotedHours,
      hasUsage, coveragePeriod, usagePeriod, priceMatches, usageResource) ==
    [id |-> "ec2.unscoped_savings_plan_coverage", plan |-> plan, scope |-> scope, coverage |-> coverage,
      interval |-> interval, billedHours |-> billedHours, quotedHours |-> quotedHours,
      instanceType |-> "", hasUsage |-> hasUsage, coveragePeriod |-> coveragePeriod,
     usagePeriod |-> usagePeriod, priceMatches |-> priceMatches,
     usageResource |-> usageResource, exclusion |-> "none",
     account |-> "account-a", region |-> "us-east-1", resourceKind |-> "ec2",
     resourceId |-> Subject, subjectKey |-> Subject,
     observedAt |-> 0, reference |-> 0, publicationPeriod |-> coveragePeriod]
At(input, observedAt, reference) ==
    [input EXCEPT !.observedAt = observedAt, !.reference = reference]
UsePositiveUsage(input) == [input EXCEPT !.billedHours = 1, !.quotedHours = 1]
WithInstanceType(input, instanceType) == [input EXCEPT !.instanceType = instanceType]
WithResourceKind(input, resourceKind) == [input EXCEPT !.resourceKind = resourceKind]
WithSubjectKey(input, subjectKey) == [input EXCEPT !.subjectKey = subjectKey]
AtPublicationPeriod(input, publicationPeriod) ==
    [input EXCEPT !.publicationPeriod = publicationPeriod]
InvalidatedInput(input) ==
    [input EXCEPT !.coveragePeriod = "missing",
                   !.publicationPeriod = input.coveragePeriod]
WithExclusion(input, exclusion) == [input EXCEPT !.exclusion = exclusion]
ZeroUsage == Input("unused", "savings-plan", "unscoped", 0, 720, 0, 0, TRUE, "202612", "202612", TRUE, Subject)
PositiveUsage == Input("unused", "savings-plan", "unscoped", 0, 720, 1, 1, TRUE, "202612", "202612", TRUE, Subject)
Compute == ZeroUsage
PlanOnly == [Compute EXCEPT !.plan = "ec2-instance"]
Ec2 == [Compute EXCEPT !.resourceId = "i-0def4567", !.subjectKey = "i-0def4567",
                         !.usageResource = "i-0def4567"]
MissingScope == Input("compute-plan-unscoped", "savings-plan", "unknown", 900, 720, 0, 0, TRUE, "202612", "202612", TRUE, Subject)
ShortInterval == Input("compute-plan-unscoped", "savings-plan", "unscoped", 900, 719, 0, 0, TRUE, "202612", "202612", TRUE, Subject)
MissingUsage == Input("compute-plan-unscoped", "savings-plan", "unscoped", 900, 720, 0, 0, FALSE, "202612", "202612", TRUE, Subject)
PeriodMismatch == Input("compute-plan-unscoped", "savings-plan", "unscoped", 900, 720, 0, 0, TRUE, "202612", "202611", TRUE, Subject)
MissingCoveragePeriod == Input("compute-plan-unscoped", "savings-plan", "unscoped", 0, 720, 0, 0, TRUE, "missing", "202612", TRUE, Subject)
ForeignUsage == Input("compute-plan-unscoped", "savings-plan", "unscoped", 0, 720, 0, 0, TRUE, "202612", "202612", TRUE, "i-0def4567")
PriceMismatch == Input("compute-plan-unscoped", "savings-plan", "unscoped", 0, 720, 0, 0, TRUE, "202612", "202612", FALSE, Subject)
MissingPricePeriod == Input("compute-plan-unscoped", "savings-plan", "unscoped", 0, 720, 0, 0, TRUE, "202612", "202611", FALSE, Subject)
SubjectScoped == Input("compute-plan-unscoped", "savings-plan", "subject-scoped", 0, 720, 0, 0, TRUE, "202612", "202612", TRUE, Subject)
ZeroUsageCase == ZeroUsage
PositiveUsageCase == UsePositiveUsage(PositiveUsage)
QuotedHoursMismatch == Input("compute-plan-unscoped", "compute", "unscoped", 900, 720, 2, 3, TRUE, "202612", "202612", TRUE, Subject)
MislabeledPublicationPeriod == AtPublicationPeriod(Compute, "202611")
Protected == WithExclusion(Compute, "protection")
Retained == WithExclusion(Compute, "retention")
MissingInstanceType == Compute
WrongResourceKind == WithResourceKind(Compute, "other")
MismatchedSubjectKey == WithSubjectKey(Compute, "i-0def4567")
MismatchedPlan == PlanOnly
IgnoredPlan == [Compute EXCEPT !.plan = "ignored"]
SecondAccountCompute == [Compute EXCEPT !.account = "account-b"]
AllInputs == {Compute, SecondAccountCompute, Ec2, MissingScope, ShortInterval, MissingUsage,
              MissingInstanceType, WrongResourceKind, MismatchedSubjectKey, MismatchedPlan,
              PeriodMismatch, MissingCoveragePeriod, ForeignUsage, PriceMismatch,
              MissingPricePeriod, MislabeledPublicationPeriod, SubjectScoped, PlanOnly, IgnoredPlan,
              ZeroUsageCase, PositiveUsageCase, QuotedHoursMismatch, Protected, Retained}
Identities == {<<input.id, input.account, input.region, input.resourceKind, input.subjectKey>> : input \in AllInputs}
TimedInputs == {At(input, observedAt, reference) :
                input \in AllInputs, observedAt \in 0..9, reference \in 0..10}
InvalidatedInputs == {InvalidatedInput(input) : input \in TimedInputs}

ExpectedPlan(id) == "savings-plan"
Eligible(input) ==
    /\ input.resourceKind = "ec2"
    /\ input.subjectKey = input.resourceId
    /\ input.id = "ec2.unscoped_savings_plan_coverage"
    /\ input.plan = ExpectedPlan(input.id)
UsageIsZero(hours) == hours = 0
Classification(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.exclusion # "none" THEN "not-assessed"
    ELSE IF input.scope = "unknown" THEN "not-assessed"
    ELSE IF input.scope = "subject-scoped" THEN "no-finding"
    ELSE IF input.interval # Lookback THEN "not-assessed"
    ELSE IF input.coveragePeriod = "missing" THEN "not-assessed"
    ELSE IF input.usagePeriod = "missing" \/ ~input.hasUsage THEN "not-assessed"
    ELSE IF input.coveragePeriod # input.usagePeriod THEN "not-assessed"
    ELSE IF input.usageResource # Subject THEN "not-assessed"
    ELSE IF ~UsageIsZero(input.billedHours) THEN "no-finding"
    ELSE "flagged"
CostState(input) ==
    IF Classification(input) # "flagged" THEN "none"
    ELSE IF input.priceMatches THEN "incurred"
    ELSE "no-economic-claim"
UnpricedReason(input) == "none"
NotAssessedReason(input) ==
    IF Classification(input) # "not-assessed" THEN "none"
    ELSE IF input.exclusion = "protection" THEN "protected"
    ELSE IF input.exclusion = "retention" THEN "retained"
    ELSE IF input.scope = "unknown" THEN "missing-coverage-observation"
    ELSE IF input.interval < Lookback THEN "incomplete-lookback"
     ELSE IF input.coveragePeriod = "missing" THEN "missing-period-binding"
    ELSE IF input.usagePeriod = "missing" \/ ~input.hasUsage THEN "missing-period-binding"
    ELSE IF input.coveragePeriod # input.usagePeriod THEN "missing-period-binding"
     ELSE IF input.usageResource # Subject THEN "missing-resource-binding"
     ELSE "none"
CoverageClass(input) ==
    IF Classification(input) = "not-assessed" /\ input.exclusion = "none"
    THEN "no-coverage" ELSE "fresh"
ReasonCode(input) == IF CoverageClass(input) = "no-coverage" THEN "field-absent" ELSE "none"
AmountBasis(input) ==
    IF CostState(input) = "incurred" THEN "incurred-cost"
    ELSE IF Classification(input) = "no-finding" THEN "uncertain"
    ELSE IF Classification(input) = "not-assessed" /\ input.exclusion = "none"
    THEN "absent"
    ELSE "uncertain"
NextAction(input) ==
    IF Classification(input) = "not-eligible" THEN "review-eligibility"
    ELSE IF Classification(input) = "not-assessed" /\ input.exclusion # "none"
    THEN "review-eligibility"
    ELSE IF Classification(input) = "not-assessed" /\ input.scope = "unknown"
    THEN "resolve-scope"
    ELSE IF Classification(input) = "not-assessed" THEN "collect-missing"
    ELSE IF CostState(input) = "no-economic-claim" THEN "collect-missing"
    ELSE "assess"
ObservedCents(input) == 0
ObservedMicros(input) == IF CostState(input) = "incurred" THEN 144000000 ELSE 0
SavingsClaim(input) == 0
Result(input) ==
    [id |-> input.id, account |-> input.account, region |-> input.region,
     resourceKind |-> input.resourceKind, subject |-> input.subjectKey,
     outcome |-> Classification(input),
     cost |-> CostState(input), unpricedReason |-> UnpricedReason(input),
     notAssessedReason |-> NotAssessedReason(input),
     coverageClass |-> CoverageClass(input), reasonCode |-> ReasonCode(input),
     amountBasis |-> AmountBasis(input), nextAction |-> NextAction(input),
     observedCents |-> ObservedCents(input), observedMicros |-> ObservedMicros(input),
     observedAt |-> input.observedAt, reference |-> input.reference,
     savingsClaim |-> SavingsClaim(input), input |-> input]
InvalidationResult(input) == Result(InvalidatedInput(input))

AcceptedCalls == <<At(Compute, 1, 1), At(SecondAccountCompute, 1, 1),
                  At(Ec2, 2, 2), At(Compute, 1, 1)>>
AdverseCalls == <<At(Compute, 1, 1),
                  AtPublicationPeriod(At(Compute, 0, 2), "202611"),
                  AtPublicationPeriod(At(Compute, 2, 3), "202611"),
                  At(MissingUsage, 3, 4), At(PeriodMismatch, 4, 5),
                  At(ForeignUsage, 5, 6), At(MissingPricePeriod, 6, 7),
                  At(Compute, 1, 0), At(Compute, 8, 8),
                  AtPublicationPeriod(At(Compute, 7, 9), "202611"),
                  At(Compute, 9, 9)>>
ThresholdCalls == <<At(ZeroUsageCase, 1, 1), At(PositiveUsageCase, 2, 2),
                   At(PositiveUsageCase, 3, 3)>>
Calls == CASE Scenario = "accepted" -> AcceptedCalls
           [] Scenario = "adverse" -> AdverseCalls
           [] Scenario = "usage-boundary" -> ThresholdCalls
CallLimit == Len(Calls)
MaxRetained == 9
ASSUME CallLimit <= 11
ResultDomain == {Result(input) : input \in TimedInputs \union InvalidatedInputs}

VARIABLES phase, call, publicResult, consumerResult, events, duplicateEvents, publishedSavings,
          lastPublicationAt, lastError, rejectedEvents, ledger, retained
vars == <<phase, call, publicResult, consumerResult, events, duplicateEvents, publishedSavings,
          lastPublicationAt, lastError, rejectedEvents, ledger, retained>>
Init ==
    /\ phase = "ready" /\ call = 1
    /\ publicResult = NoResultRecord /\ consumerResult = NoResultRecord
    /\ events = <<>> /\ duplicateEvents = <<>> /\ publishedSavings = 0
    /\ lastPublicationAt = 0 /\ lastError = "none" /\ rejectedEvents = <<>>
    /\ ledger = [identity \in Identities |-> NoResultRecord]
    /\ retained = [identity \in Identities |-> {}]
Evaluate ==
    /\ phase = "ready" /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           result == Result(input)
           invalidated == InvalidationResult(input)
           key == <<input.id, input.account, input.region, input.resourceKind, result.subject>>
           prior == ledger[key]
           duplicate == prior # NoResultRecord /\ prior = result
           stale == prior # NoResultRecord /\ input.observedAt <= prior.observedAt
           mislabeled == input.coveragePeriod # "missing"
                         /\ input.publicationPeriod # input.coveragePeriod
        IN /\ IF mislabeled /\ stale
              THEN /\ lastError' = "period-mismatch"
                   /\ rejectedEvents' = Append(rejectedEvents, result)
                  /\ UNCHANGED <<publicResult, consumerResult, events, duplicateEvents,
                                 publishedSavings, lastPublicationAt, ledger, retained>>
             ELSE IF mislabeled
             THEN /\ lastError' = "period-mismatch"
                  /\ rejectedEvents' = Append(rejectedEvents, result)
                  /\ publicResult' = invalidated
                  /\ consumerResult' = invalidated
                  /\ events' = Append(events, invalidated)
                  /\ lastPublicationAt' = input.observedAt
                  /\ ledger' = [ledger EXCEPT ![key] = invalidated]
                  /\ retained' = [retained EXCEPT ![key] = retained[key] \union {invalidated}]
                  /\ UNCHANGED <<publishedSavings, duplicateEvents>>
             ELSE IF duplicate
             THEN /\ lastError' = "duplicate"
                  /\ duplicateEvents' = Append(duplicateEvents, result)
                  /\ UNCHANGED <<publicResult, consumerResult, events,
                                 publishedSavings, lastPublicationAt, rejectedEvents, ledger, retained>>
             ELSE IF stale
             THEN /\ lastError' = "revoked"
                  /\ rejectedEvents' = Append(rejectedEvents, result)
                  /\ UNCHANGED <<publicResult, consumerResult, events, duplicateEvents,
                                 publishedSavings, lastPublicationAt, ledger, retained>>
             ELSE /\ publicResult' = result
                  /\ consumerResult' = result
                  /\ events' = Append(events, result)
                  /\ lastPublicationAt' = input.observedAt
                  /\ lastError' = "none"
                  /\ ledger' = [ledger EXCEPT ![key] = result]
                  /\ retained' = [retained EXCEPT ![key] = retained[key] \union {result}]
                  /\ UNCHANGED <<publishedSavings, rejectedEvents, duplicateEvents>>
          /\ IF call < CallLimit
             THEN /\ phase' = "ready" /\ call' = call + 1
             ELSE /\ phase' = "done" /\ call' = call
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"ready", "done"} /\ call \in 1..CallLimit
    /\ events \in Seq(ResultDomain) /\ Len(events) <= CallLimit
    /\ duplicateEvents \in Seq(ResultDomain) /\ Len(duplicateEvents) <= CallLimit
    /\ rejectedEvents \in Seq(ResultDomain) /\ Len(rejectedEvents) <= CallLimit
    /\ publicResult \in ResultDomain \union {NoResultRecord}
    /\ ledger \in [Identities -> (ResultDomain \union {NoResultRecord})]
    /\ retained \in [Identities -> SUBSET ResultDomain]
    /\ \A identity \in Identities : Cardinality(retained[identity]) <= MaxRetained
    /\ consumerResult = publicResult
    /\ lastPublicationAt \in 0..9
    /\ lastError \in {"none", "duplicate", "revoked", "period-mismatch"}
    /\ publishedSavings = 0
    /\ publicResult = NoResultRecord => lastPublicationAt = 0
    /\ publicResult # NoResultRecord => lastPublicationAt = publicResult.observedAt
EvidenceTypes ==
    /\ \A input \in AllInputs : input.id \in Checks
    /\ \A input \in AllInputs : input.plan \in PlanKinds
    /\ \A input \in AllInputs : input.instanceType \in InstanceTypes
    /\ \A input \in AllInputs : input.scope \in Scopes
    /\ \A input \in AllInputs : input.coverage \in 0..1000
    /\ \A input \in AllInputs : input.interval \in 0..Lookback
    /\ \A input \in AllInputs : input.billedHours \in 0..3
    /\ \A input \in AllInputs : input.quotedHours \in 0..3
    /\ \A input \in AllInputs : input.coveragePeriod \in Periods
    /\ \A input \in AllInputs : input.usagePeriod \in Periods
    /\ \A input \in AllInputs : input.usageResource \in ResourceIDs
    /\ \A input \in AllInputs : input.exclusion \in {"none", "protection", "retention"}
    /\ \A input \in AllInputs : input.account \in {"account-a", "account-b"}
    /\ \A input \in AllInputs : input.region = "us-east-1"
    /\ \A input \in AllInputs : input.resourceKind \in ResourceKinds
    /\ \A input \in AllInputs : input.resourceId \in ResourceIDs
    /\ \A input \in AllInputs : input.subjectKey \in ResourceIDs
    /\ \A input \in TimedInputs : input.observedAt \in 0..9 /\ input.reference \in 0..10
    /\ \A input \in TimedInputs : input.publicationPeriod \in Periods
NoUnknownBillingClaim == \A input \in AllInputs : SavingsClaim(input) = 0
PublicationPeriodBound ==
    \A event \in DOMAIN events :
        events[event].input.coveragePeriod = "missing"
        \/ events[event].input.publicationPeriod = events[event].input.coveragePeriod
AdverseEvidenceUnknown ==
    /\ Classification(MissingScope) = "not-assessed"
    /\ Classification(ShortInterval) = "not-assessed"
    /\ Classification(Protected) = "not-assessed"
    /\ Classification(Retained) = "not-assessed"
    /\ Classification(MissingUsage) = "not-assessed"
    /\ Classification(PeriodMismatch) = "not-assessed"
    /\ Classification(MissingCoveragePeriod) = "not-assessed"
    /\ Classification(InvalidatedInput(MislabeledPublicationPeriod)) = "not-assessed"
    /\ Classification(ForeignUsage) = "not-assessed"
    /\ Classification(MissingPricePeriod) = "not-assessed"
    /\ Classification(PlanOnly) = "not-eligible"
    /\ NextAction(MissingScope) = "resolve-scope"
    /\ NotAssessedReason(ShortInterval) = "incomplete-lookback"
    /\ NotAssessedReason(MissingUsage) = "missing-period-binding"
    /\ NotAssessedReason(PeriodMismatch) = "missing-period-binding"
    /\ NotAssessedReason(ForeignUsage) = "missing-resource-binding"
    /\ \A input \in {MissingScope, ShortInterval, Protected, Retained, MissingUsage,
                     PeriodMismatch, MissingCoveragePeriod, MislabeledPublicationPeriod,
                     ForeignUsage, MissingPricePeriod, PlanOnly} :
         SavingsClaim(input) = 0
AssessEligibilityGuard ==
    /\ Eligible(Compute)
    /\ Eligible(MissingInstanceType)
    /\ Classification(MissingInstanceType) = "flagged"
    /\ ~Eligible(WrongResourceKind)
    /\ Classification(WrongResourceKind) = "not-eligible"
    /\ ~Eligible(MismatchedSubjectKey)
    /\ Classification(MismatchedSubjectKey) = "not-eligible"
    /\ ~Eligible(MismatchedPlan)
    /\ Classification(MismatchedPlan) = "not-eligible"
BoundaryIsExact ==
    /\ Classification(ZeroUsageCase) = "flagged"
    /\ Classification(PositiveUsageCase) = "no-finding"
    /\ SavingsClaim(ZeroUsageCase) = 0
    /\ SavingsClaim(PositiveUsageCase) = 0
    /\ Classification(SubjectScoped) = "no-finding"
DuplicateBounded ==
    /\ Cardinality({<<Result(Compute).id, Result(Compute).account, Result(Compute).region,
                     Result(Compute).resourceKind, Result(Compute).subject>>,
                   <<Result(SecondAccountCompute).id, Result(SecondAccountCompute).account,
                     Result(SecondAccountCompute).region, Result(SecondAccountCompute).resourceKind,
                     Result(SecondAccountCompute).subject>>}) = 2
    /\ \A i \in DOMAIN events :
         \A j \in DOMAIN events :
           (i # j /\ events[i].id = events[j].id /\
            events[i].account = events[j].account /\
            events[i].region = events[j].region /\
            events[i].resourceKind = events[j].resourceKind /\
            events[i].subject = events[j].subject)
           => events[i].observedAt # events[j].observedAt
MatchingEvents(identity) ==
    SelectSeq(events, LAMBDA result: <<result.id, result.account, result.region, result.resourceKind, result.subject>> = identity)
SelectedFromEvents(identity) ==
    IF Len(MatchingEvents(identity)) = 0
    THEN NoResultRecord
    ELSE MatchingEvents(identity)[Len(MatchingEvents(identity))]
SelectedFromRetained(identity) ==
    IF retained[identity] = {}
    THEN NoResultRecord
    ELSE CHOOSE selected \in retained[identity] :
         \A other \in retained[identity] : other.observedAt <= selected.observedAt
LedgerMatchesEvents ==
    \A identity \in Identities : ledger[identity] = SelectedFromEvents(identity)
LedgerMatchesRetained ==
    \A identity \in Identities : ledger[identity] = SelectedFromRetained(identity)
LatestResultWins ==
    /\ Len(events) <= IF phase = "done" THEN call ELSE call - 1
    /\ publicResult = IF Len(events) = 0 THEN NoResultRecord ELSE events[Len(events)]
    /\ consumerResult = publicResult
    /\ lastPublicationAt = IF Len(events) = 0 THEN 0 ELSE publicResult.observedAt
    /\ \A i \in DOMAIN events :
         \A j \in DOMAIN events :
           (i < j /\ events[i].id = events[j].id /\
            events[i].account = events[j].account /\
            events[i].region = events[j].region /\
            events[i].resourceKind = events[j].resourceKind /\
            events[i].subject = events[j].subject)
           => events[i].observedAt < events[j].observedAt
FreshAdverseResultHasNoStaleSuccess ==
    Scenario = "adverse" =>
        /\ Len(events) <= 8 /\ Len(rejectedEvents) <= 4
        /\ call = 3 =>
             /\ Len(events) = 1 /\ Len(rejectedEvents) = 1
             /\ rejectedEvents[1] = Result(AtPublicationPeriod(At(Compute, 0, 2), "202611"))
             /\ publicResult = events[1] /\ consumerResult = events[1]
             /\ ledger[<<events[1].id, events[1].account, events[1].region, events[1].resourceKind, events[1].subject>>] = events[1]
             /\ lastPublicationAt = 1 /\ lastError = "period-mismatch"
        /\ call = 4 =>
             /\ Len(events) = 2 /\ Len(rejectedEvents) = 2
             /\ rejectedEvents[2] = Result(AtPublicationPeriod(At(Compute, 2, 3), "202611"))
             /\ events[2] = InvalidationResult(AtPublicationPeriod(At(Compute, 2, 3), "202611"))
             /\ publicResult = events[2] /\ consumerResult = events[2]
             /\ ledger[<<events[2].id, events[2].account, events[2].region, events[2].resourceKind, events[2].subject>>] = events[2]
        /\ Len(events) >= 3 =>
             /\ events[3] = Result(At(MissingUsage, 3, 4))
             /\ events[3].outcome = "not-assessed" /\ events[3].cost = "none"
             /\ events[3].notAssessedReason = "missing-period-binding"
             /\ events[3].observedCents = 0 /\ events[3].amountBasis = "absent"
             /\ events[3].nextAction = "collect-missing"
        /\ Len(events) >= 4 =>
             /\ events[4] = Result(At(PeriodMismatch, 4, 5))
             /\ events[4].outcome = "not-assessed" /\ events[4].cost = "none"
             /\ events[4].notAssessedReason = "missing-period-binding"
             /\ events[4].observedMicros = 0 /\ events[4].amountBasis = "absent"
        /\ call = 8 =>
             /\ Len(events) = 6 /\ Len(rejectedEvents) = 2
             /\ publicResult = events[6] /\ consumerResult = events[6]
             /\ ledger[<<events[6].id, events[6].account, events[6].region, events[6].resourceKind, events[6].subject>>] = events[6]
        /\ call = 9 =>
             /\ Len(events) = 6 /\ Len(rejectedEvents) = 3
             /\ rejectedEvents[3] = Result(At(Compute, 1, 0))
             /\ publicResult = events[6] /\ consumerResult = events[6]
             /\ ledger[<<events[6].id, events[6].account, events[6].region, events[6].resourceKind, events[6].subject>>] = events[6]
        /\ call = 10 =>
             /\ Len(events) = 7 /\ Len(rejectedEvents) = 3
             /\ rejectedEvents[4] = Result(AtPublicationPeriod(At(Compute, 7, 9), "202611"))
             /\ publicResult = events[7] /\ consumerResult = events[7]
             /\ lastPublicationAt = 8 /\ lastError = "period-mismatch"
             /\ ledger[<<events[7].id, events[7].account, events[7].region, events[7].resourceKind, events[7].subject>>] = events[7]
             /\ retained[<<events[7].id, events[7].account, events[7].region, events[7].resourceKind, events[7].subject>>] =
                {events[1], events[2], events[3], events[4], events[5], events[6], events[7]}
        /\ phase = "done" =>
             /\ Len(events) = 8 /\ Len(rejectedEvents) = 4
             /\ rejectedEvents[1] = Result(AtPublicationPeriod(At(Compute, 0, 2), "202611"))
             /\ rejectedEvents[2] = Result(AtPublicationPeriod(At(Compute, 2, 3), "202611"))
             /\ rejectedEvents[3] = Result(At(Compute, 1, 0))
             /\ rejectedEvents[4] = Result(AtPublicationPeriod(At(Compute, 7, 9), "202611"))
             /\ events[7] = Result(At(Compute, 8, 8))
             /\ events[8] = Result(At(Compute, 9, 9))
             /\ lastError = "none"
             /\ publicResult = events[8] /\ consumerResult = events[8]
             /\ ledger[<<events[8].id, events[8].account, events[8].region, events[8].resourceKind, events[8].subject>>] = events[8]
             /\ retained[<<events[8].id, events[8].account, events[8].region, events[8].resourceKind, events[8].subject>>] =
                {events[1], events[2], events[3], events[4], events[5], events[6], events[7], events[8]}
             /\ events[1].outcome = "flagged" /\ events[1].cost = "no-economic-claim"
             /\ events[1].input.publicationPeriod = events[1].input.coveragePeriod
             /\ events[2] = InvalidationResult(AtPublicationPeriod(At(Compute, 2, 3), "202611"))
             /\ events[3].notAssessedReason = "missing-period-binding"
             /\ events[4].notAssessedReason = "missing-period-binding"
             /\ events[5].notAssessedReason = "missing-resource-binding"
             /\ events[6].notAssessedReason = "missing-period-binding"
             /\ events[7] = Result(At(Compute, 8, 8))
             /\ events[7].cost = "incurred" /\ events[7].observedAt = 8
             /\ events[7].reference = 8
             /\ events[8].cost = "incurred" /\ events[8].observedAt = 9
             /\ events[8].reference = 9
             /\ lastPublicationAt = 9 /\ publishedSavings = 0
AcceptedWitness ==
    /\ phase = "done" /\ Len(events) = 3
    /\ Len(rejectedEvents) = 0 /\ lastError = "duplicate"
    /\ Len(duplicateEvents) = 1
    /\ duplicateEvents[1] = Result(At(Compute, 1, 1))
    /\ events[1] = Result(At(Compute, 1, 1))     /\ events[1].cost = "incurred"
    /\ events[1].observedCents = 0 /\ events[1].savingsClaim = 0
    /\ events[1].coverageClass = "fresh" /\ events[1].reasonCode = "none"
    /\ events[1].amountBasis = "incurred-cost" /\ events[1].observedMicros = 144000000
    /\ events[2] = Result(At(SecondAccountCompute, 1, 1))
    /\ events[2].id = events[1].id /\ events[2].subject = events[1].subject
    /\ events[3] = Result(At(Ec2, 2, 2))
    /\ events[2].id = events[1].id
    /\ events[3].id = events[1].id
    /\ events[2].account # events[1].account
    /\ events[2].region = events[1].region
    /\ events[2].resourceKind = events[1].resourceKind
    /\ events[2].observedAt = events[1].observedAt
    /\ events[2].input.usageResource = events[2].subject
    /\ events[3].subject # events[1].subject
    /\ events[3].input.usageResource = events[3].subject
    /\ ledger[<<events[1].id, events[1].account, events[1].region, events[1].resourceKind, events[1].subject>>] = events[1]
    /\ ledger[<<events[2].id, events[2].account, events[2].region, events[2].resourceKind, events[2].subject>>] = events[2]
    /\ retained[<<events[1].id, events[1].account, events[1].region, events[1].resourceKind, events[1].subject>>] = {events[1]}
    /\ retained[<<events[2].id, events[2].account, events[2].region, events[2].resourceKind, events[2].subject>>] = {events[2]}
    /\ publicResult = events[3] /\ consumerResult = events[3]
    /\ lastPublicationAt = 2 /\ publishedSavings = 0
AdverseWitness ==
    /\ phase = "done" /\ Len(events) = 8 /\ Len(rejectedEvents) = 4
    /\ AdverseEvidenceUnknown /\ AssessEligibilityGuard /\ BoundaryIsExact
    /\ NoUnknownBillingClaim
    /\ rejectedEvents[1] = Result(AtPublicationPeriod(At(Compute, 0, 2), "202611"))
    /\ rejectedEvents[2] = Result(AtPublicationPeriod(At(Compute, 2, 3), "202611"))
    /\ rejectedEvents[3] = Result(At(Compute, 1, 0))
    /\ rejectedEvents[4] = Result(AtPublicationPeriod(At(Compute, 7, 9), "202611"))
    /\ events[1] = Result(At(Compute, 1, 1))
    /\ events[1].outcome = "flagged" /\ events[1].cost = "incurred"
    /\ events[1].savingsClaim = 0
    /\ events[2] = InvalidationResult(AtPublicationPeriod(At(Compute, 2, 3), "202611"))
    /\ events[3] = Result(At(MissingUsage, 3, 4))
    /\ events[4] = Result(At(PeriodMismatch, 4, 5))
    /\ events[5] = Result(At(ForeignUsage, 5, 6))
    /\ events[6] = Result(At(MissingPricePeriod, 6, 7))
    /\ events[3].outcome = "not-assessed" /\ events[3].notAssessedReason = "missing-period-binding"
    /\ events[4].outcome = "not-assessed" /\ events[4].notAssessedReason = "missing-period-binding"
    /\ events[5].outcome = "not-assessed" /\ events[5].notAssessedReason = "missing-resource-binding"
    /\ events[6].outcome = "not-assessed" /\ events[6].notAssessedReason = "missing-period-binding"
    /\ events[7] = Result(At(Compute, 8, 8))
    /\ events[8] = Result(At(Compute, 9, 9))
    /\ events[7].cost = "incurred" /\ events[8].cost = "incurred"
    /\ events[7].reference = 8 /\ events[8].reference = 9
    /\ publicResult = events[8] /\ consumerResult = events[8]
    /\ ledger[<<events[8].id, events[8].account, events[8].region, events[8].resourceKind, events[8].subject>>] = events[8]
    /\ retained[<<events[8].id, events[8].account, events[8].region, events[8].resourceKind, events[8].subject>>] =
       {events[1], events[2], events[3], events[4], events[5], events[6], events[7], events[8]}
    /\ lastPublicationAt = 9 /\ lastError = "none" /\ publishedSavings = 0
ThresholdWitness ==
    /\ phase = "done" /\ Len(events) = 3
    /\ events[1] = Result(At(ZeroUsageCase, 1, 1))
    /\ events[1].outcome = "flagged" /\ events[1].cost = "incurred"
    /\ events[1].observedMicros = 144000000 /\ events[1].savingsClaim = 0
    /\ events[2] = Result(At(PositiveUsageCase, 2, 2))
    /\ events[2].outcome = "no-finding" /\ events[2].cost = "none"
    /\ events[2].observedMicros = 0 /\ events[2].savingsClaim = 0
    /\ events[3] = Result(At(PositiveUsageCase, 3, 3))
    /\ events[3].outcome = "no-finding" /\ events[3].cost = "none"
    /\ events[3].observedMicros = 0 /\ events[3].savingsClaim = 0
    /\ publicResult = events[3] /\ consumerResult = events[3] /\ lastPublicationAt = 3
    /\ ledger[<<events[3].id, events[3].account, events[3].region, events[3].resourceKind, events[3].subject>>] = events[3]
AcceptedWitnessInvariant == phase # "done" \/ AcceptedWitness
AdverseWitnessInvariant == phase # "done" \/ AdverseWitness
ThresholdWitnessInvariant == phase # "done" \/ ThresholdWitness
ReachedAccepted == phase = "done" /\ AcceptedWitness
ReachedAdverse == phase = "done" /\ AdverseWitness
ReachedThreshold == phase = "done" /\ ThresholdWitness
NotReachedAccepted == phase # "done" \/ ~AcceptedWitness
NotReachedAdverse == phase # "done" \/ ~AdverseWitness
NotReachedThreshold == phase # "done" \/ ~ThresholdWitness
====
