---- MODULE AssessmentWec203 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "conflict"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec203"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"legacy-gap", "burstable-premium"}
Families == {"general", "compute", "memory", "burstable"}
Generations == {"legacy", "current"}
Exclusions == {"none", "protection", "retention"}

(*
 * Scaled money arithmetic, matching wec203_core.rs: one currency unit at the
 * MONEY_SCALE of 10_000_000_000. Missing evidence is Missing, never zero.
 *)
Missing == -1
Scale == 10000000000
Threshold == Scale
RequiredLookback == 720
MillisPerHour == 3600000
WindowMillis == RequiredLookback * MillisPerHour

Input(check, subject, family, gen, windowMs, legacy, target, hours, creditHours, creditCharge, exclusion) ==
    [check |-> check, subject |-> subject, family |-> family, gen |-> gen, windowMs |-> windowMs,
     legacy |-> legacy, target |-> target, hours |-> hours,
     creditHours |-> creditHours, creditCharge |-> creditCharge, exclusion |-> exclusion]

(* 500 billed hours at $0.133 vs $0.096: total costs $66.50 and $48.00. *)
LegacyFull ==
    Input("legacy-gap", "legacy-a", "general", "legacy", WindowMillis, (665 * Scale) \div 10, (480 * Scale) \div 10,
          500 * Scale, Missing, Missing, "none")
LegacyNoTarget ==
    Input("legacy-gap", "legacy-b", "general", "legacy", WindowMillis, (665 * Scale) \div 10, Missing,
          500 * Scale, Missing, Missing, "none")
LegacyNoWindow ==
    Input("legacy-gap", "legacy-c", "general", "legacy", Missing, (665 * Scale) \div 10, (480 * Scale) \div 10,
          500 * Scale, Missing, Missing, "none")
LegacyProtected ==
    Input("legacy-gap", "legacy-protected", "general", "legacy", WindowMillis, (665 * Scale) \div 10, (480 * Scale) \div 10,
          500 * Scale, Missing, Missing, "protection")
LegacyConflict ==
    Input("legacy-gap", "legacy-a", "general", "legacy", WindowMillis, (665 * Scale) \div 10, (480 * Scale) \div 10,
          499 * Scale, Missing, Missing, "none")
(* The policy adapter has no authoritative subject/period-bound CUR line item.
 * Current-generation burstable inputs therefore remain unpriced, even when
 * callers supply plausible positive credit hours and charges. *)
BurstableFull ==
    Input("burstable-premium", "burst-a", "burstable", "current", WindowMillis, Missing, Missing,
          Missing, Missing, Missing, "none")
BurstCallerQuote ==
    Input("burstable-premium", "burst-b", "burstable", "current", WindowMillis, Missing, Missing,
          Missing, 40 * Scale, 2 * Scale, "none")
BurstableRetained ==
    Input("burstable-premium", "burstable", "current", WindowMillis, Missing, Missing,
          Missing, Missing, Missing, "retention")
(* At 720 hours the $1 total-cost delta exactly meets threshold; one scaled
 * total-cost unit less falls below threshold. *)
BoundaryExact ==
    Input("legacy-gap", "boundary-exact", "general", "legacy", WindowMillis, 2 * Scale, Scale,
          720 * Scale, Missing, Missing, "none")
BoundaryBelow ==
    Input("legacy-gap", "boundary-below", "general", "legacy", WindowMillis, 2 * Scale - 1, Scale,
          720 * Scale, Missing, Missing, "none")
AllInputs == {LegacyFull, LegacyNoTarget, LegacyNoWindow, LegacyProtected, LegacyConflict,
              BurstableFull, BurstCallerQuote, BurstableRetained, BoundaryExact, BoundaryBelow}

Eligible(input) ==
    CASE input.check = "legacy-gap" -> input.family = "general" /\ input.gen = "legacy"
      [] input.check = "burstable-premium" -> input.family = "burstable"
      [] OTHER -> FALSE

Excluded(input) == input.exclusion # "none"

WindowOk(input) ==
    input.windowMs # Missing /\ input.windowMs >= 0
        /\ input.windowMs % MillisPerHour = 0
        /\ input.windowMs \div MillisPerHour >= RequiredLookback

LegacyKnown(input) ==
    /\ WindowOk(input)
    /\ input.hours # Missing /\ input.hours >= 0
    /\ input.hours <= (input.windowMs \div MillisPerHour) * Scale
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

