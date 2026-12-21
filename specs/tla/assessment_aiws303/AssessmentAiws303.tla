---- MODULE AssessmentAiws303 ----
EXTENDS Naturals, Sequences

CONSTANT Scenario
ASSUME Scenario \in {"happy", "failure", "edge", "recovery"}

\* Public policy thresholds and the production unresolved-rate boundary.
VersionThreshold == 10000
ColdThreshold == 90
UnresolvedRates == [authoritative_s3_scope |-> FALSE,
                    noncurrent_per_gib_month |-> "missing",
                    standard_per_gib_month |-> "missing",
                    cold_per_gib_month |-> "missing"]
InvalidColdRates == [UnresolvedRates EXCEPT
  ![authoritative_s3_scope] = TRUE,
  ![standard_per_gib_month] = 23,
  ![cold_per_gib_month] = -1]

VersionInput == [check |-> "version", versioning |-> "enabled",
                 versionCount |-> VersionThreshold, versionBytes |-> 1000,
                 expirationRule |-> FALSE, retention |-> FALSE,
                 rates |-> UnresolvedRates]
MissingVersionSignal == [VersionInput EXCEPT ![versionCount] = "missing"]
NegativeVersionCount == [VersionInput EXCEPT ![versionCount] = -1]
ColdInput == [check |-> "cold", days |-> ColdThreshold,
              lookback |-> ColdThreshold, coldBytes |-> 1000,
              coldRule |-> FALSE, retention |-> FALSE,
              rates |-> UnresolvedRates]
MissingColdDays == [ColdInput EXCEPT ![days] = "missing"]
MissingColdRule == [ColdInput EXCEPT ![coldRule] = "missing"]
ShortLookback == [ColdInput EXCEPT ![lookback] = 30]
MissingColdQuantity == [ColdInput EXCEPT ![coldBytes] = "missing"]
UnknownColdRule == [ColdInput EXCEPT ![coldRule] = TRUE]
NegativeColdDays == [ColdInput EXCEPT ![days] = -1]
NegativeColdRate == [ColdInput EXCEPT ![rates] = InvalidColdRates]

AllInputs == {VersionInput, MissingVersionSignal, NegativeVersionCount,
              ColdInput, MissingColdDays, MissingColdRule, ShortLookback,
              MissingColdQuantity, UnknownColdRule, NegativeColdDays,
              NegativeColdRate}
MissingInputs == {MissingVersionSignal, MissingColdDays, MissingColdRule,
                  ShortLookback, MissingColdQuantity, UnknownColdRule}

HappyCalls == <<VersionInput, VersionInput>>
FailureCalls == <<VersionInput, MissingVersionSignal, VersionInput>>
\* Keep all eight adverse edge calls; the three-call cold recovery witness is
\* checked separately below through the same public merge operation.
EdgeCalls == <<ColdInput, MissingColdDays, MissingColdRule, ShortLookback,
               MissingColdQuantity, UnknownColdRule, NegativeColdDays,
               ColdInput>>
ColdRecoveryCalls == <<ColdInput, ShortLookback, ColdInput>>
Calls == IF Scenario = "happy" THEN HappyCalls
         ELSE IF Scenario = "failure" THEN FailureCalls
         ELSE IF Scenario = "recovery" THEN ColdRecoveryCalls
         ELSE EdgeCalls

Classifications == {"not-assessed", "not-eligible", "below-threshold"}
Reasons == {"none", "retention-protected", "missing-versioning-state",
            "missing-signal", "missing-quantity", "invalid-quantity",
            "missing-rate", "invalid-rate"}
Coverages == {"partial", "no-coverage"}

\* MissingRate is partial public evidence, not a priced result. Every other
\* absent outcome uses the public no-coverage envelope and Absent basis.
Outcome(classification, reason, at) ==
  [classification |-> classification, reason |-> reason,
   coverage |-> IF reason = "missing-rate" THEN "partial" ELSE "no-coverage",
   reasonCode |-> IF reason = "missing-rate" THEN "partial-coverage"
                  ELSE "field-absent",
   amountBasis |-> "absent", observedAt |-> at]
NoResult == [classification |-> "none", reason |-> "none",
             coverage |-> "none", reasonCode |-> "none",
             amountBasis |-> "none", observedAt |-> 0]

