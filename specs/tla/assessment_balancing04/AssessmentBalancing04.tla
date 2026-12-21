---- MODULE AssessmentBalancing04 ----
EXTENDS Integers, Sequences

\* Runtime map: Calls are Observation inputs, Evaluate is assess_pack, Result is
\* Assessment, history is the deduplicated consumer pack, and publication is its total.
\* Each Scenario selects a bounded sequence of fixed calls. Terminal stutters; no symmetry or liveness.
CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "missing", "conflict", "scope-provenance-kind",
    "identity-nomatch-forward", "identity-nomatch-reverse",
    "identity-unknown-forward", "identity-unknown-reverse"}
ASSUME Scenario \in Scenarios

OrphanID == "orphaned-classic-balancer"
OffhoursID == "nonproduction-off-hours-lb"
IDs == {OrphanID, OffhoursID}
NoAmount == -1
NoAuthority == "catalog-unavailable"
CallerMintedRate == "caller-rate-unverified"
\* Common-factor time scaling: the runtime admits a finding only for an exact
\* lookback match, so expressing elapsed time in days preserves this equality.
OrphanLookback == 14
OffhoursLookback == 30
OffhoursThreshold == 10

Interval(present, complete, elapsed, buckets) ==
    [present |-> present, complete |-> complete, elapsed |-> elapsed, buckets |-> buckets]

Input(id, subject, evidence, interval, requests, offhours_requests, targets, environment, source, kind, provenance, dependency, offhours, active, protection, retention, price_hours, quote, amount) ==
    [id |-> id, subject |-> subject, evidence |-> evidence, interval |-> interval,
     requests |-> requests, offhours_requests |-> offhours_requests,
     targets |-> targets, environment |-> environment, source |-> source,
     kind |-> kind, provenance |-> provenance, dependency |-> dependency,
     offhours |-> offhours, active |-> active, protection |-> protection,
     retention |-> retention, price_hours |-> price_hours, quote |-> quote,
     amount |-> amount]

OrphanValid == Input(OrphanID, "classic-a", "evidence-a",
    Interval(TRUE, TRUE, OrphanLookback, 14 * 24), 0, 0, 0, "nonproduction",
    "classic+cw", "classic", "classic+cw", "complete", "yes", FALSE, "none", "none", 2, CallerMintedRate, NoAmount)
OrphanDuplicate == OrphanValid
OrphanMissingInterval == Input(OrphanID, "classic-missing", "evidence-missing",
    Interval(FALSE, FALSE, 0, 0), 0, 0, 0, "nonproduction",
    "classic+cw", "classic", "classic+cw", "complete", "yes", FALSE, "none", "none", 2, NoAuthority, NoAmount)
OffhoursValid == Input(OffhoursID, "app-a", "evidence-b",
    Interval(TRUE, TRUE, OffhoursLookback, 30 * 8), 5, 5, 2, "nonproduction",
    "alb+cw", "application", "lb+cw", "complete", "yes", FALSE, "none", "none", 2, CallerMintedRate, NoAmount)
OffhoursActive == Input(OffhoursID, "app-a", "evidence-b",
    Interval(TRUE, TRUE, OffhoursLookback, 30 * 8), 5, 5, 2, "nonproduction",
    "alb+cw", "application", "lb+cw", "complete", "yes", TRUE, "none", "none", 2, NoAuthority, NoAmount)
SameIdentityUnknown == [OffhoursValid EXCEPT !.offhours_requests = -1]
OffhoursExact == [OffhoursValid EXCEPT !.subject = "app-exact", !.evidence = "evidence-exact",
    !.requests = OffhoursThreshold, !.offhours_requests = OffhoursThreshold]
OffhoursBelow == [OffhoursValid EXCEPT !.subject = "app-below", !.evidence = "evidence-below",
    !.requests = OffhoursThreshold - 1, !.offhours_requests = OffhoursThreshold - 1]
