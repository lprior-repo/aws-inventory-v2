---- MODULE AssessmentWlambda02 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwlambda02"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"hygiene", "version"}
Kinds == {"function", "version"}
Classifications == {"flagged", "priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
RateDomain == {Missing, 400, 6291456}
InvocationDomain == {Missing, 0, 1, 5}
LookbackDomain == {Missing, 29, 30, 60}
SizeDomain == {Missing, 0, 262144, 20971520}
RefDomain == {Missing, 0, 1}

MinLookbackDays == 30
Threshold == 100
MicrosPerGib == 1048576

KindOf(check) == IF check = "hygiene" THEN "function" ELSE "version"

Evidence(kind, invocations, lookback, references, size, rate, protected) ==
    [kind |-> kind, invocations |-> invocations, lookback |-> lookback,
     references |-> references, size |-> size, rate |-> rate, protected |-> protected]

Input(check, e) ==
    [check |-> check, e |-> e, min_lookback |-> MinLookbackDays, threshold |-> Threshold]

UnusedFn == Input("hygiene", Evidence("function", 0, 30, Missing, Missing, Missing, FALSE))
InvokedFn == Input("hygiene", Evidence("function", 1, 30, Missing, Missing, Missing, FALSE))
ShortLookbackFn == Input("hygiene", Evidence("function", 0, 29, Missing, Missing, Missing, FALSE))
NoInvocationsFn == Input("hygiene", Evidence("function", Missing, 30, Missing, Missing, Missing, FALSE))
NoLookbackFn == Input("hygiene", Evidence("function", 0, Missing, Missing, Missing, Missing, FALSE))
ProtectedFn == Input("hygiene", Evidence("function", 0, 30, Missing, Missing, Missing, TRUE))
UnrefVersion == Input("version", Evidence("version", Missing, Missing, 0, 262144, 400, FALSE))
JustBelowVersion == Input("version", Evidence("version", Missing, Missing, 0, 262144, 399, FALSE))
RefVersion == Input("version", Evidence("version", Missing, Missing, 1, 262144, 400, FALSE))
NoRefsVersion == Input("version", Evidence("version", Missing, Missing, Missing, 262144, 400, FALSE))
NoRateVersion == Input("version", Evidence("version", Missing, Missing, 0, 262144, Missing, FALSE))
ZeroSizeVersion == Input("version", Evidence("version", Missing, Missing, 0, 0, 400, FALSE))
ProtectedVersion == Input("version", Evidence("version", Missing, Missing, 0, 262144, 400, TRUE))
AllInputs == {UnusedFn, InvokedFn, ShortLookbackFn, NoInvocationsFn, NoLookbackFn,
              ProtectedFn, UnrefVersion, JustBelowVersion, RefVersion, NoRefsVersion,
              NoRateVersion, ZeroSizeVersion, ProtectedVersion}

OptVal(name, value) == IF value = Missing THEN "absent" ELSE "present"

Eligible(input) == input.e.kind = KindOf(input.check) /\ ~input.e.protected

QuantitiesValid(input) ==
    /\ input.e.invocations >= 0
    /\ input.e.lookback >= 0
    /\ input.e.references >= 0
    /\ input.e.size >= 0
    /\ input.e.rate >= 0

Delta(input) == (input.e.size * input.e.rate) \div MicrosPerGib

Classify(input) ==
    IF ~QuantitiesValid(input)
    THEN "not-assessed"
    ELSE IF ~Eligible(input)
         THEN "not-eligible"
         ELSE IF input.check = "hygiene"
              THEN IF input.e.invocations = Missing
                   THEN "not-assessed"
                   ELSE IF input.e.lookback = Missing
                        THEN "not-assessed"
                        ELSE IF input.e.lookback < input.min_lookback
                             THEN "not-eligible"
                             ELSE IF input.e.invocations = 0
                                  THEN "flagged"
                                  ELSE "not-eligible"
              ELSE IF input.e.references = Missing
                   THEN "not-assessed"
                   ELSE IF input.e.references > 0
                        THEN "not-eligible"
                        ELSE IF input.e.size = Missing
                             THEN "not-assessed"
                             ELSE IF input.e.rate = Missing
                                  THEN "not-assessed"
                                  ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
                                       THEN "priced"
                                       ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Flagged(input) == Classify(input) = "flagged"

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Input("", Evidence("function", Missing, Missing, Missing, Missing, Missing, FALSE))]

Calls ==
    CASE Scenario = "happy" -> <<UnusedFn, UnrefVersion>>
      [] Scenario = "failure" -> <<UnrefVersion, NoRefsVersion, NoRateVersion>>
      [] Scenario = "edge" -> <<InvokedFn, UnusedFn, JustBelowVersion, UnrefVersion>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
                            ELSE <<>>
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
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..1000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.e.kind \in Kinds
         /\ input.e.invocations \in InvocationDomain
         /\ input.e.lookback \in LookbackDomain
         /\ input.e.references \in RefDomain
         /\ input.e.size \in SizeDomain
         /\ input.e.rate \in RateDomain
         /\ input.e.protected \in BOOLEAN
         /\ input.min_lookback = MinLookbackDays
         /\ input.threshold = Threshold

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (input.e.kind # KindOf(input.check) => Classify(input) = "not-eligible")
    /\ Classify(UnusedFn) = "flagged"
    /\ Classify(InvokedFn) = "not-eligible"
    /\ Classify(UnrefVersion) = "priced"
    /\ Classify(RefVersion) = "not-eligible"
    /\ Classify(ZeroSizeVersion) = "below-threshold"

HygieneNeverPrices ==
    \A input \in AllInputs :
        (input.check = "hygiene" =>
            Classify(input) \in {"flagged", "not-assessed", "not-eligible"})

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        (Classify(input) \in {"not-assessed", "not-eligible"} => PricedSavings(input) = 0)
    /\ Classify(NoInvocationsFn) = "not-assessed"
    /\ Classify(NoLookbackFn) = "not-assessed"
    /\ Classify(NoRefsVersion) = "not-assessed"
    /\ Classify(NoRateVersion) = "not-assessed"
    /\ Classify(InvokedFn) = "not-eligible"
    /\ Classify(RefVersion) = "not-eligible"
    /\ Classify(ProtectedFn) = "not-eligible"
    /\ Classify(ProtectedVersion) = "not-eligible"
    /\ Classify(ShortLookbackFn) = "not-eligible"

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)
    /\ Delta(UnrefVersion) = 100
    /\ Delta(JustBelowVersion) = 99

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ (Len(history) = 1 /\ Classify(Calls[1]) # "priced" => publication = <<>>)

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

NoDoubleCounting ==
    \A i \in 1..Len(history) :
        history[i] = Result(Calls[i])
    /\ (phase = "done" => Len(history) = CallLimit)
    /\ Len(publication) <= 1

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(UnusedFn)
    /\ history[1].classification = "flagged"
    /\ history[1].savings = 0
    /\ history[2] = Result(UnrefVersion)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 100
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<100>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(UnrefVersion)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[2] = Result(NoRefsVersion)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(NoRateVersion)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(InvokedFn)
    /\ history[1].classification = "not-eligible"
    /\ history[2] = Result(UnusedFn)
    /\ history[2].classification = "flagged"
    /\ history[3] = Result(JustBelowVersion)
    /\ history[3].classification = "below-threshold"
    /\ history[3].savings = 0
    /\ history[4] = Result(UnrefVersion)
    /\ history[4].classification = "priced"
    /\ history[4].savings = 100
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<100>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
