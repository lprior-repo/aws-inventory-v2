---- MODULE AssessmentWother01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "active", "combined"}
ASSUME Scenario \in Scenarios

CacheCheck == "idle-elasticache-cluster"
RedshiftCheck == "idle-redshift-cluster"
UnpricedReason == "no-proven-billable-quantity"
Lookback == 30

Cases == {
    "cache-idle", "cache-active", "cache-partial", "cache-duplicate",
    "cache-wrong-unit", "cache-protected", "cache-retained", "cache-recovered",
    "cache-bad-lookback", "cache-unsupported",
    "redshift-idle", "redshift-cpu-active", "redshift-connection-active",
    "redshift-partial-cpu", "redshift-partial-connections",
    "redshift-node-scoped", "redshift-wrong-metric", "redshift-wrong-unit",
    "redshift-scope-mismatch", "redshift-protected", "redshift-retained",
    "redshift-bad-lookback"
}

CheckOf(case) ==
    IF case \in {"cache-idle", "cache-active", "cache-partial", "cache-duplicate",
                 "cache-wrong-unit", "cache-protected", "cache-retained", "cache-recovered",
                 "cache-bad-lookback", "cache-unsupported"}
    THEN CacheCheck ELSE RedshiftCheck

IdleCases == {"cache-idle", "redshift-idle"}
CacheCases == {"cache-idle", "cache-active", "cache-partial", "cache-duplicate",
               "cache-wrong-unit", "cache-protected", "cache-retained", "cache-recovered",
               "cache-bad-lookback", "cache-unsupported"}
SubjectOf(case) == IF case \in CacheCases THEN "cache-1" ELSE "redshift-1"
ActiveCases == {"cache-active", "redshift-cpu-active", "redshift-connection-active"}
RecoveryCases == {"cache-recovered"}
ProtectedCases == {"cache-protected", "redshift-protected"}
RetainedCases == {"cache-retained", "redshift-retained"}
InvalidCases == {"cache-partial", "cache-duplicate", "cache-wrong-unit",
                 "cache-bad-lookback", "redshift-partial-cpu",
                 "redshift-partial-connections", "redshift-node-scoped",
                 "redshift-wrong-metric", "redshift-wrong-unit",
                 "redshift-scope-mismatch", "redshift-bad-lookback"}
UnsupportedCases == {"cache-unsupported"}

Classify(case) ==
    IF case \in IdleCases \cup RecoveryCases THEN "idle"
    ELSE IF case \in ActiveCases THEN "no-finding"
    ELSE IF case \in ProtectedCases \cup RetainedCases \cup UnsupportedCases
         THEN "not-eligible"
    ELSE "not-assessed"

Result(case) ==
    [check |-> CheckOf(case),
     subject |-> SubjectOf(case),
     classification |-> Classify(case),
     savings |-> 0,
     unpriced_reason |-> UnpricedReason,
     case |-> case]

NoResult == Result("cache-partial")

CacheIdleWitness ==
    Result("cache-idle").check = CacheCheck
    /\ Result("cache-idle").classification = "idle"
    /\ Result("cache-idle").unpriced_reason = UnpricedReason
    /\ Result("cache-idle").savings = 0

RedshiftIdleWitness ==
    Result("redshift-idle").check = RedshiftCheck
    /\ Result("redshift-idle").classification = "idle"
    /\ Result("redshift-idle").unpriced_reason = UnpricedReason
    /\ Result("redshift-idle").savings = 0

Calls ==
    CASE Scenario = "happy" -> <<"cache-idle", "redshift-idle">>
      [] Scenario = "failure" -> <<"cache-idle", "cache-wrong-unit", "cache-recovered">>
      [] Scenario = "edge" -> <<"redshift-scope-mismatch">>
      [] Scenario = "active" -> <<"cache-active", "redshift-cpu-active", "redshift-connection-active">>
      [] Scenario = "combined" -> <<"cache-idle", "redshift-idle", "cache-active">>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(c) : c \in Cases}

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
          /\ publication' = IF result.classification = "idle"
                            THEN <<UnpricedReason>>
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
    /\ Calls \in Seq(Cases)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<>>, <<UnpricedReason>>}

ActiveCounterexampleWitness ==
    Result("cache-active").classification = "no-finding"
    /\ Result("redshift-cpu-active").classification = "no-finding"
    /\ Result("redshift-connection-active").classification = "no-finding"

ThreeIDSpecificWitnesses == CacheIdleWitness /\ RedshiftIdleWitness /\ ActiveCounterexampleWitness

PolicyEvidence ==
    /\ \A c \in Cases : CheckOf(c) \in {CacheCheck, RedshiftCheck}
    /\ \A c \in Cases : Classify(c) \in {"idle", "no-finding", "not-assessed", "not-eligible"}
    /\ Classify("cache-idle") = "idle"
    /\ Classify("redshift-idle") = "idle"
    /\ Classify("cache-unsupported") = "not-eligible"
    /\ Classify("cache-bad-lookback") = "not-assessed"

FindingIsolation ==
    /\ \A c \in IdleCases \cup RecoveryCases : Result(c).check = CheckOf(c)
    /\ Result("cache-idle").check = CacheCheck
    /\ Result("redshift-idle").check = RedshiftCheck
    /\ Result("cache-recovered").check = CacheCheck
    /\ CacheCheck # RedshiftCheck

NotAssessedHasNoSavings ==
    \A c \in Cases : Classify(c) = "not-assessed" => Result(c).savings = 0

ActiveBlocksIdle ==
    \A c \in ActiveCases : Classify(c) = "no-finding"

EvidenceGates ==
    \A c \in InvalidCases : Classify(c) = "not-assessed"

ProtectionAndRetentionGate ==
    \A c \in ProtectedCases \cup RetainedCases : Classify(c) = "not-eligible"

NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "no-finding" => publication = <<>>)
    /\ (public_result.classification = "idle" => publication = <<UnpricedReason>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ consumer_result = public_result

NoSavingsClaim ==
    /\ \A c \in Cases : Result(c).savings = 0
    /\ \A c \in IdleCases \cup RecoveryCases : Result(c).unpriced_reason = UnpricedReason

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result("cache-idle")
    /\ history[2] = Result("redshift-idle")
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<UnpricedReason>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result("cache-idle")
    /\ history[2] = Result("cache-wrong-unit")
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result("cache-recovered")
    /\ history[3].classification = "idle"
    /\ history[3].check = CacheCheck
    /\ history[3].unpriced_reason = UnpricedReason
    /\ history[1].subject = history[2].subject
    /\ history[2].subject = history[3].subject
    /\ history[1].subject = "cache-1"
    /\ publication = <<UnpricedReason>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1] = Result("redshift-scope-mismatch")
    /\ history[1].classification = "not-assessed"
    /\ history[1].check = RedshiftCheck
    /\ publication = <<>>

CombinedWitness ==
    /\ Scenario = "combined"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result("cache-idle")
    /\ history[1].classification = "idle"
    /\ history[2] = Result("redshift-idle")
    /\ history[2].classification = "idle"
    /\ history[3] = Result("cache-active")
    /\ history[3].classification = "no-finding"
    /\ publication = <<>>

ActiveWitness ==
    /\ Scenario = "active"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result("cache-active")
    /\ history[1].classification = "no-finding"
    /\ history[2] = Result("redshift-cpu-active")
    /\ history[2].classification = "no-finding"
    /\ history[3] = Result("redshift-connection-active")
    /\ history[3].classification = "no-finding"
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedActive == ~ActiveWitness
NotReachedCombined == ~CombinedWitness

====