OffhoursAbove == [OffhoursValid EXCEPT !.subject = "app-above", !.evidence = "evidence-above",
    !.requests = OffhoursThreshold + 1, !.offhours_requests = OffhoursThreshold + 1]
OffhoursProtected == [OffhoursValid EXCEPT !.subject = "app-protected",
    !.evidence = "evidence-protected", !.protection = "enabled"]
OffhoursRetained == [OffhoursValid EXCEPT !.subject = "app-retained",
    !.evidence = "evidence-retained", !.retention = "enabled"]
OffhoursMissingOffhours == [OffhoursValid EXCEPT !.subject = "app-missing-offhours",
    !.evidence = "evidence-missing-offhours", !.offhours = "unknown"]
OffhoursMissingRequests == [OffhoursValid EXCEPT !.subject = "app-missing-requests",
    !.evidence = "evidence-missing-requests", !.offhours_requests = -1]
OrphanUnknownSource == [OrphanValid EXCEPT !.subject = "classic-unknown-source",
    !.evidence = "evidence-unknown-source", !.source = "unknown"]
OffhoursUnknownSource == [OffhoursValid EXCEPT !.subject = "app-unknown-source",
    !.evidence = "evidence-unknown-source", !.source = "unknown"]
OrphanMissingDependency == [OrphanValid EXCEPT !.subject = "classic-missing-dependency",
    !.evidence = "evidence-missing-dependency", !.dependency = "unknown"]
OrphanPartialDependency == [OrphanValid EXCEPT !.subject = "classic-partial-dependency",
    !.evidence = "evidence-partial-dependency", !.dependency = "partial"]
OffhoursMissingDependency == [OffhoursValid EXCEPT !.subject = "app-missing-dependency",
    !.evidence = "evidence-missing-dependency", !.dependency = "unknown"]
OffhoursPartialDependency == [OffhoursValid EXCEPT !.subject = "app-partial-dependency",
    !.evidence = "evidence-partial-dependency", !.dependency = "partial"]
OrphanWrongProvenance == [OrphanValid EXCEPT !.subject = "classic-wrong-provenance",
    !.evidence = "evidence-wrong-provenance", !.provenance = "lb+cw"]
OffhoursWrongProvenance == [OffhoursValid EXCEPT !.subject = "app-wrong-provenance",
    !.evidence = "evidence-wrong-provenance", !.provenance = "classic+cw"]
OrphanWrongKind == [OrphanValid EXCEPT !.subject = "classic-wrong-kind",
    !.evidence = "evidence-wrong-kind", !.kind = "application"]
OffhoursWrongKind == [OffhoursValid EXCEPT !.subject = "app-wrong-kind",
    !.evidence = "evidence-wrong-kind", !.kind = "classic"]
OrphanMissingKind == [OrphanValid EXCEPT !.subject = "classic-missing-kind",
    !.evidence = "evidence-missing-kind", !.kind = "unknown"]
OffhoursMissingKind == [OffhoursValid EXCEPT !.subject = "app-missing-kind",
    !.evidence = "evidence-missing-kind", !.kind = "unknown"]
OrphanMissingProvenance == [OrphanValid EXCEPT !.subject = "classic-missing-provenance",
    !.evidence = "evidence-missing-provenance", !.provenance = "unknown"]
OffhoursMissingProvenance == [OffhoursValid EXCEPT !.subject = "app-missing-provenance",
    !.evidence = "evidence-missing-provenance", !.provenance = "unknown"]
CrossOrphan == [OrphanValid EXCEPT !.subject = "shared", !.evidence = "shared-evidence"]
CrossOffhours == [OffhoursValid EXCEPT !.subject = "shared-other", !.evidence = "shared-evidence"]

