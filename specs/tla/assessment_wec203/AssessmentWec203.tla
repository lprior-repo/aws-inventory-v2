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

Input(check, family, gen, windowMs, legacy, target, hours, creditHours, creditCharge, exclusion) ==
    [check |-> check, family |-> family, gen |-> gen, windowMs |-> windowMs,
     legacy |-> legacy, target |-> target, hours |-> hours,
     creditHours |-> creditHours, creditCharge |-> creditCharge, exclusion |-> exclusion]

(* 500 billed hours at $0.133 vs $0.096: total costs $66.50 and $48.00. *)
LegacyFull ==
    Input("legacy-gap", "general", "legacy", WindowMillis, (665 * Scale) \div 10, (480 * Scale) \div 10,
          500 * Scale, Missing, Missing, "none")
LegacyNoTarget ==
    Input("legacy-gap", "general", "legacy", WindowMillis, (665 * Scale) \div 10, Missing,
          500 * Scale, Missing, Missing, "none")
LegacyNoWindow ==
    Input("legacy-gap", "general", "legacy", Missing, (665 * Scale) \div 10, (480 * Scale) \div 10,
          500 * Scale, Missing, Missing, "none")
LegacyProtected ==
    Input("legacy-gap", "general", "legacy", WindowMillis, (665 * Scale) \div 10, (480 * Scale) \div 10,
          500 * Scale, Missing, Missing, "protection")
LegacyConflict ==
    Input("legacy-gap", "general", "legacy", WindowMillis, (665 * Scale) \div 10, (480 * Scale) \div 10,
          499 * Scale, Missing, Missing, "none")
(* 2,400 billed CPU credits / 60 = 40 vCPU-hours; CUR charge is $2. *)
BurstableFull ==
    Input("burstable-premium", "burstable", "current", WindowMillis, Missing, Missing,
          Missing, 40 * Scale, 2 * Scale, "none")
BurstableRetained ==
    Input("burstable-premium", "burstable", "current", WindowMillis, Missing, Missing,
          Missing, 40 * Scale, 2 * Scale, "retention")
(* At 720 hours the $1 total-cost delta exactly meets threshold; one scaled
 * total-cost unit less falls below threshold. *)
BoundaryExact ==
    Input("legacy-gap", "general", "legacy", WindowMillis, 2 * Scale, Scale,
          720 * Scale, Missing, Missing, "none")
BoundaryBelow ==
    Input("legacy-gap", "general", "legacy", WindowMillis, 2 * Scale - 1, Scale,
          720 * Scale, Missing, Missing, "none")
AllInputs == {LegacyFull, LegacyNoTarget, LegacyNoWindow, LegacyProtected, LegacyConflict,
              BurstableFull, BurstableRetained, BoundaryExact, BoundaryBelow}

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

BurstableKnown(input) ==
    /\ WindowOk(input)
    /\ input.creditHours # Missing /\ input.creditHours >= 0
    /\ input.creditHours <= (input.windowMs \div MillisPerHour) * Scale
    /\ input.creditCharge # Missing /\ input.creditCharge >= 0

LegacyDelta(input) == input.legacy - input.target

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF Excluded(input) THEN "excluded"
    ELSE IF input.check = "legacy-gap" THEN
        IF ~LegacyKnown(input) THEN "not-assessed"
        ELSE IF LegacyDelta(input) > 0 /\ LegacyDelta(input) >= Threshold
             THEN "priced"
             ELSE "below-threshold"
    ELSE
        IF ~BurstableKnown(input) THEN "not-assessed"
        ELSE IF input.creditCharge > 0 /\ input.creditCharge >= Threshold
             THEN "priced"
             ELSE "below-threshold"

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
     input |-> Input("none", "general", "legacy", 0, 0, 0, 0, 0, 0, "none")]

Calls ==
    CASE Scenario = "happy" -> <<LegacyFull, BurstableFull>>
      [] Scenario = "failure" -> <<LegacyFull, LegacyNoTarget, LegacyNoWindow>>
      [] Scenario = "edge" -> <<BoundaryExact, BoundaryBelow, BurstableFull, BurstableFull, LegacyProtected, BurstableRetained>>
      [] Scenario = "conflict" -> <<LegacyFull, LegacyConflict>>