PricedSavings(input) ==
    IF Classify(input) = "priced"
    THEN IF input.check = "legacy-gap" THEN LegacyDelta(input) ELSE input.creditCharge
    ELSE 0

Guidance(input) ==
    IF Classify(input) = "priced"
    THEN IF input.check = "legacy-gap" THEN "resize" ELSE "right-size"
    ELSE ""

(* The fixed 720-hour window is the only evidence period authorized for a
 * monthly recommendation. In particular, this amount cannot be called annual. *)
CanPublishForPeriod(input, period) ==
    Classify(input) = "priced" /\ period = "monthly" /\ input.windowMs = WindowMillis

Result(input) ==
    [check |-> input.check,
     classification |-> Classify(input),
     savings |-> PricedSavings(input),
     guidance |-> Guidance(input),
     billingPeriod |-> IF Classify(input) = "priced" THEN "monthly" ELSE "unknown",
     input |-> input]

NoResult ==
    [check |-> "none", classification |-> "not-eligible", savings |-> 0,
     guidance |-> "", billingPeriod |-> "unknown",
     input |-> Input("none", "none", "general", "legacy", 0, 0, 0, 0, 0, 0, "none")]

Calls ==
    CASE Scenario = "happy" -> <<LegacyFull, BurstableFull>>
      [] Scenario = "failure" -> <<LegacyFull, LegacyNoTarget, LegacyNoWindow>>
      [] Scenario = "edge" -> <<BoundaryExact, BoundaryBelow, BurstCallerQuote, BurstCallerQuote, LegacyProtected, BurstableRetained>>
      [] Scenario = "conflict" -> <<LegacyFull, LegacyConflict>>
RecoveryCalls == <<LegacyFull>>
CurrentCalls == IF recovering THEN RecoveryCalls ELSE Calls
InputCallLimit == Len(CurrentCalls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
RECURSIVE PricedAmounts(_)
PricedAmounts(results) ==
    IF Len(results) = 0 THEN <<>>
    ELSE IF Head(results).classification = "priced"
         THEN Append(<<Head(results).savings>>, PricedAmounts(Tail(results)))
         ELSE PricedAmounts(Tail(results))

SameSubject(left, right) == left.check = right.check /\ left.subject = right.subject
DuplicateSeen(input, seen) == \E i \in 1..Len(seen) : SameSubject(input, seen[i])
ExactSeen(input, seen) == \E i \in 1..Len(seen) : input = seen[i]
ConflictingSeen(input, seen) == DuplicateSeen(input, seen) /\ ~ExactSeen(input, seen)

VARIABLES phase, call, seen, staged, public_result, consumer_result, history, publication, batchAccepted, recovering
vars == <<phase, call, seen, staged, public_result, consumer_result, history, publication, batchAccepted, recovering>>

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

ScanUnique ==
    /\ phase = "ready"
    /\ call \in 1..InputCallLimit
    /\ ~DuplicateSeen(CurrentCalls[call], seen)
    /\ seen' = Append(seen, CurrentCalls[call])
    /\ staged' = Append(staged, Result(CurrentCalls[call]))
    /\ call' = call + 1
    /\ UNCHANGED <<phase, public_result, consumer_result, history, publication, batchAccepted, recovering>>

SkipExactDuplicate ==
    /\ phase = "ready"
    /\ call \in 1..InputCallLimit
    /\ ExactSeen(CurrentCalls[call], seen)
    /\ call' = call + 1
    /\ UNCHANGED <<phase, seen, staged, public_result, consumer_result, history, publication, batchAccepted, recovering>>

RejectConflict ==
    /\ phase = "ready"
    /\ Scenario = "conflict"
    /\ ~recovering
    /\ call \in 1..InputCallLimit
    /\ ConflictingSeen(CurrentCalls[call], seen)
    /\ phase' = "rejected"
    /\ batchAccepted' = FALSE
    /\ public_result' = NoResult
    /\ consumer_result' = NoResult
    /\ history' = <<>>
    /\ publication' = <<>>
    /\ call' = call + 1
    /\ UNCHANGED <<seen, staged, recovering>>

CommitBatch ==
    /\ phase = "ready"
    /\ call = InputCallLimit + 1
    /\ phase' = "accepted"
    /\ batchAccepted' = TRUE
    /\ history' = staged
    /\ public_result' = IF Len(staged) = 0 THEN NoResult ELSE staged[Len(staged)]
    /\ consumer_result' = IF Len(staged) = 0 THEN NoResult ELSE staged[Len(staged)]
    /\ publication' = PricedAmounts(staged)
    /\ UNCHANGED <<call, seen, staged, recovering>>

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

Terminal ==
    /\ phase = "accepted"
    /\ UNCHANGED vars

Next == ScanUnique \/ SkipExactDuplicate \/ RejectConflict \/ CommitBatch \/ StartRecovery \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "accepted", "rejected"}
    /\ call \in 1..(InputCallLimit + 1)
    /\ seen \in Seq(AllInputs)
    /\ staged \in Seq(ResultDomain)
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = (IF Scenario = "conflict" THEN 2 ELSE InputCallLimit)
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= InputCallLimit
    /\ publication \in Seq({0, Threshold, 2 * Scale, (185 * Scale) \div 10})
    /\ batchAccepted \in BOOLEAN
    /\ recovering \in BOOLEAN

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\     Classify(LegacyFull) = "priced"
    /\ Classify(BurstableFull) = "not-assessed"
    /\ Classify(BurstCallerQuote) = "not-assessed"
    /\ PricedSavings(BurstableFull) = 0
    /\ PricedSavings(BurstCallerQuote) = 0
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

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0 /\ Guidance(input) = ""
    /\ Classify(LegacyNoTarget) = "not-assessed"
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
        Classify(input) = "priced" =>
            PricedSavings(input) =
                (IF input.check = "legacy-gap" THEN LegacyDelta(input) ELSE input.creditCharge)