AllInputs == {OrphanValid, OrphanMissingInterval, OffhoursValid, OffhoursActive,
    OffhoursExact, OffhoursBelow, OffhoursAbove, OffhoursProtected, OffhoursRetained,
    OffhoursMissingOffhours, OffhoursMissingRequests, OrphanUnknownSource,
    OffhoursUnknownSource, CrossOrphan, CrossOffhours, SameIdentityUnknown,
    OrphanMissingDependency, OrphanPartialDependency, OffhoursMissingDependency,
    OffhoursPartialDependency, OrphanWrongProvenance, OffhoursWrongProvenance,
    OrphanWrongKind, OffhoursWrongKind, OrphanMissingKind, OffhoursMissingKind,
    OrphanMissingProvenance, OffhoursMissingProvenance}

Calls ==
    CASE Scenario = "happy" -> <<OrphanValid, OrphanDuplicate, OffhoursValid>>
      [] Scenario = "failure" -> <<OrphanValid, OrphanMissingInterval, OffhoursActive>>
      [] Scenario = "edge" -> <<OffhoursExact, OffhoursBelow, OffhoursAbove, OffhoursProtected, OffhoursRetained>>
      [] Scenario = "missing" -> <<OffhoursMissingOffhours, OffhoursMissingRequests,
           OrphanUnknownSource, OffhoursUnknownSource>>
      [] Scenario = "scope-provenance-kind" -> <<OrphanMissingDependency, OrphanPartialDependency,
           OffhoursMissingDependency, OffhoursPartialDependency, OrphanWrongProvenance,
           OffhoursWrongProvenance, OrphanWrongKind, OffhoursWrongKind,
           OrphanMissingProvenance, OffhoursMissingProvenance, OrphanMissingKind, OffhoursMissingKind>>
      [] Scenario = "conflict" -> <<CrossOrphan, CrossOffhours>>
      [] Scenario = "identity-nomatch-forward" -> <<OffhoursValid, OffhoursActive>>
      [] Scenario = "identity-nomatch-reverse" -> <<OffhoursActive, OffhoursValid>>
      [] Scenario = "identity-unknown-forward" -> <<OffhoursValid, SameIdentityUnknown>>
      [] Scenario = "identity-unknown-reverse" -> <<SameIdentityUnknown, OffhoursValid>>
CallLimit == Len(Calls)

RequiredUnknown(input) ==
    IF input.subject = "" THEN "missing-subject"
    ELSE IF input.evidence = "" THEN "missing-evidence"
    ELSE IF input.source = "unknown" THEN "missing-source"
    ELSE IF input.kind = "unknown" THEN "missing-kind"
    ELSE IF input.provenance = "unknown" THEN "missing-provenance"
    ELSE IF input.provenance # (IF input.id = OrphanID THEN "classic+cw" ELSE "lb+cw") THEN "conflicting-provenance"
    ELSE IF input.dependency = "unknown" THEN "missing-dependency-scope"
    ELSE IF input.dependency = "partial" THEN "incomplete-dependency-scope"
    ELSE IF ~input.interval.present THEN "missing-interval"
    ELSE IF ~input.interval.complete THEN "incomplete-interval"
    ELSE IF input.requests < 0 THEN "missing-or-invalid-requests"
    ELSE IF input.id = OffhoursID /\ input.offhours = "unknown" THEN "missing-off-hours"
    ELSE IF input.id = OffhoursID /\ input.offhours_requests < 0 THEN "missing-off-hours-requests"
    ELSE IF input.protection = "unknown" THEN "unknown-protection"
    ELSE IF input.retention = "unknown" THEN "unknown-retention"
    ELSE "none"