UniqueCalls ==
    IF Scenario = "edge" THEN <<BoundaryExact, BoundaryBelow, BurstableFull, LegacyProtected, BurstableRetained>>
    ELSE IF Scenario = "conflict" THEN <<>>
    ELSE Calls
CallLimit == Len(UniqueCalls)
InputCallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication, batchAccepted
vars == <<phase, call, public_result, consumer_result, history, publication, batchAccepted>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = IF Scenario = "conflict" THEN "done" ELSE "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ batchAccepted = Scenario # "conflict"

Evaluate ==
    /\ phase = "ready"
    /\ CallLimit > 0
    /\ call \in 1..CallLimit
    /\ LET result == Result(UniqueCalls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN Append(publication, result.savings)
                            ELSE publication
    /\ batchAccepted' = batchAccepted
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ (CallLimit = 0 => call = 1)
    /\ (CallLimit > 0 => call \in 1..CallLimit)
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = InputCallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in Seq({0, Threshold, 2 * Scale, (185 * Scale) \div 10})
    /\ batchAccepted \in BOOLEAN

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(LegacyFull) = "priced"
    /\ Classify(BurstableFull) = "priced"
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
    /\ PricedSavings(LegacyNoTarget) = 0
    /\ PricedSavings(LegacyNoWindow) = 0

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
    /\ (Scenario = "edge" => Len(Calls) = 6 /\ Calls[3] = Calls[4]
        /\ Len(UniqueCalls) = 5 /\ Len(history) = 5
        /\ history = <<Result(BoundaryExact), Result(BoundaryBelow),
                       Result(BurstableFull), Result(LegacyProtected),
                       Result(BurstableRetained)>>)
    /\ (Scenario = "edge" => publication = <<Threshold, 2 * Scale>>)
    /\ (Scenario = "conflict" => Len(Calls) = 2 /\ Calls[1] = LegacyFull
        /\ Calls[2] = LegacyConflict /\ Len(UniqueCalls) = 0
        /\ history = <<>> /\ publication = <<>> /\ phase = "done")
    /\ \A i \in 1..Len(history) : history[i].check \in Checks

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(UniqueCalls[i])
    /\ (Scenario = "conflict" => Len(history) = 0 /\ phase = "done")
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoPeriodRelabeling ==
    /\ CanPublishForPeriod(LegacyFull, "monthly")
    /\ ~CanPublishForPeriod(LegacyFull, "annual")
    /\ CanPublishForPeriod(BurstableFull, "monthly")
    /\ ~CanPublishForPeriod(BurstableFull, "annual")
    /\ \A input \in AllInputs :
        Result(input).billingPeriod =
            IF Classify(input) = "priced" THEN "monthly" ELSE "unknown"
    /\ \A i \in 1..Len(history) :
        history[i].billingPeriod # "annual"
    /\ \A input \in AllInputs :
        CanPublishForPeriod(input, "annual") = FALSE
NoUnverifiedPublication ==
    /\ Len(publication) =
        Len(SelectSeq(history, LAMBDA r : r.classification = "priced"))
    /\ (public_result.classification = "priced" =>
            Len(publication) > 0 /\ publication[Len(publication)] = public_result.savings)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(LegacyFull)
    /\ history[1].check = "legacy-gap"
    /\ history[1].classification = "priced"
    /\ history[1].savings = (185 * Scale) \div 10
    /\ history[2] = Result(BurstableFull)
    /\ history[2].check = "burstable-premium"
    /\ history[2].classification = "priced"
    /\ history[2].savings = 2 * Scale
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<(185 * Scale) \div 10, 2 * Scale>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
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
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = Result(BoundaryExact)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ history[2] = Result(BoundaryBelow)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ history[3] = Result(BurstableFull)
    /\ history[4].classification = "excluded"
    /\ history[4].guidance = ""
    /\ history[5].classification = "excluded"
    /\ history[5].guidance = ""
    /\ public_result = history[5]
    /\ consumer_result = history[5]
    /\ publication = <<Threshold, 2 * Scale>>

ConflictWitness ==
    /\ Scenario = "conflict"
    /\ phase = "done"
    /\ call = 1
    /\ history = <<>>
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedConflict == ~ConflictWitness
====