NegativeNumber(value) == IF value = "missing" THEN FALSE ELSE value < 0
BelowThreshold(value, threshold) == IF value = "missing" THEN FALSE ELSE value < threshold

VersionClassify(input, at) ==
  IF input.retention THEN Outcome("not-assessed", "retention-protected", at)
  ELSE IF input.versioning = "unknown" THEN
    Outcome("not-assessed", "missing-versioning-state", at)
  ELSE IF input.versioning # "enabled" THEN Outcome("not-eligible", "none", at)
  ELSE IF input.expirationRule = "missing" THEN
    Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.expirationRule THEN Outcome("not-eligible", "none", at)
  ELSE IF NegativeNumber(input.versionCount) \/ NegativeNumber(input.versionBytes) THEN
    Outcome("not-assessed", "invalid-quantity", at)
  ELSE IF input.versionCount = "missing" THEN
    Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.versionBytes = "missing" THEN
    Outcome("not-assessed", "missing-quantity", at)
  ELSE IF input.versionCount < VersionThreshold THEN
    Outcome("below-threshold", "none", at)
  ELSE IF input.rates.authoritative_s3_scope = FALSE THEN
    Outcome("not-assessed", "missing-rate", at)
  ELSE IF NegativeNumber(input.rates.noncurrent_per_gib_month) THEN
    Outcome("not-assessed", "invalid-rate", at)
  ELSE Outcome("not-assessed", "missing-rate", at)

ColdClassify(input, at) ==
  IF input.retention THEN Outcome("not-assessed", "retention-protected", at)
  ELSE IF NegativeNumber(input.days) \/ NegativeNumber(input.lookback)
          \/ NegativeNumber(input.coldBytes) THEN
    Outcome("not-assessed", "invalid-quantity", at)
  ELSE IF input.days = "missing" THEN Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.lookback = "missing" \/ BelowThreshold(input.lookback, ColdThreshold) THEN
    Outcome("not-assessed", "missing-signal", at)
  ELSE IF BelowThreshold(input.days, ColdThreshold) THEN Outcome("below-threshold", "none", at)
  ELSE IF input.coldRule = "missing" THEN
    Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.coldRule THEN Outcome("not-eligible", "none", at)
  ELSE IF input.coldBytes = "missing" THEN
    Outcome("not-assessed", "missing-quantity", at)
  ELSE IF input.rates.authoritative_s3_scope = FALSE THEN
    Outcome("not-assessed", "missing-rate", at)
  ELSE IF NegativeNumber(input.rates.standard_per_gib_month)
          \/ NegativeNumber(input.rates.cold_per_gib_month) THEN
    Outcome("not-assessed", "invalid-rate", at)
  ELSE Outcome("not-assessed", "missing-rate", at)

Classify(input, at) ==
  IF input.check = "version" THEN VersionClassify(input, at)
  ELSE ColdClassify(input, at)

\* The log retains an adverse public envelope after a later partial recovery.
\* Equal adverse envelopes prefer the earlier observation; a partial recovery
\* cannot erase that envelope or change its timestamp.
MergeObservation(stored, incoming) ==
  IF stored.classification = "none" THEN incoming
  ELSE IF stored.coverage = "no-coverage" /\ incoming.coverage = "partial" THEN stored
  ELSE IF stored.coverage = "partial" /\ incoming.coverage = "no-coverage" THEN incoming
  ELSE IF stored.coverage = incoming.coverage /\ stored.reason = incoming.reason THEN
    IF incoming.observedAt < stored.observedAt THEN incoming ELSE stored
  ELSE stored

ObservedAt(i) == IF Scenario = "happy" THEN 1 ELSE i
ColdRecoveryResult ==
  MergeObservation(
    MergeObservation(
      Classify(ColdRecoveryCalls[1], 1), Classify(ColdRecoveryCalls[2], 2)),
    Classify(ColdRecoveryCalls[3], 3))

ExpectedPublicResult ==
  CASE Scenario = "happy" -> Classify(VersionInput, 1)
       [] Scenario = "failure" -> Classify(MissingVersionSignal, 2)
       [] Scenario = "edge" -> Classify(MissingColdDays, 2)
       [] Scenario = "recovery" -> Classify(ShortLookback, 2)