DuplicateEvidenceOneItemPerID ==
    /\ (Scenario = "edge" /\ phase = "accepted" => Len(Calls) = 6
        /\ Calls[3] = Calls[4] /\ Len(seen) = 5 /\ Len(staged) = 5
        /\ Len(history) = 5
        /\\ history = <<Result(BoundaryExact), Result(BoundaryBelow),
                       Result(BurstCallerQuote), Result(LegacyProtected),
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
    /\ (phase = "rejected" => consumer_result = NoResult /\ publication = <<>>)
    /\ (phase = "accepted" => consumer_result = public_result)

NoPeriodRelabeling ==
    /\ CanPublishForPeriod(LegacyFull, "monthly")
    /\ ~CanPublishForPeriod(LegacyFull, "annual")
    /\ ~CanPublishForPeriod(BurstableFull, "monthly")
    /\ ~CanPublishForPeriod(BurstableFull, "annual")
    /\ \A input \in AllInputs :
        Result(input).billingPeriod =
            IF Classify(input) = "priced" THEN "monthly" ELSE "unknown"
    /\ \A i \in 1..Len(history) :
        history[i].billingPeriod # "annual"
    /\ \A input \in AllInputs :
        CanPublishForPeriod(input, "annual") = FALSE
NoUnverifiedPublication ==
    /\ publication = PricedAmounts(history)
    /\ (phase \in {"ready", "rejected"} => publication = <<>>)
    /\ (phase = "accepted" =>
        (public_result.classification = "priced" =>
            Len(publication) > 0 /\ publication[Len(publication)] = public_result.savings))

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "accepted"
    /\ call = InputCallLimit + 1
    /\ Len(history) = 2
    /\ history[1] = Result(LegacyFull)
    /\ history[1].check = "legacy-gap"
    /\ history[1].classification = "priced"
    /\ history[1].savings = (185 * Scale) \div 10
    /\ history[2] = Result(BurstableFull)
    /\ history[2].check = "burstable-premium"
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<(185 * Scale) \\div 10>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "accepted"
    /\ call = InputCallLimit + 1
    /\ Len(history) = 3
    /\ history[1].classification = "priced"
    /\ history[1].savings = (185 * Scale) \div 10
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<(185 * Scale) \div 10>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "accepted"
    /\ call = InputCallLimit + 1
    /\ Len(history) = 5
    /\ history[1] = Result(BoundaryExact)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ history[2] = Result(BoundaryBelow)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ history[3] = Result(BurstCallerQuote)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4].classification = "excluded"
    /\ history[4].guidance = ""
    /\ history[5].classification = "excluded"
    /\ history[5].guidance = ""
    /\ public_result = history[5]
    /\ consumer_result = history[5]
    /\ publication = <<Threshold>>

ConflictWitness ==
    /\ Scenario = "conflict"
    /\ phase = "accepted"
    /\ recovering
    /\ batchAccepted
    /\ history = <<Result(LegacyFull)>>
    /\ publication = <<(185 * Scale) \div 10>>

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