NoMatchReason(input) ==
    IF input.interval.elapsed # (IF input.id = OrphanID THEN OrphanLookback ELSE OffhoursLookback)
         THEN "wrong-lookback"
    ELSE IF input.source # (IF input.id = OrphanID THEN "classic+cw" ELSE "alb+cw") THEN "wrong-source"
    ELSE IF input.kind # (IF input.id = OrphanID THEN "classic" ELSE "application")
         /\ ~(input.id = OffhoursID /\ input.kind = "network") THEN "wrong-kind"
    ELSE IF input.id = OffhoursID /\ input.environment # "nonproduction" THEN "wrong-environment"
    ELSE IF input.active THEN "active-counterexample"
    ELSE IF input.id = OrphanID /\ input.targets > 0 THEN "active-targets"
    ELSE IF input.id = OrphanID /\ input.requests > 0 THEN "above-threshold"
    ELSE IF input.id = OffhoursID /\ input.offhours = "no" THEN "not-off-hours"
    ELSE IF input.id = OffhoursID /\ input.offhours_requests > OffhoursThreshold THEN "above-threshold"
    ELSE "none"

Signal(input) ==
    IF RequiredUnknown(input) # "none" THEN "unknown"
    ELSE IF NoMatchReason(input) # "none" THEN "no-match"
    ELSE IF input.protection = "enabled" \/ input.retention = "enabled" THEN "blocked"
    ELSE IF input.quote = "missing" \/ input.quote = "unknown" THEN "unknown"
    ELSE "match"

Decision(input) ==
    IF Signal(input) = "unknown" THEN "unknown"
    ELSE IF Signal(input) = "no-match" THEN "no-match"
    ELSE IF Signal(input) = "blocked" THEN "blocked"
    ELSE IF input.price_hours = -1 THEN "unknown"
    ELSE IF input.price_hours < -1 THEN "unknown"
    ELSE IF input.quote = "unpriced" THEN "unpriced"
    ELSE IF input.quote = NoAuthority \/ input.quote = CallerMintedRate THEN "unpriced"
    ELSE IF input.amount < 0 THEN "unknown"
    ELSE "priced"

IdentityConflict(input) ==
    \E index \in 1..Len(Calls) :
        Calls[index] # input /\
        Calls[index].id = input.id /\ Calls[index].subject = input.subject

