---- MODULE AssessmentWec203 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "conflict", "annual"}
ASSUME Scenario \in Scenarios

VARIABLES phase, call, seen, staged, public_result, consumer_result, history, publication, batchAccepted, recovering, projectionError
vars == <<phase, call, seen, staged, public_result, consumer_result, history, publication, batchAccepted, recovering, projectionError>>
AssessmentID == "aws-inventory-v2-aiwec203"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"legacy-gap", "burstable-premium"}
Families == {"general", "compute", "memory", "burstable"}
Generations == {"legacy", "current"}
Exclusions == {"none", "protection", "retention"}

Missing == -1
Scale == 100
Threshold == Scale
RequiredLookback == 720

Input(check, subject, family, gen, size, targetKind, targetSize, windowHours, windowRemainderMs, legacy, target, hours, creditHours, creditCharge, exclusion) ==
    [check |-> check, subject |-> subject, family |-> family, gen |-> gen, size |-> size,
     targetKind |-> targetKind, targetSize |-> targetSize, windowHours |-> windowHours,
     windowRemainderMs |-> windowRemainderMs,
     legacy |-> legacy, target |-> target, hours |-> hours,
     creditHours |-> creditHours, creditCharge |-> creditCharge, exclusion |-> exclusion,
     requestedPeriod |-> "monthly"]

LegacyFull ==
    Input("legacy-gap", "legacy-a", "general", "legacy", "large", "current-general", "large", RequiredLookback, 0, 6650, 4800,
          500 * Scale, Missing, Missing, "none")
LegacyNoTarget ==
    Input("legacy-gap", "legacy-b", "general", "legacy", "large", "missing", "missing", 720, 0, 6650, Missing,
          500 * Scale, Missing, Missing, "none")
LegacyNoWindow ==
    Input("legacy-gap", "legacy-c", "general", "legacy", "large", "current-general", "large", Missing, 0, 6650, 4800,
          500 * Scale, Missing, Missing, "none")
LegacyProtected ==
    Input("legacy-gap", "legacy-protected", "general", "legacy", "large", "current-general", "large", 720, 0, 6650, 4800,
          500 * Scale, Missing, Missing, "protection")
LegacyConflict ==
    Input("legacy-gap", "legacy-a", "general", "legacy", "large", "current-general", "large", 720, 0, 6650, 4800,
          499 * Scale, Missing, Missing, "none")
BurstableFull ==
    Input("burstable-premium", "burst-a", "burstable", "current", "small", "missing", "missing", 720, 0, Missing, Missing,
          Missing, Missing, Missing, "none")
BurstCallerQuote ==
    Input("burstable-premium", "burst-b", "burstable", "current", "small", "missing", "missing", 720, 0, Missing, Missing,
          Missing, 40 * Scale, 2 * Scale, "none")
BurstableRetained ==
    Input("burstable-premium", "burstable", "burstable", "current", "small", "missing", "missing", 720, 0, Missing, Missing,
          Missing, Missing, Missing, "retention")
BoundaryExact ==
    Input("legacy-gap", "boundary-exact", "general", "legacy", "large", "current-general", "large", 720, 0, 200, 100,
          720 * Scale, Missing, Missing, "none")
BoundaryBelow ==
    Input("legacy-gap", "boundary-below", "general", "legacy", "large", "current-general", "large", 720, 0, 199, 100,
          720 * Scale, Missing, Missing, "none")
LegacyWrongSize == [LegacyFull EXCEPT !.subject = "legacy-wrong-size", !.targetSize = "medium"]
LegacyWrongType == [LegacyFull EXCEPT !.subject = "legacy-wrong-type", !.targetKind = "current-burstable"]
AnnualRequest == [LegacyFull EXCEPT !.requestedPeriod = "annual"]
AllInputs == {LegacyFull, LegacyNoTarget, LegacyNoWindow, LegacyProtected, LegacyConflict,
              BurstableFull, BurstCallerQuote, BurstCallerQuoteAtThreshold, BurstableRetained, BoundaryExact, BoundaryBelow,
              LegacyWrongSize, LegacyWrongType, AnnualRequest}

TargetMatches(input) ==
    input.targetKind = "current-general" /\ input.targetSize = input.size

