---- MODULE AssessmentAiws303 ----
EXTENDS Naturals, Sequences, Integers

CONSTANT Scenario
ASSUME Scenario \in {"happy", "failure", "edge", "recovery"}

VersionGrowthThresholdBasisPoints == 1000
ColdThreshold == 90
MissingNumber == -1000000000
UnresolvedRates == [authoritative_s3_scope |-> FALSE,
                    noncurrent_per_gib_month |-> MissingNumber,
                    standard_per_gib_month |-> MissingNumber,
                    cold_per_gib_month |-> MissingNumber]
InvalidColdRates == [UnresolvedRates EXCEPT
  !.authoritative_s3_scope = TRUE,
  !.standard_per_gib_month = 23,
  !.cold_per_gib_month = -1]

VersionInput == [check |-> "version", versioning |-> "enabled",
                 monthlyGrowth |-> <<1100, 1200, 1010>>, versionCount |-> MissingNumber, versionBytes |-> 1000,
                 expirationRule |-> "absent", days |-> MissingNumber,
                 lookback |-> MissingNumber, coldBytes |-> MissingNumber,
                 coldRule |-> "absent", retention |-> FALSE,
                 rates |-> UnresolvedRates]
MissingVersionSignal == [VersionInput EXCEPT !.monthlyGrowth = <<1100, 1200, MissingNumber>>]
NegativeGrowth == [VersionInput EXCEPT !.monthlyGrowth = <<1100, 1200, -1>>]
ColdInput == [check |-> "cold", versioning |-> "unknown",
              versionCount |-> MissingNumber, versionBytes |-> MissingNumber,
              expirationRule |-> "absent", days |-> ColdThreshold,
              lookback |-> ColdThreshold, coldBytes |-> 1000,
              coldRule |-> "absent", retention |-> FALSE,
              rates |-> UnresolvedRates]
MissingColdDays == [ColdInput EXCEPT !.days = MissingNumber]
MissingColdRule == [ColdInput EXCEPT !.coldRule = "missing"]
ShortLookback == [ColdInput EXCEPT !.lookback = 30]
MissingColdQuantity == [ColdInput EXCEPT !.coldBytes = MissingNumber]
UnknownColdRule == [ColdInput EXCEPT !.coldRule = "unknown"]
NegativeColdDays == [ColdInput EXCEPT !.days = -1]
NegativeColdRate == [ColdInput EXCEPT !.rates = InvalidColdRates]

AllInputs == {VersionInput, MissingVersionSignal, NegativeGrowth,
              ColdInput, MissingColdDays, MissingColdRule, ShortLookback,
              MissingColdQuantity, UnknownColdRule, NegativeColdDays,
              NegativeColdRate}
MissingInputs == {MissingVersionSignal, MissingColdDays, MissingColdRule,
                  ShortLookback, MissingColdQuantity, UnknownColdRule}

HappyCalls == <<VersionInput, VersionInput>>
FailureCalls == <<VersionInput, MissingVersionSignal, VersionInput>>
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

Outcome(classification, reason, at) ==
  [classification |-> classification, reason |-> reason,
   coverage |-> IF reason = "missing-rate" THEN "partial" ELSE "no-coverage",
   reasonCode |-> IF reason = "missing-rate" THEN "partial-coverage"
                  ELSE "field-absent",
   amountBasis |-> "absent", observedAt |-> at]
NoResult == [classification |-> "none", reason |-> "none",
             coverage |-> "none", reasonCode |-> "none",
             amountBasis |-> "none", observedAt |-> 0]

MissingValue(value) == value = MissingNumber
NegativeNumber(value) == IF value \in Int THEN value # MissingNumber /\ value < 0 ELSE FALSE
BelowThreshold(value, threshold) == IF value \in Int THEN value < threshold ELSE FALSE

GrowthComplete(growth) == growth \in Seq(Int) /\ Len(growth) = 3 /\ \A month \in DOMAIN growth : growth[month] # MissingNumber
MinGrowth(growth) ==
  IF growth[1] <= growth[2] /\ growth[1] <= growth[3] THEN growth[1]
  ELSE IF growth[2] <= growth[3] THEN growth[2] ELSE growth[3]

VersionClassify(input, at) ==
  IF input.retention THEN Outcome("not-assessed", "retention-protected", at)
  ELSE IF input.versioning = "unknown" THEN
    Outcome("not-assessed", "missing-versioning-state", at)
  ELSE IF input.versioning # "enabled" THEN Outcome("not-eligible", "none", at)
  ELSE IF input.expirationRule = "missing" \/ input.expirationRule = "unknown" THEN
    Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.expirationRule = "present" THEN Outcome("not-eligible", "none", at)
  ELSE IF input.check = "version" /\ NegativeNumber(input.versionBytes) THEN
    Outcome("not-assessed", "invalid-quantity", at)
  ELSE IF input.check = "version" /\ ~GrowthComplete(input.monthlyGrowth) THEN
    Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.check = "version" /\ MissingValue(input.versionBytes) THEN
    Outcome("not-assessed", "missing-quantity", at)
  ELSE IF input.check = "version" /\ MinGrowth(input.monthlyGrowth) <= VersionGrowthThresholdBasisPoints THEN
    Outcome("below-threshold", "none", at)
  ELSE IF input.check = "version" /\ input.rates.authoritative_s3_scope = FALSE THEN
    Outcome("not-assessed", "missing-rate", at)
  ELSE IF input.check = "version" /\ NegativeNumber(input.rates.noncurrent_per_gib_month) THEN
    Outcome("not-assessed", "invalid-rate", at)
  ELSE Outcome("not-assessed", "missing-rate", at)