SharedEvidenceConflict(input) ==
    input.subject # "" /\ input.evidence # "" /\
    \E index \in 1..Len(Calls) :
        Calls[index].evidence = input.evidence /\
        (Calls[index].id # input.id \/ Calls[index].subject # input.subject)

Outcome(input) ==
    IF IdentityConflict(input) THEN "unknown"
    ELSE IF SharedEvidenceConflict(input) /\ (Decision(input) \in {"priced", "unpriced", "blocked"})
    THEN "unknown" ELSE Decision(input)

Remediation(input) ==
    IF Outcome(input) = "priced" \/ Outcome(input) = "unpriced"
    THEN IF input.id = OrphanID THEN "confirm-ownership-then-remove"
         ELSE "confirm-schedule-then-stop"
    ELSE "none"

Result(input) ==
    [id |-> input.id, subject |-> input.subject, evidence |-> input.evidence,
     decision |-> Outcome(input), amount |-> IF Outcome(input) = "priced" THEN input.amount ELSE NoAmount,
     item |-> Outcome(input) \in {"priced", "unpriced", "blocked"},
     remediation |-> Remediation(input), input |-> input]

NoResult == [id |-> "", subject |-> "", evidence |-> "", decision |-> "none",
    amount |-> NoAmount, item |-> FALSE, remediation |-> "none", input |-> OrphanValid]
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = NoAmount

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN LET grouped == \E index \in 1..Len(history) :
            history[index].input = Calls[call] \/
            (Calls[call].subject # "" /\
             history[index].input.id = Calls[call].id /\
             history[index].input.subject = Calls[call].subject)
          IN LET nextHistory == IF grouped THEN history ELSE Append(history, result)
             IN /\ public_result' = result
                /\ consumer_result' = result
                /\ history' = nextHistory
                /\ publication' = IF result.decision = "priced" THEN result.amount ELSE NoAmount
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication = NoAmount

\* The production adapter cannot produce an authoritative quote in this leaf; these
\* caller-created quote markers must stay unpriced regardless of amount fields.
NoCallerRateSavings ==
    /\ \A input \in AllInputs : input.quote = CallerMintedRate =>
        /\ Decision(input) = "unpriced"
        /\ Result(input).amount = NoAmount
    /\ CallerMintedRateDoesNotPublish
    /\ publication = NoAmount

StablePolicyTable ==
    /\ OrphanID # OffhoursID
    /\ OrphanLookback = 14
    /\ OffhoursLookback = 30
    /\ OffhoursThreshold = 10

UnpricedHasNoSavings ==
    /\ \A input \in AllInputs :
        Result(input).decision = "unpriced" =>
            /\ Result(input).amount = NoAmount
    /\ (public_result.decision = "unpriced" => publication = NoAmount)

UnknownAndNoMatchHaveNoSavings ==
    /\ \A input \in AllInputs :
        Result(input).decision \in {"unknown", "no-match", "unpriced"} =>
            /\ Result(input).amount = NoAmount
            /\ ~Result(input).item
            /\ Result(input).remediation = "none"
    /\ (public_result.decision \in {"unknown", "no-match", "unpriced"} => publication = NoAmount)

CallerRateAuthorityBoundary ==
    \A input \in AllInputs :
        input.quote = CallerMintedRate =>
            /\ Decision(input) = "unpriced"
            /\ Result(input).decision = "unpriced"
            /\ Result(input).amount = NoAmount

PricedRequiresProvenQuantity ==
    \A input \in AllInputs :
        Result(input).decision = "priced" =>
            /\ input.quote = "priced"
            /\ input.price_hours >= 0
            /\ Result(input).amount = input.amount
            /\ Result(input).amount >= 0

ThresholdEitherSide ==
    /\ Result(OffhoursBelow).decision = "unpriced"
    /\ Result(OffhoursExact).decision = "unpriced"
    /\ Result(OffhoursExact).input.offhours_requests = OffhoursThreshold
    /\ Result(OffhoursAbove).decision = "no-match"
    /\ Result(OffhoursAbove).amount = NoAmount

ProtectionBlocksCleanup ==
    /\ Result(OffhoursProtected).decision = "blocked"
    /\ Result(OffhoursProtected).amount = NoAmount
    /\ Result(OffhoursProtected).remediation = "none"

RetentionBlocksCleanup ==
    /\ Result(OffhoursRetained).decision = "blocked"
    /\ Result(OffhoursRetained).amount = NoAmount
    /\ Result(OffhoursRetained).remediation = "none"

MissingEvidenceIsUnknown ==
    /\ \A input \in {OffhoursMissingOffhours, OffhoursMissingRequests,
         OrphanUnknownSource, OffhoursUnknownSource,
         OrphanMissingDependency, OrphanPartialDependency,
         OffhoursMissingDependency, OffhoursPartialDependency} :
        /\ Result(input).decision = "unknown"
        /\ Result(input).amount = NoAmount
        /\ ~Result(input).item

WrongProvenanceAndKindRejected ==
    /\ \A input \in {OrphanWrongProvenance, OffhoursWrongProvenance,
         OrphanWrongKind, OffhoursWrongKind} :
        /\ Result(input).decision = "unknown" \/ Result(input).decision = "no-match"
        /\ Result(input).amount = NoAmount
        /\ ~Result(input).item

MissingProvenanceAndKindAreUnknown ==
    /\ \A input \in {OrphanMissingProvenance, OffhoursMissingProvenance,
         OrphanMissingKind, OffhoursMissingKind} :
        /\ Result(input).decision = "unknown"
        /\ Result(input).amount = NoAmount
        /\ ~Result(input).item

SharedEvidenceConflictHasNoSavings ==
    /\ Decision(CrossOrphan) = "unpriced"
    /\ Decision(CrossOffhours) = "unpriced"
    /\ (Scenario = "conflict" =>
        \A input \in {CrossOrphan, CrossOffhours} :
            /\ Result(input).decision = "unknown"
            /\ Result(input).amount = NoAmount
            /\ ~Result(input).item
            /\ Result(input).remediation = "none")

IdentityScenarios == {"identity-nomatch-forward", "identity-nomatch-reverse",
    "identity-unknown-forward", "identity-unknown-reverse"}

IdentityConflictHasNoSavings ==
    /\ Decision(OffhoursValid) = "unpriced"
    /\ Decision(OffhoursActive) = "no-match"
    /\ Decision(SameIdentityUnknown) = "unknown"
    /\ (Scenario \in IdentityScenarios =>
        \A input \in {OffhoursValid, OffhoursActive, SameIdentityUnknown} :
            /\ IdentityConflict(input)
            /\ Result(input).decision = "unknown"
            /\ Result(input).amount = NoAmount
            /\ ~Result(input).item
            /\ Result(input).remediation = "none")

ProcessedCalls == IF phase = "done" THEN call ELSE call - 1

HistoryMatchesCalls ==
    /\ Len(history) <= ProcessedCalls
    /\ (ProcessedCalls = 0 => /\ Len(history) = 0
                             /\ public_result = NoResult)
    /\ (ProcessedCalls > 0 => /\ public_result = Result(Calls[ProcessedCalls])
                             /\ consumer_result = public_result)
    /\ \A index \in 1..Len(history) :
         \E callIndex \in 1..ProcessedCalls : history[index] = Result(Calls[callIndex])
    /\ \A first \in 1..Len(history), second \in 1..Len(history) :
         first # second => history[first].input # history[second].input

ConsumerBoundaryMatchesPublic == consumer_result = public_result

NoStaleSuccessfulResult ==
    /\ (public_result.decision = "priced" => publication = public_result.amount)
    /\ (public_result.decision # "priced" => publication = NoAmount)
    /\ publication = NoAmount
    /\ public_result.decision # "priced"

RECURSIVE SeenBefore(_, _, _, _)
SeenBefore(results, id, subject, current) ==
    IF current = 0 THEN FALSE
    ELSE IF results[current].item /\ results[current].id = id /\ results[current].subject = subject
         THEN TRUE
         ELSE SeenBefore(results, id, subject, current - 1)

RECURSIVE UniquePricedTotalFrom(_, _)
UniquePricedTotalFrom(results, index) ==
    IF index = 0 THEN 0
    ELSE LET result == results[index]
         IN (IF result.decision = "priced" /\
                   ~SeenBefore(results, result.id, result.subject, index - 1)
             THEN result.amount ELSE 0) + UniquePricedTotalFrom(results, index - 1)

UniquePricedTotal(results) == UniquePricedTotalFrom(results, Len(results))

RECURSIVE AllPricedTotalFrom(_, _)
AllPricedTotalFrom(results, index) ==
    IF index = 0 THEN 0
    ELSE (IF results[index].decision = "priced" THEN results[index].amount ELSE 0)
         + AllPricedTotalFrom(results, index - 1)

RECURSIVE AllCallPricedTotalFrom(_)
AllCallPricedTotalFrom(index) ==
    IF index = 0 THEN 0
    ELSE (IF Result(Calls[index]).decision = "priced"
          THEN Result(Calls[index]).amount ELSE 0) + AllCallPricedTotalFrom(index - 1)

AllCallPricedTotal == AllCallPricedTotalFrom(Len(Calls))

OneItemPerSubjectAndID ==
    /\ \A first \in 1..Len(history), second \in 1..Len(history) :
         first # second =>
            ~(history[first].item /\ history[second].item /\
              history[first].id = history[second].id /\
              history[first].subject = history[second].subject)

CallerMintedRateDoesNotPublish ==
    /\ NoAuthority = "catalog-unavailable"
    /\ OrphanValid.quote = CallerMintedRate
    /\ OffhoursValid.quote = CallerMintedRate
    /\ Decision(OrphanValid) = "unpriced"
    /\ Decision(OffhoursValid) = "unpriced"
    /\ Result(OrphanValid).amount = NoAmount
    /\ Result(OffhoursValid).amount = NoAmount
    /\ UniquePricedTotal(<<Result(OrphanValid), Result(OffhoursValid)>>) = 0

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].id = OrphanID
    /\ history[1].decision = "unpriced"
    /\ history[1].amount = NoAmount
    /\ history[2].id = OffhoursID
    /\ history[2].decision = "unpriced"
    /\ history[2].amount = NoAmount
    /\ UniquePricedTotal(history) = 0
    /\ AllPricedTotalFrom(history, Len(history)) = 0
    /\ AllCallPricedTotal = 0
    /\ consumer_result = history[2]
    /\ publication = NoAmount

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].decision = "unpriced"
    /\ history[2].decision = "unknown"
    /\ history[2].amount = NoAmount
    /\ history[3].decision = "no-match"
    /\ history[3].input.active
    /\ history[3].amount = NoAmount
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = NoAmount

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 5
    /\ history[1].decision = "unpriced"
    /\ history[2].decision = "unpriced"
    /\ history[3].decision = "no-match"
    /\ history[4].decision = "blocked"
    /\ history[4].remediation = "none"
    /\ history[5].decision = "blocked"
    /\ history[5].remediation = "none"
    /\ consumer_result = history[5]
    /\ publication = NoAmount