Eligible(input) ==
    CASE input.check = "legacy-gap" -> input.family = "general" /\ input.gen = "legacy"
      [] input.check = "burstable-premium" -> input.family = "burstable"
      [] OTHER -> FALSE

Excluded(input) == input.exclusion # "none"

WindowOk(input) ==
    input.windowHours # Missing /\ input.windowRemainderMs = 0
        /\ input.windowHours >= RequiredLookback

LegacyKnown(input) ==
    /\ input.targetKind = "current-general"
    /\ input.targetSize = input.size
    /\ WindowOk(input)
    /\ input.hours # Missing /\ input.hours >= 0
    /\     input.hours <= input.windowHours * Scale
    /\ input.legacy # Missing /\ input.legacy >= 0
    /\ input.target # Missing /\ input.target >= 0

BurstableKnown(input) == FALSE

LegacyDelta(input) == input.legacy - input.target

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF Excluded(input) THEN "excluded"
    ELSE IF input.check = "legacy-gap" THEN
        IF ~LegacyKnown(input) THEN "not-assessed"
        ELSE IF LegacyDelta(input) > 0 /\ LegacyDelta(input) >= Threshold
             THEN "priced"
             ELSE "below-threshold"
    ELSE "not-assessed"

CanPublishForPeriod(input, period) ==
    Classify(input) = "priced" /\ period = "monthly"
        /\ input.windowHours = RequiredLookback /\ input.windowRemainderMs = 0

PricedSavings(input) ==
    IF Classify(input) = "priced"
    THEN IF input.check = "legacy-gap" THEN LegacyDelta(input) ELSE input.creditCharge
    ELSE 0

Guidance(input) ==
    IF Classify(input) = "priced"
    THEN IF input.check = "legacy-gap" THEN "resize" ELSE "right-size"
    ELSE ""

ProjectionError(input) ==
    Classify(input) = "priced" /\ ~CanPublishForPeriod(input, input.requestedPeriod)

Result(input) ==
    [check |-> input.check,
     classification |-> Classify(input),
     savings |-> PricedSavings(input),
     guidance |-> Guidance(input),
     billingPeriod |-> IF Classify(input) = "priced" THEN input.requestedPeriod ELSE "unknown",
     input |-> input]

NoResult ==
    [check |-> "none", classification |-> "not-eligible", savings |-> 0,
      guidance |-> "", billingPeriod |-> "unknown",
      input |-> Input("none", "none", "general", "legacy", "missing", "missing", "missing", 0, 0, 0, 0, 0, 0, 0, "none")]

Calls ==
    CASE Scenario = "happy" -> <<LegacyFull, BurstableFull>>
      [] Scenario = "failure" -> <<LegacyFull, LegacyNoTarget, LegacyNoWindow>>
      [] Scenario = "edge" -> <<BoundaryExact, BoundaryBelow, BurstCallerQuote, BurstCallerQuote, BurstCallerQuoteAtThreshold, BurstableFull, LegacyProtected, BurstableRetained>>
      [] Scenario = "conflict" -> <<LegacyFull, LegacyConflict>>
      [] Scenario = "annual" -> <<AnnualRequest>>
RecoveryCalls == <<LegacyFull>>
CurrentCalls(isRecovering) == IF isRecovering THEN RecoveryCalls ELSE Calls
InputCallLimit(isRecovering) == Len(CurrentCalls(isRecovering))
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
RECURSIVE PricedAmounts(_)
PricedAmounts(results) ==
    IF Len(results) = 0 THEN <<>>
    ELSE IF Head(results).classification = "priced"
         THEN <<Head(results).savings>> \o PricedAmounts(Tail(results))
         ELSE PricedAmounts(Tail(results))

SameSubject(left, right) == left.check = right.check /\ left.subject = right.subject
DuplicateSeen(input, prior) == \E i \in 1..Len(prior) : SameSubject(input, prior[i])
ExactSeen(input, prior) == \E i \in 1..Len(prior) : input = prior[i]
ConflictingSeen(input, prior) == DuplicateSeen(input, prior) /\ ~ExactSeen(input, prior)

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ seen = <<>>
    /\ staged = <<>>
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ batchAccepted = FALSE
    /\ recovering = FALSE
    /\ projectionError = FALSE