VARIABLES phase, call, public_result, history
vars == <<phase, call, public_result, history>>
Init ==
  /\ phase = "calls"
  /\ call = 0
  /\ public_result = NoResult
  /\ history = <<>>

Call ==
  /\ call < Len(Calls)
  /\ history' = Append(history, Classify(Calls[call + 1], ObservedAt(call + 1)))
  /\ public_result' = MergeObservation(
        public_result, Classify(Calls[call + 1], ObservedAt(call + 1)))
  /\ call' = call + 1
  /\ phase' = IF call + 1 = Len(Calls) THEN "final" ELSE "calls"
Next == Call
Spec == Init /\ [][Next]_vars

ResultOK(r) ==
  /\ r.classification \in (Classifications \cup {"none"})
  /\ r.reason \in (Reasons \cup {"none"})
  /\ r.coverage \in (Coverages \cup {"none"})
  /\ r.reasonCode \in {"partial-coverage", "field-absent", "none"}
  /\ r.amountBasis \in {"absent", "none"}
  /\ r.observedAt \in 0..8
TypeOK ==
  /\ phase \in {"calls", "final"}
  /\ call \in 0..Len(Calls)
  /\ ResultOK(public_result)
  /\ history \in Seq({NoResult} \cup {Classify(input, i) : input \in AllInputs, i \in 1..8})
  /\ Len(history) = call

EvidenceTypes ==
  \A input \in AllInputs :
    /\ (Classify(input, 1)).classification \in Classifications
    /\ (Classify(input, 1)).amountBasis = "absent"
    /\ (Classify(input, 1)).coverage \in Coverages

EligibilityIsolatesCheck ==
  \A input \in AllInputs :
    (input.check = "version" => Classify(input, 1) = VersionClassify(input, 1))
    /\ (input.check = "cold" => Classify(input, 1) = ColdClassify(input, 1))

MissingObservationsFailClosed ==
  /\ \A input \in MissingInputs :
       (Classify(input, 1)).classification = "not-assessed"
  /\ (Classify(VersionInput, 1)).reason = "missing-rate"
  /\ (Classify(ColdInput, 1)).reason = "missing-rate"
  /\ (Classify(VersionInput, 1)).coverage = "partial"
  /\ (Classify(ColdInput, 1)).coverage = "partial"

NoPricedOutcome ==
  \A input \in AllInputs :
    /\ (Classify(input, 1)).classification # "priced"
    /\ (Classify(input, 1)).amountBasis = "absent"

\* history contains call outcomes; public_result is the merged public finding.
HistoryMatchesCalls ==
  /\ Len(history) = call
  /\ \A i \in 1..Len(history) :
       history[i] = Classify(Calls[i], ObservedAt(i))
  /\ (Len(history) = 0 => public_result = NoResult)
  /\ (phase = "final" => public_result = ExpectedPublicResult)
  /\ (Scenario = "failure" /\ phase = "final") =>
       /\ public_result.coverage = "no-coverage"
       /\ public_result.reason = "missing-signal"
       /\ public_result.observedAt = 2
  /\ (Scenario = "edge" /\ phase = "final") =>
       /\ public_result.coverage = "no-coverage"
       /\ public_result.reason = "missing-signal"
       /\ public_result.observedAt = 2
  /\ (Scenario = "recovery" /\ phase = "final") =>
       /\ public_result = ColdRecoveryResult
       /\ public_result.coverage = "no-coverage"
       /\ public_result.reason = "missing-signal"
       /\ public_result.observedAt = 2
  /\ ColdRecoveryResult.coverage = "no-coverage"
  /\ ColdRecoveryResult.reason = "missing-signal"
  /\ ColdRecoveryResult.observedAt = 2

ReachedHappy == Scenario = "happy" /\ phase = "final" /\ Len(history) = 2
ReachedFailure == Scenario = "failure" /\ phase = "final" /\ Len(history) = 3
ReachedEdge == Scenario = "edge" /\ phase = "final" /\ Len(history) = 8
ReachedRecovery == Scenario = "recovery" /\ phase = "final" /\ Len(history) = 3
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
====