ScopeProvenanceKindWitness ==
    /\ Scenario = "scope-provenance-kind"
    /\ phase = "done"
    /\ Len(history) = 12
    /\ \A index \in 1..12 : history[index].decision = "unknown" \/ history[index].decision = "no-match"
    /\ \A index \in 1..12 : history[index].amount = NoAmount /\ ~history[index].item
    /\ publication = NoAmount

MissingWitness ==
    /\ Scenario = "missing"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ \A index \in 1..4 : history[index].decision = "unknown"
    /\ UniquePricedTotal(history) = 0
    /\ AllCallPricedTotal = 0
    /\ publication = NoAmount

ConflictWitness ==
    /\ Scenario = "conflict"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].decision = "unknown"
    /\ history[2].decision = "unknown"
    /\ UniquePricedTotal(history) = 0
    /\ AllCallPricedTotal = 0
    /\ consumer_result = history[2]
    /\ publication = NoAmount

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedMissing == ~MissingWitness
NotReachedScopeProvenanceKind == ~ScopeProvenanceKindWitness
NotReachedConflict == ~ConflictWitness

IdentityWitness(first, second) ==
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1].input = first
    /\ history[1].decision = "unknown"
    /\ history[1].amount = NoAmount
    /\ ~history[1].item
    /\ consumer_result.input = second
    /\ consumer_result.decision = "unknown"
    /\ UniquePricedTotal(history) = 0
    /\ AllCallPricedTotal = 0
    /\ publication = NoAmount

IdentityNoMatchForwardWitness ==
    /\ Scenario = "identity-nomatch-forward"
    /\ IdentityWitness(OffhoursValid, OffhoursActive)

IdentityNoMatchReverseWitness ==
    /\ Scenario = "identity-nomatch-reverse"
    /\ IdentityWitness(OffhoursActive, OffhoursValid)

IdentityUnknownForwardWitness ==
    /\ Scenario = "identity-unknown-forward"
    /\ IdentityWitness(OffhoursValid, SameIdentityUnknown)

IdentityUnknownReverseWitness ==
    /\ Scenario = "identity-unknown-reverse"
    /\ IdentityWitness(SameIdentityUnknown, OffhoursValid)

NotReachedIdentityNoMatchForward == ~IdentityNoMatchForwardWitness
NotReachedIdentityNoMatchReverse == ~IdentityNoMatchReverseWitness
NotReachedIdentityUnknownForward == ~IdentityUnknownForwardWitness
NotReachedIdentityUnknownReverse == ~IdentityUnknownReverseWitness
====