ScanUnique ==
    /\ phase = "ready"
    /\ call \in 1..InputCallLimit(recovering)
    /\ ~DuplicateSeen(CurrentCalls(recovering)[call], seen)
    /\ seen' = Append(seen, CurrentCalls(recovering)[call])
    /\ IF ProjectionError(CurrentCalls(recovering)[call])
          THEN /\ phase' = "rejected"
               /\ staged' = staged
               /\ call' = call + 1
               /\ batchAccepted' = FALSE
               /\ public_result' = NoResult
               /\ consumer_result' = NoResult
               /\ history' = <<>>
               /\ publication' = <<>>
               /\ projectionError' = TRUE
               /\ UNCHANGED <<recovering>>
          ELSE /\ staged' = Append(staged, Result(CurrentCalls(recovering)[call]))
               /\ call' = call + 1
               /\ UNCHANGED <<phase, public_result, consumer_result, history, publication, batchAccepted, recovering, projectionError>>

SkipExactDuplicate ==
    /\ phase = "ready"
    /\ call \in 1..InputCallLimit(recovering)
    /\ ExactSeen(CurrentCalls(recovering)[call], seen)
    /\ call' = call + 1
    /\ UNCHANGED <<phase, seen, staged, public_result, consumer_result, history, publication, batchAccepted, recovering, projectionError>>

RejectConflict ==
    /\ phase = "ready"
    /\ Scenario = "conflict"
    /\ ~recovering
    /\ call \in 1..InputCallLimit(recovering)
    /\ ConflictingSeen(CurrentCalls(recovering)[call], seen)
    /\ phase' = "rejected"
    /\ batchAccepted' = FALSE
    /\ public_result' = NoResult
    /\ consumer_result' = NoResult
    /\ history' = <<>>
    /\ publication' = <<>>
    /\ projectionError' = FALSE
    /\ call' = call + 1
    /\ UNCHANGED <<seen, staged, recovering>>

CommitBatch ==
    /\ phase = "ready"
    /\ call = InputCallLimit(recovering) + 1
    /\ phase' = "accepted"
    /\ batchAccepted' = TRUE
    /\ history' = staged
    /\ public_result' = IF Len(staged) = 0 THEN NoResult ELSE staged[Len(staged)]
    /\ consumer_result' = IF Len(staged) = 0 THEN NoResult ELSE staged[Len(staged)]
    /\ publication' = PricedAmounts(staged)
    /\ UNCHANGED <<call, seen, staged, recovering, projectionError>>

StartRecovery ==
    /\ phase = "rejected"
    /\ Scenario = "conflict"
    /\ ~recovering
    /\ phase' = "ready"
    /\ recovering' = TRUE
    /\ call' = 1
    /\ seen' = <<>>
    /\ staged' = <<>>
    /\ batchAccepted' = FALSE
    /\ public_result' = NoResult
    /\ consumer_result' = NoResult
    /\ history' = <<>>
    /\ publication' = <<>>
    /\ projectionError' = FALSE

Terminal ==
    /\ (phase = "accepted" \/ (phase = "rejected" /\ Scenario = "annual"))
    /\ UNCHANGED vars

Next == ScanUnique \/ SkipExactDuplicate \/ RejectConflict \/ CommitBatch \/ StartRecovery \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "accepted", "rejected"}
    /\ call \in 1..((IF Scenario = "happy" THEN 2 ELSE IF Scenario = "failure" THEN 3 ELSE IF Scenario = "edge" THEN 8 ELSE IF Scenario = "annual" THEN 1 ELSE 2) + 1)
    /\ seen \in Seq(AllInputs)
    /\ staged \in Seq(ResultDomain)
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = (IF Scenario = "conflict" THEN 2 ELSE IF Scenario = "happy" THEN 2 ELSE IF Scenario = "failure" THEN 3 ELSE IF Scenario = "annual" THEN 1 ELSE 8)
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= (IF Scenario = "happy" THEN 2 ELSE IF Scenario = "failure" THEN 3 ELSE IF Scenario = "edge" THEN 8 ELSE IF Scenario = "annual" THEN 1 ELSE 2)
    /\ publication \in Seq({0, Threshold, 2 * Scale, 1850})
    /\ batchAccepted \in BOOLEAN
    /\ recovering \in BOOLEAN
    /\ projectionError \in BOOLEAN

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\     Classify(LegacyFull) = "priced"
    /\ Classify(BurstableFull) = "not-assessed"
    /\ Classify(BurstCallerQuote) = "not-assessed"
    /\ Classify(BurstCallerQuoteAtThreshold) = "not-assessed"
    /\ PricedSavings(BurstableFull) = 0
    /\ PricedSavings(BurstCallerQuote) = 0
    /\ PricedSavings(BurstCallerQuoteAtThreshold) = 0
    /\ BurstCallerQuote.creditCharge > Threshold
    /\ BurstCallerQuoteAtThreshold.creditCharge = Threshold
    /\ Result(LegacyFull).check = "legacy-gap"
    /\ Result(BurstableFull).check = "burstable-premium"

