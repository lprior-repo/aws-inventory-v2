---- MODULE AssessmentAiws303 ----
EXTENDS Integers, Sequences, FiniteSets

\* Bounded ws303 observation model. It models the policy evidence state and
\* unpriced public outcome only; it does not model or verify the Rust CSV
\* consumer boundary.

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

Checks == {"version-accumulation", "cold-standard-objects"}
Classifications == {"not-assessed", "not-eligible"}
DaysThreshold == 90
ColdLookbackCoverage == 90

VersionBucket == [check |-> "version-accumulation",
                  rule |-> FALSE, ruleKnown |-> TRUE, retention |-> FALSE,
                  versioningKnown |-> TRUE, days |-> 0, daysKnown |-> FALSE,
                  lookbackCoverage |-> 0, signalKnown |-> TRUE,
                  quantityKnown |-> TRUE]
ColdBucket == [check |-> "cold-standard-objects",
               rule |-> FALSE, ruleKnown |-> TRUE, retention |-> FALSE,
               versioningKnown |-> TRUE, days |-> DaysThreshold,
               daysKnown |-> TRUE, lookbackCoverage |-> ColdLookbackCoverage,
               signalKnown |-> TRUE, quantityKnown |-> TRUE]
UnknownColdRuleBucket == [ColdBucket EXCEPT !.ruleKnown = FALSE]
UnmanagedVersion == [VersionBucket EXCEPT !.rule = TRUE]
ProtectedVersion == [VersionBucket EXCEPT !.retention = TRUE]

Input(bucket) == [bucket |-> bucket]
VersionInput == Input(VersionBucket)
ColdInput == Input(ColdBucket)
MissingVersionSignalInput == Input([VersionBucket EXCEPT !.signalKnown = FALSE])
MissingVersionQuantityInput == Input([VersionBucket EXCEPT !.quantityKnown = FALSE])
MissingColdDaysInput == Input([ColdBucket EXCEPT !.daysKnown = FALSE])
UnknownColdSignalInput == Input([ColdBucket EXCEPT !.signalKnown = FALSE])
MissingColdQuantityInput == Input([ColdBucket EXCEPT !.quantityKnown = FALSE])
ShortColdLookbackInput == Input([ColdBucket EXCEPT !.lookbackCoverage = 30])
MissingColdLookbackInput == Input([ColdBucket EXCEPT !.lookbackCoverage = -1])
UnknownColdRuleInput == Input(UnknownColdRuleBucket)
UnmanagedInput == Input(UnmanagedVersion)
ProtectedInput == Input(ProtectedVersion)
AllInputs == {VersionInput, ColdInput, MissingVersionSignalInput,
              MissingVersionQuantityInput, MissingColdDaysInput,
              UnknownColdSignalInput, MissingColdQuantityInput,
              ShortColdLookbackInput, MissingColdLookbackInput,
              UnknownColdRuleInput, UnmanagedInput, ProtectedInput}

SignalPresent(bucket) ==
    IF bucket.check = "cold-standard-objects"
    THEN bucket.daysKnown /\ bucket.signalKnown /\ bucket.ruleKnown
         /\ bucket.lookbackCoverage >= DaysThreshold
    ELSE bucket.signalKnown /\ bucket.versioningKnown /\ bucket.ruleKnown

QuantityPresent(bucket) == bucket.quantityKnown
Eligible(bucket) ==
    /\ SignalPresent(bucket)
    /\ ~bucket.retention
    /\ (bucket.check = "version-accumulation" =>
            ~bucket.rule /\ bucket.versioningKnown)
    /\ (bucket.check = "cold-standard-objects" => ~bucket.rule)

Classify(input) ==
    IF input.bucket.retention
    THEN "not-assessed"
    ELSE IF ~SignalPresent(input.bucket)
    THEN "not-assessed"
    ELSE IF ~Eligible(input.bucket)
    THEN "not-eligible"
    ELSE IF ~QuantityPresent(input.bucket)
         THEN "not-assessed"
    ELSE "not-assessed"

Result(input) == [classification |-> Classify(input), input |-> input]
NoResult == [classification |-> "not-eligible", input |-> Input(ProtectedVersion)]

Calls ==
    CASE Scenario = "happy" -> <<VersionInput, VersionInput>>
      [] Scenario = "failure" -> <<VersionInput, MissingVersionSignalInput,
                                     VersionInput>>
      [] Scenario = "edge" -> <<ColdInput, MissingColdDaysInput,
                                 UnknownColdSignalInput, ShortColdLookbackInput,
                                 MissingColdLookbackInput, UnknownColdRuleInput,
                                 MissingColdQuantityInput, ColdInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

VARIABLES phase, call, public_result, history
vars == <<phase, call, public_result, history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ history' = Append(history, result)
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit

EvidenceTypes ==
    \A input \in AllInputs :
        /\ input.bucket.check \in Checks
        /\ input.bucket.rule \in BOOLEAN
        /\ input.bucket.ruleKnown \in BOOLEAN
        /\ input.bucket.retention \in BOOLEAN
        /\ input.bucket.versioningKnown \in BOOLEAN
        /\ input.bucket.days \in Int
        /\ input.bucket.daysKnown \in BOOLEAN
        /\ input.bucket.lookbackCoverage \in Int
        /\ input.bucket.signalKnown \in BOOLEAN
        /\ input.bucket.quantityKnown \in BOOLEAN

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Classify(input) = "not-eligible" => ~Eligible(input.bucket))
    /\ (Eligible(VersionBucket) => Classify(VersionInput) # "not-eligible")
    /\ (Eligible(ColdBucket) => Classify(ColdInput) # "not-eligible")
    /\ Classify(UnmanagedInput) = "not-eligible"
    /\ Classify(ProtectedInput) = "not-assessed"
    /\ Classify(UnknownColdRuleInput) = "not-assessed"

MissingObservationsFailClosed ==
    /\ Classify(MissingVersionSignalInput) = "not-assessed"
    /\ Classify(MissingVersionQuantityInput) = "not-assessed"
    /\ Classify(MissingColdDaysInput) = "not-assessed"
    /\ Classify(UnknownColdSignalInput) = "not-assessed"
    /\ Classify(MissingColdQuantityInput) = "not-assessed"
    /\ Classify(ShortColdLookbackInput) = "not-assessed"
    /\ Classify(MissingColdLookbackInput) = "not-assessed"

NoPricedOutcome ==
    \A input \in AllInputs : Classify(input) \in Classifications

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])


HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(VersionInput)
    /\ history[2] = Result(VersionInput)
    /\ history[1] = history[2]
    /\ public_result = history[2]

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(VersionInput)
    /\ history[2] = Result(MissingVersionSignalInput)
    /\ history[3] = Result(VersionInput)
    /\ history[1] = history[3]
    /\ Classify(MissingVersionSignalInput) = "not-assessed"
    /\ public_result = history[3]

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 8
    /\ history[1] = Result(ColdInput)
    /\ history[2] = Result(MissingColdDaysInput)
    /\ history[3] = Result(UnknownColdSignalInput)
    /\ history[4] = Result(ShortColdLookbackInput)
    /\ history[5] = Result(MissingColdLookbackInput)
    /\ history[6] = Result(UnknownColdRuleInput)
    /\ history[7] = Result(MissingColdQuantityInput)
    /\ history[8] = Result(ColdInput)
    /\ history[1] = history[8]
    /\ \A i \in 2..7 : history[i].classification = "not-assessed"
    /\ public_result = history[8]

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