ColdClassify(input, at) ==
  IF input.retention THEN Outcome("not-assessed", "retention-protected", at)
  ELSE IF input.check = "cold" /\ (NegativeNumber(input.days) \/ NegativeNumber(input.lookback)
          \/ NegativeNumber(input.coldBytes)) THEN
    Outcome("not-assessed", "invalid-quantity", at)
  ELSE IF input.check = "cold" /\ MissingValue(input.days) THEN Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.check = "cold" /\ (MissingValue(input.lookback) \/ BelowThreshold(input.lookback, ColdThreshold)) THEN
    Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.check = "cold" /\ BelowThreshold(input.days, ColdThreshold) THEN Outcome("below-threshold", "none", at)
  ELSE IF input.check = "cold" /\ (input.coldRule = "missing" \/ input.coldRule = "unknown") THEN
    Outcome("not-assessed", "missing-signal", at)
  ELSE IF input.check = "cold" /\ input.coldRule = "present" THEN Outcome("not-eligible", "none", at)
  ELSE IF input.check = "cold" /\ MissingValue(input.coldBytes) THEN
    Outcome("not-assessed", "missing-quantity", at)
  ELSE IF input.check = "cold" /\ input.rates.authoritative_s3_scope = FALSE THEN
    Outcome("not-assessed", "missing-rate", at)
  ELSE IF input.check = "cold" /\ (NegativeNumber(input.rates.standard_per_gib_month)
          \/ NegativeNumber(input.rates.cold_per_gib_month)) THEN
    Outcome("not-assessed", "invalid-rate", at)
  ELSE Outcome("not-assessed", "missing-rate", at)

Classify(input, at) ==
  IF input.check = "version" THEN VersionClassify(input, at)
  ELSE ColdClassify(input, at)


ObservedAt(i) == IF Scenario = "happy" THEN 1 ELSE i
ExpectedPublicResult ==
  CASE Scenario = "happy" -> Classify(VersionInput, 1)
       [] Scenario = "failure" -> Classify(VersionInput, 3)
       [] Scenario = "edge" -> Classify(ColdInput, 8)
       [] Scenario = "recovery" -> Classify(ColdInput, 3)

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
  /\ public_result' = Classify(Calls[call + 1], ObservedAt(call + 1))
  /\ call' = call + 1
  /\ phase' = IF call + 1 = Len(Calls) THEN "final" ELSE "calls"
Complete ==
  /\ phase = "final"
  /\ phase' = "done"
  /\ UNCHANGED <<call, public_result, history>>
Finish ==
  /\ phase = "done"
  /\ UNCHANGED vars
Next == Call \/ Complete \/ Finish
Spec == Init /\ [][Next]_vars

ResultOK(r) ==
  /\ r.classification \in (Classifications \cup {"none"})
  /\ r.reason \in (Reasons \cup {"none"})
  /\ r.coverage \in (Coverages \cup {"none"})
  /\ r.reasonCode \in {"partial-coverage", "field-absent", "none"}
  /\ r.amountBasis \in {"absent", "none"}
  /\ r.observedAt \in 0..8
TypeOK ==
  /\ phase \in {"calls", "final", "done"}
  /\ call \in 0..Len(Calls)
  /\ ResultOK(public_result)
  /\ history \in Seq({NoResult} \cup {Classify(input, i) : input \in AllInputs, i \in 1..8})
  /\ Len(history) = call

EvidenceTypes ==
  \A input \in AllInputs :
    (input = NegativeGrowth => (Classify(input, 1)).classification = "below-threshold")
    /\ (Classify(input, 1)).classification \in Classifications
  /\ (Classify(input, 1)).amountBasis = "absent"
  /\ (Classify(input, 1)).coverage \in Coverages

EligibilityIsolatesCheck ==
  \A input \in AllInputs :
    (input.check = "version" => Classify(input, 1) = VersionClassify(input, 1))
    /\ (input.check = "cold" => Classify(input, 1) = ColdClassify(input, 1))

NegativeGrowthIsBelowThreshold ==
  (Classify(NegativeGrowth, 1)).classification = "below-threshold"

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

HistoryMatchesCalls ==
  /\ Len(history) = call
  /\ \A i \in 1..Len(history) :
       history[i] = Classify(Calls[i], ObservedAt(i))
  /\ (Len(history) = 0 => public_result = NoResult)
  /\ (call > 0 => public_result = Classify(Calls[call], ObservedAt(call)))
  /\ (phase = "final" => public_result = ExpectedPublicResult)
  /\ ((Scenario = "failure" /\ phase = "final") =>
       /\ public_result = Classify(VersionInput, 3)
       /\ public_result.coverage = "partial"
       /\ public_result.reason = "missing-rate"
       /\ public_result.observedAt = 3)
  /\ ((Scenario = "edge" /\ phase = "final") =>
       /\ public_result.coverage = "partial"
       /\ public_result.reason = "missing-rate"
       /\ public_result.observedAt = 8)
  /\ ((Scenario = "recovery" /\ phase = "final") =>
       /\ public_result = ExpectedPublicResult
       /\ public_result.coverage = "partial"
       /\ public_result.reason = "missing-rate"
       /\ public_result.observedAt = 3)
ReachedHappy == Scenario = "happy" /\ phase = "final" /\ Len(history) = 2
ReachedFailure == Scenario = "failure" /\ phase = "final" /\ Len(history) = 3
ReachedEdge == Scenario = "edge" /\ phase = "final" /\ Len(history) = 8
ReachedRecovery == Scenario = "recovery" /\ phase = "final" /\ Len(history) = 3
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
====