ThresholdEitherSide ==
    /\ \A input \in AllInputs :
        (Eligible(input) /\ ~Excluded(input) /\ (input.check = "legacy-gap" => LegacyKnown(input))
         /\ (input.check = "burstable-premium" => BurstableKnown(input))
         => (Classify(input) = "priced" <=>
             (IF input.check = "legacy-gap"
              THEN LegacyDelta(input) > 0 /\ LegacyDelta(input) >= Threshold
              ELSE input.creditCharge > 0 /\ input.creditCharge >= Threshold))
            /\ (Classify(input) = "below-threshold" <=> Classify(input) # "priced"))
    /\ Classify(BoundaryExact) = "priced"
    /\ Classify(BoundaryBelow) = "below-threshold"
    /\ PricedSavings(BoundaryExact) = Threshold
    /\ PricedSavings(BoundaryBelow) = 0

TargetTypeAndSizeAreRequired ==
    /\ \A input \in AllInputs :
        Classify(input) = "priced" => TargetMatches(input)
    /\ TargetMatches(LegacyFull)
    /\ ~TargetMatches(LegacyWrongSize)
    /\ ~TargetMatches(LegacyWrongType)
    /\ Classify(LegacyFull) = "priced"
    /\ Classify(LegacyWrongSize) = "not-assessed"
    /\ Classify(LegacyWrongType) = "not-assessed"
    /\ PricedSavings(LegacyWrongSize) = 0
    /\ PricedSavings(LegacyWrongType) = 0

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0 /\ Guidance(input) = ""
    /\ Classify(LegacyNoTarget) = "not-assessed"
    /\ Classify(LegacyWrongSize) = "not-assessed"
    /\ PricedSavings(LegacyWrongSize) = 0
    /\ Classify(LegacyWrongType) = "not-assessed"
    /\ PricedSavings(LegacyWrongType) = 0
    /\ Classify(LegacyNoWindow) = "not-assessed"
    /\ Classify(BurstCallerQuote) = "not-assessed"
    /\ PricedSavings(LegacyNoTarget) = 0
    /\ PricedSavings(LegacyNoWindow) = 0
    /\ PricedSavings(BurstCallerQuote) = 0

ExcludedBlocksGuidance ==
    /\ \A input \in AllInputs :
        Excluded(input) => Classify(input) = "excluded" /\ PricedSavings(input) = 0
                            /\ Guidance(input) = ""
    /\ Classify(LegacyProtected) = "excluded"
    /\ Classify(BurstableRetained) = "excluded"

PricedSavingsEqualsDelta ==
    /\ \A input \in AllInputs :
        (Classify(input) = "priced" =>
            PricedSavings(input) =
                (IF input.check = "legacy-gap" THEN LegacyDelta(input) ELSE input.creditCharge))

DuplicateEvidenceOneItemPerID ==
    /\ (Scenario = "edge" /\ phase = "accepted" => Len(Calls) = 8
        /\ Calls[3] = Calls[4] /\ Len(seen) = 7 /\ Len(staged) = 7
        /\ Len(history) = 7
        /\ history = <<Result(BoundaryExact), Result(BoundaryBelow),
                       Result(BurstCallerQuote), Result(BurstCallerQuoteAtThreshold),
                       Result(BurstableFull), Result(LegacyProtected),
                       Result(BurstableRetained)>>)
    /\ (Scenario = "conflict" /\ phase = "rejected" =>
        ~recovering /\ Calls = <<LegacyFull, LegacyConflict>>
        /\ call = 3 /\ Len(seen) = 1 /\ seen[1] = LegacyFull
        /\ Len(staged) = 1 /\ staged[1] = Result(LegacyFull)
        /\ ~batchAccepted /\ history = <<>> /\ public_result = NoResult
        /\ consumer_result = NoResult /\ publication = <<>>)
    /\ \A i \in 1..Len(history) : history[i].check \in Checks

HistoryMatchesCalls ==
    /\ (phase = "accepted" => history = staged)
    /\ (phase \in {"ready", "rejected"} => history = <<>>)
    /\ (Len(history) = 0 => public_result = NoResult /\ consumer_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)]
        /\ consumer_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (phase = "rejected" => consumer_result = NoResult /\ publication = <<>> /\ history = <<>>)
    /\ (phase = "accepted" => consumer_result = public_result)

NoPeriodRelabeling ==
    /\ CanPublishForPeriod(LegacyFull, "monthly")
    /\ ~CanPublishForPeriod(LegacyFull, "annual")
    /\ ~CanPublishForPeriod(BurstableFull, "monthly")
    /\ ~CanPublishForPeriod(BurstableFull, "annual")
    /\ \A i \in 1..Len(history) : history[i].billingPeriod # "annual"
    /\ \A input \in AllInputs : CanPublishForPeriod(input, "annual") = FALSE
    /\ (Scenario = "annual" => phase # "accepted")
    /\ (Scenario = "annual" /\ phase = "rejected" =>
        ProjectionError(AnnualRequest)
        /\ Result(AnnualRequest).classification = "priced"
        /\ Result(AnnualRequest).savings = 1850
        /\ AnnualRequest.requestedPeriod = "annual"
        /\ projectionError
        /\ call = 2
        /\ seen = <<AnnualRequest>>
        /\ staged = <<>>
        /\ ~batchAccepted
        /\ history = <<>>
        /\ public_result = NoResult
        /\ consumer_result = NoResult
        /\ publication = <<>>)
NoUnverifiedPublication ==
    /\ publication = PricedAmounts(history)
    /\ (phase \in {"ready", "rejected"} => publication = <<>>)
    /\ (phase = "accepted" =>
        (public_result.classification = "priced" =>
            Len(publication) > 0 /\ publication[Len(publication)] = public_result.savings))

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "accepted"
    /\ call = InputCallLimit(recovering) + 1
    /\ Len(history) = 2
    /\ history[1] = Result(LegacyFull)
    /\ history[1].check = "legacy-gap"
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1850
    /\ history[2] = Result(BurstableFull)
    /\ history[2].check = "burstable-premium"
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<1850>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "accepted"
    /\ call = InputCallLimit(recovering) + 1
    /\ Len(history) = 3
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1850
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<1850>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "accepted"
    /\ call = InputCallLimit(recovering) + 1
    /\ Len(history) = 7
    /\ history[1] = Result(BoundaryExact)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ history[2] = Result(BoundaryBelow)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ history[3] = Result(BurstCallerQuote)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(BurstCallerQuoteAtThreshold)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(BurstableFull)
    /\ history[5].classification = "not-assessed"
    /\ history[5].savings = 0
    /\ history[6].classification = "excluded"
    /\ history[6].guidance = ""
    /\ history[7].classification = "excluded"
    /\ history[7].guidance = ""
    /\ public_result = history[7]
    /\ consumer_result = history[7]
    /\ publication = <<Threshold>>

ConflictWitness ==
    /\ Scenario = "conflict"
    /\ phase = "accepted"
    /\ recovering
    /\ batchAccepted
    /\ history = <<Result(LegacyFull)>>
    /\ publication = <<1850>>

ConflictRejectedWitness ==
    /\ Scenario = "conflict"
    /\ phase = "rejected"
    /\ ~recovering
    /\ Calls = <<LegacyFull, LegacyConflict>>
    /\ call = 3
    /\ seen = <<LegacyFull>>
    /\ staged = <<Result(LegacyFull)>>
    /\ ~batchAccepted
    /\ history = <<>>
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedConflict == ~ConflictWitness
NotReachedConflictRejected == ~ConflictRejectedWitness
====
