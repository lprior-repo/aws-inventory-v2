---- MODULE AssessmentWother02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwother02"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"idle-opensearch", "unused-efs"}
Kinds == {"opensearch", "efs", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible", "no-finding", "no-economic-claim"}
Reasons == {"none", "conflicting-evidence"}
ConflictingEvidence == "conflicting-evidence"
MissingRate == -1
RateDomain == {MissingRate, -58400001, -58400000, 0, 3000000, 58400000}
UsageUnits == {"Hours", "MonthlyThroughput"}
QuoteDates == {"2026-12-02", "2026-12-01", "2026-12-20"}
QuoteDateRank(date) ==
    CASE date = "2026-12-01" -> 1
      [] date = "2026-12-02" -> 2
      [] date = "2026-12-20" -> 3
QuoteDecimalScale == 10
QuoteToMicrosScale == 1
QuoteCurrencies == {"USD", "EUR"}
QuoteFailure == "quote-failure"
Missing == "missing"
MissingMeasurement == -999
UnknownSavings == -999999999
Scope == "aws:123456789012:us-east-1"
OtherScope == "aws:210987654321:us-east-1"
SignalSource == "AWS CloudWatch GetMetricData"
OsSource == "AWS OpenSearch DescribeDomains"
EfsSource == "AWS EFS DescribeFileSystems"
OpenSearchSignal == "opensearch-search-traffic"
EfsSignal == "efs-throughput-utilization"
MissingSignal == "unspecified"
USD == "USD"

Threshold == 100000000
MinLookback == 30
FullLookback == 45
Unprotected == "none"
Protected == "protected"
Retention == "retention"
Unknown == "unknown"

CheckKind(check) == IF check = "idle-opensearch" THEN "opensearch" ELSE "efs"
CheckUnit(check) == IF check = "idle-opensearch" THEN "node-month" ELSE "mbps-month"
CheckSource(check) == IF check = "idle-opensearch" THEN OsSource ELSE EfsSource
CheckSignal(check) == IF check = "idle-opensearch" THEN OpenSearchSignal ELSE EfsSignal
CheckRate(rates, check) == IF check = "idle-opensearch" THEN rates.node ELSE rates.mbps
PolicyRateUnit(check) == IF check = "idle-opensearch" THEN "NodeMonth" ELSE "MbpsMonth"
QuoteUnit(check) == IF check = "idle-opensearch" THEN "Hours" ELSE "MonthlyThroughput"
QuoteQuantity(check) == IF check = "idle-opensearch" THEN 730 ELSE 1
IndexedRateAmount(check) == IF check = "idle-opensearch" THEN 80000 ELSE 3000000
QuoteQuantityScaled(check) == QuoteQuantity(check) * QuoteDecimalScale
RateQuoteMicros(check) == (IndexedRateAmount(check) * QuoteQuantity(check)) \div QuoteToMicrosScale
QuoteAmountScaled(input) ==
    (input.indexedRateAmount * input.quoteQuantityScaled) \div QuoteDecimalScale
QuoteMonthlyMicros(input) == QuoteAmountScaled(input) \div QuoteToMicrosScale

Measurement(unused, days, excluded) ==
    [unused |-> unused, days |-> days, excluded |-> excluded]
FullMeasurement(unused) == Measurement(unused, FullLookback, FALSE)

OsEv(meas, deployed, control) ==
    [kind |-> "opensearch", meas |-> meas, deployed |-> deployed, control |-> control]
EfsEv(meas, deployed, control) ==
    [kind |-> "efs", meas |-> meas, deployed |-> deployed, control |-> control]
OtherEv ==
    [kind |-> "other", meas |-> FullMeasurement(0), deployed |-> 0, control |-> Unprotected]

Rates(node, mbps) == [node |-> node, mbps |-> mbps]
FullRates == Rates(58400000, 3000000)
NoNodeRates == Rates(MissingRate, 3000000)

Input(check, ev, rates) ==
    [check |-> check,
     ev |-> ev,
     rates |-> rates,
     threshold |-> Threshold,
     scope |-> Scope,
     rateScope |-> Scope,
     subject |-> check,
     rateSubject |-> check,
     deploymentSource |-> CheckSource(check),
     signalSource |-> SignalSource,
     signal |-> CheckSignal(check),
     currency |-> USD,
     rateCurrency |-> USD,
     rateUnit |-> PolicyRateUnit(check),
     usageUnit |-> QuoteUnit(check),
     quoteUnit |-> QuoteUnit(check),
     quoteQuantity |-> QuoteQuantity(check),
     quoteQuantityScaled |-> QuoteQuantityScaled(check),
     indexedRateAmount |-> IndexedRateAmount(check),
     quoteAmountScaled |-> (IndexedRateAmount(check) * QuoteQuantityScaled(check)) \div QuoteDecimalScale,
     quoteMonthlyMicros |-> ((IndexedRateAmount(check) * QuoteQuantityScaled(check)) \div QuoteDecimalScale) \div QuoteToMicrosScale,
     sourceDate |-> "2026-12-02",
     evaluatedAt |-> "2026-12-20",
     effectiveDate |-> "2026-12-01",
     quoteCurrency |-> USD,
     quoteResolved |-> TRUE,
     quoteFailure |-> "none",
     requests |-> 0,
     standby |-> FALSE,
     retained |-> FALSE,
     p95 |-> 10,
     activeMounts |-> FALSE,
     minimum |-> 0,
     signalCoverage |-> "complete"]

AtSubject(input, subject) ==
    [input EXCEPT !.subject = subject, !.rateSubject = subject]

OsInput == Input("idle-opensearch", OsEv(FullMeasurement(4), 5, Unprotected), FullRates)
EfsInput == Input("unused-efs", EfsEv(FullMeasurement(40), 64, Unprotected), FullRates)
NoRatesInput == AtSubject([OsInput EXCEPT !.rates.node = MissingRate], "domain:no-rates")
QuoteFailureInput == AtSubject([OsInput EXCEPT !.quoteResolved = FALSE,
                                !.quoteMonthlyMicros = MissingRate,
                                !.quoteFailure = QuoteFailure], "domain:quote-failure")
WrongQuoteCurrencyInput == AtSubject([OsInput EXCEPT !.quoteCurrency = "EUR",
                                       !.quoteResolved = FALSE,
                                       !.quoteMonthlyMicros = MissingRate,
                                       !.quoteFailure = QuoteFailure], "domain:quote-failure")
FutureQuoteInput == AtSubject([OsInput EXCEPT !.evaluatedAt = "2026-12-01", !.quoteResolved = FALSE,
                                !.quoteMonthlyMicros = MissingRate,
                                !.quoteFailure = QuoteFailure], "domain:future-quote")
QuoteRecoveryInput == AtSubject(OsInput, "domain:quote-failure")
NoIntervalInput == AtSubject([OsInput EXCEPT !.ev.meas.days = MissingMeasurement], "domain:no-interval")
ShortIntervalInput == AtSubject([OsInput EXCEPT !.ev.meas.days = 29], "domain:short-interval")
ExcludedIntervalInput == AtSubject([OsInput EXCEPT !.ev.meas.excluded = TRUE], "domain:excluded-interval")
MissingMeasurementInput == AtSubject([OsInput EXCEPT !.ev.meas.unused = MissingMeasurement], "domain:missing-measurement")
MissingDeployedInput == AtSubject([OsInput EXCEPT !.ev.deployed = MissingMeasurement], "domain:missing-deployed")
NoScopeInput == AtSubject([OsInput EXCEPT !.scope = Missing, !.rateScope = Missing], "domain:no-scope")
NoPriceScopeInput == AtSubject([OsInput EXCEPT !.rateScope = Missing], "domain:no-price-scope")
NoSubjectInput == [OsInput EXCEPT !.subject = Missing]
CrossAccountInput == AtSubject([OsInput EXCEPT !.rateScope = OtherScope], "domain:cross-account")
CrossSubjectInput == [AtSubject(OsInput, "domain:cross-subject") EXCEPT !.rateSubject = "another-subject"]
WrongCurrencyInput == AtSubject([OsInput EXCEPT !.rateCurrency = "EUR"], "domain:wrong-currency")
WrongUnitInput == AtSubject([OsInput EXCEPT !.rateUnit = "mbps-month"], "domain:wrong-unit")
NegativeRateInput == AtSubject([OsInput EXCEPT !.rates.node = -58400001], "domain:negative-rate")
NegativeThresholdInput == AtSubject([OsInput EXCEPT !.threshold = -1], "domain:negative-threshold")
ZeroThresholdInput == AtSubject([OsInput EXCEPT !.threshold = 0, !.ev.meas.unused = 0], "domain:zero-threshold")
WrongSourceInput == AtSubject([OsInput EXCEPT !.signalSource = "unaccepted-source"], "domain:wrong-source")
WrongSignalInput == AtSubject([OsInput EXCEPT !.signal = EfsSignal], "domain:wrong-signal")
MissingSignalInput == AtSubject([OsInput EXCEPT !.signal = MissingSignal], "domain:missing-signal")
ActiveInput == AtSubject([OsInput EXCEPT !.standby = TRUE], "domain:active")
OsTrafficInput == AtSubject([OsInput EXCEPT !.requests = 5], "domain:traffic")
OsIncompleteInput == AtSubject([OsInput EXCEPT !.signalCoverage = "incomplete"], "domain:incomplete")
EfsBusyInput == AtSubject([EfsInput EXCEPT !.p95 = 21], "efs:busy")
EfsActiveInput == AtSubject([EfsInput EXCEPT !.activeMounts = TRUE], "efs:active")
EfsMinimumInput == AtSubject([EfsInput EXCEPT !.minimum = 10, !.ev.meas.unused = 60], "efs:minimum")
EfsZeroProvisionedInput == AtSubject([EfsInput EXCEPT !.ev.deployed = 0], "efs:zero-provisioned")
ConflictInput == [OsInput EXCEPT !.ev.meas.unused = 3]
BoundaryInput == [OsInput EXCEPT !.ev.meas.unused = 2, !.threshold = 116800000,
                  !.subject = "domain:boundary", !.rateSubject = "domain:boundary"]
BelowBoundaryInput == [OsInput EXCEPT !.ev.meas.unused = 1, !.threshold = 116800000,
                       !.subject = "domain:below", !.rateSubject = "domain:below"]
AboveBoundaryInput == [OsInput EXCEPT !.ev.meas.unused = 2, !.threshold = 116799999,
                       !.subject = "domain:above", !.rateSubject = "domain:above"]
ProtectedInput == [OsInput EXCEPT !.ev.control = Protected, !.subject = "domain:protected",
                   !.rateSubject = "domain:protected"]
RetentionInput == [OsInput EXCEPT !.ev.control = Retention, !.subject = "domain:retention",
                   !.rateSubject = "domain:retention"]
UnknownControlInput == AtSubject([OsInput EXCEPT !.ev.control = Unknown], "domain:unknown-control")
OtherKindInput == AtSubject(Input("idle-opensearch", OtherEv, FullRates), "domain:other-kind")
NoInput == Input("idle-opensearch", OtherEv, Rates(MissingRate, MissingRate))
EfsExactBoundaryInput == [EfsInput EXCEPT !.ev.meas.unused = 40, !.ev.meas.days = MinLookback,
    !.threshold = 120000000, !.subject = "efs:exact", !.rateSubject = "efs:exact"]
EfsMissingMeasurementInput == [EfsInput EXCEPT !.ev.meas.unused = MissingMeasurement,
    !.subject = "efs:missing-measurement", !.rateSubject = "efs:missing-measurement"]
EfsMissingDeployedInput == [EfsInput EXCEPT !.ev.deployed = MissingMeasurement,
    !.subject = "efs:missing-deployed", !.rateSubject = "efs:missing-deployed"]
EfsShortLookbackInput == [EfsInput EXCEPT !.ev.meas.days = MinLookback - 1,
    !.subject = "efs:short-lookback", !.rateSubject = "efs:short-lookback"]
EfsExcludedInput == [EfsInput EXCEPT !.ev.meas.excluded = TRUE,
    !.subject = "efs:excluded", !.rateSubject = "efs:excluded"]
EfsMissingLookbackInput == [EfsInput EXCEPT !.ev.meas.days = MissingMeasurement,
    !.subject = "efs:missing-lookback", !.rateSubject = "efs:missing-lookback"]
EfsOverBoundInput == [EfsInput EXCEPT !.ev.meas.unused = 65,
    !.subject = "efs:over-bound", !.rateSubject = "efs:over-bound"]
EfsNegativeInput == [EfsInput EXCEPT !.ev.meas.unused = -1,
    !.subject = "efs:negative", !.rateSubject = "efs:negative"]
EfsNegativeMissingDeployedInput == [EfsInput EXCEPT !.ev.meas.unused = -1, !.ev.deployed = MissingMeasurement,
    !.subject = "efs:negative-missing-deployed", !.rateSubject = "efs:negative-missing-deployed"]

AllInputs == <<OsInput, EfsInput, ConflictInput, NoRatesInput, NoIntervalInput, ShortIntervalInput,
              ExcludedIntervalInput, MissingMeasurementInput, MissingDeployedInput,
              NoScopeInput, NoPriceScopeInput, NoSubjectInput, CrossAccountInput, CrossSubjectInput, WrongCurrencyInput,
              WrongUnitInput, NegativeRateInput, NegativeThresholdInput, ZeroThresholdInput, WrongSourceInput,
              WrongSignalInput, MissingSignalInput,
              ActiveInput, BoundaryInput, BelowBoundaryInput, AboveBoundaryInput,
              QuoteFailureInput, WrongQuoteCurrencyInput, QuoteRecoveryInput, FutureQuoteInput,
              ProtectedInput, RetentionInput, UnknownControlInput, OtherKindInput,
              EfsExactBoundaryInput, EfsMissingMeasurementInput, EfsMissingDeployedInput,
              EfsShortLookbackInput, EfsExcludedInput, EfsMissingLookbackInput,
              EfsOverBoundInput, EfsNegativeInput, EfsNegativeMissingDeployedInput,
              OsTrafficInput, OsIncompleteInput, EfsBusyInput, EfsActiveInput, EfsMinimumInput,
              EfsZeroProvisionedInput>>

IsolatedSubjects ==
    {"efs:exact", "efs:missing-measurement", "efs:missing-deployed", "efs:short-lookback", "efs:excluded",
     "efs:missing-lookback", "efs:over-bound", "efs:negative", "efs:negative-missing-deployed",
     "domain:no-rates", "domain:no-interval", "domain:short-interval", "domain:excluded-interval", "domain:missing-measurement", "domain:missing-deployed",
     "domain:no-scope", "domain:no-price-scope", "domain:cross-account", "domain:cross-subject",
     "domain:wrong-currency", "domain:wrong-unit", "domain:negative-rate", "domain:negative-threshold",
     "domain:zero-threshold", "domain:wrong-source", "domain:wrong-signal", "domain:missing-signal",
     "domain:quote-failure", "domain:quote-wrong-currency", "domain:quote-recovery", "domain:future-quote",
     "domain:active", "domain:unknown-control", "domain:other-kind",
     "domain:traffic", "domain:incomplete", "efs:busy", "efs:active", "efs:minimum", "efs:zero-provisioned"}
SubjectDomain ==
    {check : check \in Checks} \cup IsolatedSubjects \cup
      {"domain:boundary", "domain:below", "domain:above", "domain:protected", "domain:retention", Missing}
RateSubjectDomain ==
    {check : check \in Checks} \cup IsolatedSubjects \cup
      {     "another-subject", "domain:boundary", "domain:below", "domain:above", "domain:protected", "domain:retention"}

Eligible(input) == input.ev.kind = CheckKind(input.check)
DependencyProven(input) ==
    /\ input.scope # Missing
    /\ input.rateScope # Missing
    /\ input.rateScope = input.scope
    /\ input.subject # Missing
    /\ input.rateSubject = input.subject
    /\ input.deploymentSource = CheckSource(input.check)
    /\ input.signalSource = SignalSource
    /\ input.signal = CheckSignal(input.check)
    /\ input.currency = USD
    /\ input.rateCurrency = input.currency
    /\ input.rateUnit = PolicyRateUnit(input.check)
RatesPresent(input) == CheckRate(input.rates, input.check) \in {0, 3000000, 58400000}
QuoteResolved(input) == input.quoteResolved /\ input.quoteMonthlyMicros \in {0, 3000000, 58400000}
QuoteBridgeValid(input) ==
    /\ input.quoteResolved
    /\ input.usageUnit \in UsageUnits
    /\ input.usageUnit = QuoteUnit(input.check)
    /\ input.quoteUnit = QuoteUnit(input.check)
    /\ input.quoteQuantity = QuoteQuantity(input.check)
    /\ input.quoteQuantityScaled = QuoteQuantityScaled(input.check)
    /\ input.indexedRateAmount = IndexedRateAmount(input.check)
    /\ input.quoteMonthlyMicros = CheckRate(input.rates, input.check)
    /\ input.quoteMonthlyMicros = RateQuoteMicros(input.check)
    /\ input.quoteMonthlyMicros = QuoteMonthlyMicros(input)
    /\ input.quoteAmountScaled = QuoteAmountScaled(input)
    /\ input.sourceDate \in QuoteDates
    /\ input.evaluatedAt \in QuoteDates
    /\ input.effectiveDate \in QuoteDates
    /\ QuoteDateRank(input.effectiveDate) <= QuoteDateRank(input.sourceDate)
    /\ QuoteDateRank(input.sourceDate) <= QuoteDateRank(input.evaluatedAt)
    /\ input.quoteMonthlyMicros \in {0, 3000000, 58400000}
    /\ input.quoteCurrency = USD
    /\ input.quoteResolved => input.quoteFailure = "none"

IntervalRemoved(input) == input.ev.meas.days = MissingMeasurement \/ (input.ev.meas.days \in Int /\ input.ev.meas.days = 0)
IntervalTooShort(input) == input.ev.meas.days \in Int /\ input.ev.meas.days \in 1..29
IntervalExcluded(input) == input.ev.meas.excluded
MeasurementProven(input) ==
    IF input.ev.meas.days = MissingMeasurement THEN FALSE
    ELSE IF input.ev.meas.unused = MissingMeasurement THEN FALSE
    ELSE IF input.ev.deployed = MissingMeasurement THEN FALSE
    ELSE IF input.ev.meas.days \in MinLookback..60
    THEN IF input.ev.meas.unused \in 0..100
         THEN IF input.ev.deployed \in 0..100
              THEN ~input.ev.meas.excluded
                   /\ input.ev.meas.unused <= input.ev.deployed - input.minimum
              ELSE FALSE
         ELSE FALSE
    ELSE FALSE

MeasurementFailure(input) ==
    IF input.ev.meas.excluded THEN "excluded"
    ELSE IF input.ev.meas.days = MissingMeasurement THEN "missing-lookback"
    ELSE IF input.ev.meas.days \in 1..(MinLookback - 1) THEN "short-lookback"
    ELSE IF input.ev.meas.unused = MissingMeasurement THEN "missing-measurement"
    ELSE IF input.ev.meas.unused \in -1..100
         THEN IF input.ev.meas.unused < 0 THEN "invalid-quantity"
              ELSE IF input.ev.deployed = MissingMeasurement THEN "missing-deployed"
                   ELSE IF input.ev.deployed \in 0..100
                        THEN IF input.ev.meas.unused > input.ev.deployed - input.minimum
                             THEN "invalid-quantity"
                             ELSE "none"
                        ELSE "invalid-quantity"
         ELSE "invalid-quantity"

UnusedCost(input) ==
    IF MeasurementProven(input) /\ RatesPresent(input) /\ QuoteResolved(input) /\ QuoteBridgeValid(input)
         THEN input.ev.meas.unused * input.quoteMonthlyMicros
    ELSE "unknown"

OsPolicyFailure(input) ==
    IF input.signalCoverage # "complete" THEN "not-assessed"
    ELSE IF input.standby \/ input.retained THEN "not-assessed"
    ELSE IF input.requests # 0 THEN "no-finding"
    ELSE "none"

EfsPolicyFailure(input) ==
    IF input.signalCoverage # "complete" THEN "not-assessed"
    ELSE IF input.ev.deployed = MissingMeasurement THEN "not-assessed"
    ELSE IF input.activeMounts THEN "not-assessed"
    ELSE IF input.p95 > 20 THEN "no-finding"
    ELSE IF input.minimum < 0 \/ input.minimum > input.ev.deployed THEN "not-assessed"
    ELSE IF input.ev.deployed = 0 THEN "no-finding"
    ELSE "none"

PolicyFailure(input) ==
    IF input.check = "idle-opensearch" THEN OsPolicyFailure(input) ELSE EfsPolicyFailure(input)

PriceMissing(input) == CheckRate(input.rates, input.check) = MissingRate \/ ~input.quoteResolved

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.ev.control = Unknown THEN "not-assessed"
    ELSE IF PolicyFailure(input) # "none" THEN PolicyFailure(input)
    ELSE IF ~MeasurementProven(input) THEN "not-assessed"
    ELSE IF ~DependencyProven(input) THEN "not-assessed"
    ELSE IF PriceMissing(input) THEN "no-economic-claim"
    ELSE IF ~RatesPresent(input) \/ ~QuoteResolved(input) \/ ~QuoteBridgeValid(input) THEN "not-assessed"
    ELSE IF input.threshold < 0 THEN "not-assessed"
    ELSE IF UnusedCost(input) > 0 /\ UnusedCost(input) >= input.threshold THEN "priced"
    ELSE "below-threshold"

\* Unknown evidence is explicitly unknown, never a zero savings observation.
PricedSavings(input) ==
    IF Classify(input) = "priced" THEN UnusedCost(input)
    ELSE IF Classify(input) = "below-threshold" THEN UnusedCost(input)
    ELSE UnknownSavings

Guidance(input) ==
    IF Classify(input) # "priced"
    THEN "not-recommended"
    ELSE IF input.ev.control \in {Protected, Retention}
         THEN "blocked-by-protection"
         ELSE IF input.ev.control = Unprotected
              THEN "cleanup"
              ELSE "not-recommended"

Result(input) ==
    [id |-> input.check,
     scope |-> input.scope,
     subject |-> input.subject,
     classification |-> Classify(input),
     savings |-> PricedSavings(input),
     guidance |-> Guidance(input),
     reason |-> "none",
     input |-> input]

ConflictResult(input) ==
    [Result(input) EXCEPT
        !.classification = "not-assessed",
        !.savings = UnknownSavings,
        !.guidance = "not-recommended",
        !.reason = ConflictingEvidence]

NoResult ==
    [id |-> "none", scope |-> "none", subject |-> "none",
     classification |-> "not-eligible", savings |-> UnknownSavings,
     guidance |-> "not-recommended", reason |-> "none", input |-> NoInput]

Calls ==
    CASE Scenario = "happy" -> <<OsInput, EfsInput, OsInput>>
              [] Scenario = "failure" -> <<OsInput, ConflictInput, NoIntervalInput, NoScopeInput, CrossAccountInput, CrossSubjectInput, ActiveInput, OtherKindInput, QuoteFailureInput, QuoteRecoveryInput, WrongQuoteCurrencyInput, OsTrafficInput, OsIncompleteInput, EfsBusyInput, NoRatesInput>>
      [] Scenario = "edge" -> <<BoundaryInput, BelowBoundaryInput, AboveBoundaryInput, ProtectedInput,
          EfsExactBoundaryInput, EfsMissingMeasurementInput, EfsMissingDeployedInput,
           EfsShortLookbackInput, EfsExcludedInput, EfsMissingLookbackInput,
           EfsOverBoundInput, EfsNegativeInput, EfsNegativeMissingDeployedInput,
           EfsZeroProvisionedInput>>
CallLimit == Len(Calls)
Identity(result) == <<result.id, result.scope, result.subject>>
SameInputIdentity(left, right) ==
    /\ left.check = right.check
    /\ left.scope = right.scope
    /\ left.subject = right.subject
EvidenceIdentity(input) ==
    [check |-> input.check, ev |-> input.ev, threshold |-> input.threshold,
     scope |-> input.scope, rateScope |-> input.rateScope,
     subject |-> input.subject, rateSubject |-> input.rateSubject,
     deploymentSource |-> input.deploymentSource, signalSource |-> input.signalSource,
     signal |-> input.signal, currency |-> input.currency,
     rateCurrency |-> input.rateCurrency, rateUnit |-> input.rateUnit]
SameObservation(left, right) ==
    /\ EvidenceIdentity(left) = EvidenceIdentity(right)
    /\ left.rates = right.rates
HasConflict(input, priorResults) ==
    \E i \in 1..Len(priorResults) :
        /\ SameInputIdentity(input, priorResults[i].input)
        /\ ~SameObservation(input, priorResults[i].input)

ConsumerProjection(result) ==
    [result EXCEPT !.savings =
        IF result.classification \in {"priced", "below-threshold"} /\ result.reason = "none"
        THEN result.input.ev.meas.unused * result.input.quoteMonthlyMicros
        ELSE UnknownSavings]

VARIABLES phase, call, public_result, consumer_result, history, publication, published
vars == <<phase, call, public_result, consumer_result, history, publication, published>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ published = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           result == IF HasConflict(input, history)
                     THEN ConflictResult(input)
                     ELSE Result(input)
       IN /\ public_result' = result
          /\ consumer_result' = ConsumerProjection(result)
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced" /\ result.guidance = "cleanup"
                            THEN <<result.savings>>
                            ELSE <<>>
          /\ published' =
                IF result.classification = "priced" /\ result.guidance = "cleanup"
                THEN IF ~\E i \in 1..Len(published) : Identity(published[i]) = Identity(result)
                     THEN Append(published, result)
                     ELSE published
                ELSE SelectSeq(published, LAMBDA prior : Identity(prior) # Identity(result))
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
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ \A i \in 1..Len(Calls) : Calls[i].check \in Checks
    /\ Len(Calls) = CallLimit
    /\ public_result.reason \in Reasons
    /\ consumer_result.reason \in Reasons
    /\ Len(history) <= CallLimit
    /\ \A i \in 1..Len(history) : history[i].reason \in Reasons
    /\ ((publication = <<>> \/ publication = <<public_result.savings>>) \/ Len(history) = 0)
    /\ \A i \in 1..Len(published) : published[i].reason \in Reasons
    /\ Len(published) <= Len(history)

\* This invariant deliberately includes the evolving public result; the input
\* domain checks alone would be constant-level and would not check a run.
OutputTypes ==
    /\ public_result.reason \in Reasons
    /\ consumer_result.reason \in Reasons
    /\ public_result.classification \in Classifications
    /\ consumer_result.classification \in Classifications

InputTypesA ==
    \A i \in 1..Len(AllInputs) :
        LET input == AllInputs[i] IN
            /\ input.check \in Checks
            /\ input.ev.kind \in Kinds
            /\ input.ev.meas.unused \in (-999..100 \cup {MissingMeasurement})
            /\ input.ev.meas.days \in (-999..60 \cup {MissingMeasurement})
            /\ input.ev.meas.excluded \in BOOLEAN
            /\ input.ev.deployed \in (-999..100 \cup {MissingMeasurement})
            /\ input.ev.control \in {Unprotected, Protected, Retention, Unknown}

InputTypesB ==
    \A i \in 1..Len(AllInputs) :
        LET input == AllInputs[i] IN
            /\ input.rates.node \in RateDomain
            /\ input.rates.mbps \in RateDomain
            /\ input.scope \in {Scope, OtherScope, Missing}
            /\ input.rateScope \in {Scope, OtherScope, Missing}
            /\ input.subject \in SubjectDomain
            /\ input.rateSubject \in RateSubjectDomain
            /\ input.currency \in {USD}
            /\ input.rateCurrency \in {USD, "EUR"}
            /\ input.deploymentSource \in {OsSource, EfsSource}
            /\ input.signalSource \in {SignalSource, "unaccepted-source"}
            /\ input.signal \in {OpenSearchSignal, EfsSignal, MissingSignal}
            /\ input.rateUnit \in {"NodeMonth", "MbpsMonth", "mbps-month"}
            /\ input.threshold \in {-1, 0, 100000000, 116799999, 116800000, 116800001, 119000000, 120000000}

InputTypesC1 == \A i \in 1..Len(AllInputs) : AllInputs[i].usageUnit \in UsageUnits
InputTypesC2 == \A i \in 1..Len(AllInputs) : AllInputs[i].quoteUnit \in UsageUnits
InputTypesC3 == \A i \in 1..Len(AllInputs) : AllInputs[i].quoteQuantity \in {1, 730}
InputTypesC4 == \A i \in 1..Len(AllInputs) : AllInputs[i].quoteQuantityScaled \in {10, 7300}
InputTypesC5 == \A i \in 1..Len(AllInputs) : AllInputs[i].indexedRateAmount \in {80000, 3000000}
InputTypesC6 == \A i \in 1..Len(AllInputs) : AllInputs[i].quoteAmountScaled \in {58400000, 3000000}
InputTypesC7 == \A i \in 1..Len(AllInputs) : AllInputs[i].quoteMonthlyMicros \in {MissingRate, 3000000, 58400000}
InputTypesC8 == \A i \in 1..Len(AllInputs) : AllInputs[i].sourceDate \in QuoteDates
InputTypesC9 == \A i \in 1..Len(AllInputs) : AllInputs[i].evaluatedAt \in QuoteDates
InputTypesC10 == \A i \in 1..Len(AllInputs) : AllInputs[i].effectiveDate \in QuoteDates
InputTypesC11 == \A i \in 1..Len(AllInputs) : AllInputs[i].quoteCurrency \in QuoteCurrencies
InputTypesC12 == \A i \in 1..Len(AllInputs) : AllInputs[i].quoteResolved \in BOOLEAN
InputTypesC13 == \A i \in 1..Len(AllInputs) : AllInputs[i].quoteFailure \in {"none", QuoteFailure}
InputTypesD ==
    \A i \in 1..Len(AllInputs) :
        LET input == AllInputs[i] IN
            /\ input.requests \in {0, 5}
            /\ input.standby \in BOOLEAN
            /\ input.retained \in BOOLEAN
            /\ input.p95 \in {10, 21}
            /\ input.activeMounts \in BOOLEAN
            /\ input.minimum \in {0, 10}
            /\ input.signalCoverage \in {"complete", "incomplete"}

PolicySignalCheck ==
    /\ Classify(OsTrafficInput) = "no-finding"
    /\ Classify(OsIncompleteInput) = "not-assessed"
    /\ Classify(OsTrafficInput) # Classify(OsIncompleteInput)
    /\ PricedSavings(OsTrafficInput) = UnknownSavings
    /\ Guidance(OsTrafficInput) = "not-recommended"
    /\ Classify(EfsBusyInput) = "no-finding"
    /\ Classify(EfsActiveInput) = "not-assessed"
    /\ Classify(EfsMinimumInput) = "not-assessed"
    /\ Classify(EfsZeroProvisionedInput) = "no-finding"
    /\ PricedSavings(EfsZeroProvisionedInput) = UnknownSavings
    /\ Guidance(EfsZeroProvisionedInput) = "not-recommended"
    /\ Classify(ActiveInput) = "not-assessed"
    /\ PricedSavings(ActiveInput) = UnknownSavings
    /\ Classify(NoRatesInput) = "no-economic-claim"
    /\ Classify(QuoteFailureInput) = "no-economic-claim"
    /\ PricedSavings(NoRatesInput) = UnknownSavings
    /\ Guidance(NoRatesInput) = "not-recommended"
    /\ Classify(NegativeRateInput) = "not-assessed"

EligibilityIsolatesCheck ==
    /\ (Len(history) > 0 =>
         (Eligible(public_result.input) <=> public_result.classification # "not-eligible"))
    /\ Classify(OtherKindInput) = "not-eligible"
    /\ Classify(OsInput) = "priced"
    /\ Classify(EfsInput) = "priced"
    /\ Classify(ActiveInput) = "not-assessed"
    /\ UnusedCost(OsInput) = 4 * 58400000
    /\ UnusedCost(OsInput) # 5 * 58400000
    /\ UnusedCost(EfsInput) = 40 * 3000000
    /\ UnusedCost(EfsInput) # 64 * 3000000

ThresholdEitherSide ==
    /\ (Len(history) > 0 =>
         IF public_result.reason # ConflictingEvidence
            /\ Eligible(public_result.input)
            /\ PolicyFailure(public_result.input) = "none"
            /\ DependencyProven(public_result.input)
            /\ MeasurementProven(public_result.input)
            /\ RatesPresent(public_result.input)
            /\ QuoteResolved(public_result.input)
            /\ QuoteBridgeValid(public_result.input)
            /\ public_result.input.threshold >= 0
         THEN (public_result.classification = "priced"
               <=> UnusedCost(public_result.input) > 0
                   /\ UnusedCost(public_result.input) >= public_result.input.threshold)
              /\ (public_result.classification = "below-threshold"
                  <=> ~(UnusedCost(public_result.input) > 0
                        /\ UnusedCost(public_result.input) >= public_result.input.threshold))
         ELSE TRUE)
    /\ UnusedCost(BoundaryInput) = 116800000
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(BelowBoundaryInput) = "below-threshold"
    /\ Classify(AboveBoundaryInput) = "priced"
    /\ EfsExactBoundaryInput.threshold = 120000000
    /\ Classify(EfsExactBoundaryInput) = "priced"

NotAssessedCheckA ==
    /\ (public_result.classification = "not-assessed" => public_result.savings = UnknownSavings)
    /\ Classify(EfsExactBoundaryInput) = "priced"
    /\ MeasurementFailure(EfsExactBoundaryInput) = "none"
    /\ Classify(EfsMissingLookbackInput) = "not-assessed"
    /\ MeasurementFailure(EfsMissingLookbackInput) = "missing-lookback"
    /\ Classify(EfsMissingMeasurementInput) = "not-assessed"
    /\ MeasurementFailure(EfsMissingMeasurementInput) = "missing-measurement"
    /\ Classify(EfsMissingDeployedInput) = "not-assessed"
    /\ MeasurementFailure(EfsMissingDeployedInput) = "missing-deployed"
    /\ Classify(EfsShortLookbackInput) = "not-assessed"
    /\ MeasurementFailure(EfsShortLookbackInput) = "short-lookback"
    /\ Classify(EfsExcludedInput) = "not-assessed"
    /\ MeasurementFailure(EfsExcludedInput) = "excluded"
    /\ Classify(EfsOverBoundInput) = "not-assessed"
    /\ MeasurementFailure(EfsOverBoundInput) = "invalid-quantity"
    /\ Classify(EfsNegativeInput) = "not-assessed"
    /\ MeasurementFailure(EfsNegativeInput) = "invalid-quantity"
    /\ Classify(EfsNegativeMissingDeployedInput) = "not-assessed"
    /\ MeasurementFailure(EfsNegativeMissingDeployedInput) = "invalid-quantity"

NotAssessedCheckB ==
    /\ Classify(QuoteFailureInput) = "no-economic-claim"
    /\ Classify(WrongQuoteCurrencyInput) = "no-economic-claim"
    /\ ~QuoteResolved(WrongQuoteCurrencyInput)
    /\ WrongQuoteCurrencyInput.quoteCurrency = "EUR"
    /\ PricedSavings(WrongQuoteCurrencyInput) = UnknownSavings
    /\ Classify(QuoteRecoveryInput) = "priced"
    /\ PricedSavings(QuoteRecoveryInput) = 233600000
    /\ PricedSavings(QuoteFailureInput) = UnknownSavings
    /\ Classify(FutureQuoteInput) = "no-economic-claim"
    /\ \A i \in 1..Len(AllInputs) :
         Classify(AllInputs[i]) \in {"not-assessed", "no-finding", "no-economic-claim"} => PricedSavings(AllInputs[i]) = UnknownSavings

NotAssessedCheckC ==
    /\ Classify(NoRatesInput) = "no-economic-claim"
    /\ Classify(NoScopeInput) = "not-assessed"
    /\ Classify(NoPriceScopeInput) = "not-assessed"
    /\ Classify(NoSubjectInput) = "not-assessed"
    /\ Classify(CrossAccountInput) = "not-assessed"
    /\ Classify(CrossSubjectInput) = "not-assessed"
    /\ Classify(WrongCurrencyInput) = "not-assessed"
    /\ Classify(WrongUnitInput) = "not-assessed"
    /\ Classify(NegativeRateInput) = "not-assessed"
    /\ Classify(NegativeThresholdInput) = "not-assessed"
    /\ Classify(ZeroThresholdInput) = "below-threshold"
    /\ Classify(WrongSourceInput) = "not-assessed"
    /\ Classify(WrongSignalInput) = "not-assessed"
    /\ Classify(MissingSignalInput) = "not-assessed"
    /\ PricedSavings(WrongSignalInput) = UnknownSavings
    /\ PricedSavings(MissingSignalInput) = UnknownSavings
    /\ Classify(ShortIntervalInput) = "not-assessed"
    /\ Classify(ExcludedIntervalInput) = "not-assessed"
    /\ Classify(MissingMeasurementInput) = "not-assessed"
    /\ Classify(MissingDeployedInput) = "not-assessed"
    /\ Classify(UnknownControlInput) = "not-assessed"
    /\ PricedSavings(UnknownControlInput) = UnknownSavings
    /\ Guidance(UnknownControlInput) = "not-recommended"

PricedSavingsEqualsCost ==
    /\ (public_result.classification = "priced" =>
         public_result.savings = UnusedCost(public_result.input))
    /\ \A i \in 1..Len(AllInputs) :
         Classify(AllInputs[i]) = "priced" => PricedSavings(AllInputs[i]) = UnusedCost(AllInputs[i])

ProtectionBlocksPublication ==
    /\ (Len(history) > 0 /\ public_result.input.ev.control \in {Protected, Retention} => publication = <<>>)
    /\ \A i \in 1..Len(published) : published[i].input.ev.control \notin {Protected, Retention}
    /\ Guidance(ProtectedInput) = "blocked-by-protection"
    /\ Guidance(RetentionInput) = "blocked-by-protection"
    /\ Classify(RetentionInput) = "priced"
    /\ Guidance(OsInput) = "cleanup"
    /\ Guidance(NoRatesInput) = "not-recommended"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i].input = Calls[i]
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.guidance # "cleanup" => publication = <<>>)
    /\ (public_result.classification = "priced" /\ public_result.guidance = "cleanup"
        => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
    /\ \A i \in 1..Len(published) :
         published[i].classification = "priced" /\ published[i].guidance = "cleanup"
    /\ \A i \in 1..Len(published) :
         \A j \in 1..Len(published) :
           i # j => Identity(published[i]) # Identity(published[j])

ConflictSuppressesPublication ==
    /\ \A i \in 1..Len(history) :
         (history[i].reason = ConflictingEvidence =>
          /\ history[i].classification = "not-assessed"
          /\ history[i].savings = UnknownSavings
          /\ history[i].guidance = "not-recommended"
          /\ \A j \in 1..Len(published) :
               Identity(published[j]) # Identity(history[i]))
    /\ (public_result.reason = ConflictingEvidence => publication = <<>>)
    /\ \A j \in 1..Len(published) : published[j].reason # ConflictingEvidence

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(OsInput)
    /\ history[2] = Result(EfsInput)
    /\ history[3] = Result(OsInput)
    /\ history[1] = history[3]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 233600000
    /\ history[2].classification = "priced"
    /\ history[2].savings = 120000000
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<233600000>>
    /\ published = <<Result(OsInput), Result(EfsInput)>>

ValidThenConflictWitness ==
    /\ Len(history) >= 2
    /\ history[1] = Result(OsInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 233600000
    /\ history[2] = ConflictResult(ConflictInput)
    /\ history[2].reason = ConflictingEvidence
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = UnknownSavings
    /\ \A i \in 1..Len(published) :
         Identity(published[i]) # Identity(history[2])

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 15
    /\ ValidThenConflictWitness
    /\ history[1].savings = 233600000
    /\ history[3] = Result(NoIntervalInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = UnknownSavings
    /\ history[4] = Result(NoScopeInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = UnknownSavings
    /\ history[5] = Result(CrossAccountInput)
    /\ history[5].classification = "not-assessed"
    /\ history[5].savings = UnknownSavings
    /\ history[6] = Result(CrossSubjectInput)
    /\ history[6].classification = "not-assessed"
    /\ history[6].savings = UnknownSavings
    /\ history[7] = Result(ActiveInput)
    /\ history[7].classification = "not-assessed"
    /\ history[7].savings = UnknownSavings
    /\ history[8] = Result(OtherKindInput)
    /\ history[8].classification = "not-eligible"
    /\ history[8].savings = UnknownSavings
    /\ history[9] = Result(QuoteFailureInput)
    /\ history[9].input.quoteMonthlyMicros = MissingRate
    /\ history[9].classification = "no-economic-claim"
    /\ history[9].savings = UnknownSavings
    /\ history[9].guidance = "not-recommended"
    /\ history[10] = Result(QuoteRecoveryInput)
    /\ history[10].classification = "priced"
    /\ history[10].savings = 233600000
    /\ history[10].subject = history[9].subject
    /\ history[11] = Result(WrongQuoteCurrencyInput)
    /\ history[11].classification = "no-economic-claim"
    /\ history[11].savings = UnknownSavings
    /\ history[11].guidance = "not-recommended"
    /\ history[11].subject = history[10].subject
    /\ history[11].input.quoteResolved = FALSE
    /\ history[11].input.quoteFailure = QuoteFailure
    /\ history[11].input.quoteCurrency = "EUR"
    /\ history[11].input.quoteMonthlyMicros = MissingRate
    /\ ~QuoteBridgeValid(history[11].input)
    /\ history[12] = Result(OsTrafficInput)
    /\ history[12].classification = "no-finding"
    /\ history[12].savings = UnknownSavings
    /\ history[13] = Result(OsIncompleteInput)
    /\ history[13].classification = "not-assessed"
    /\ history[13].savings = UnknownSavings
    /\ history[14] = Result(EfsBusyInput)
    /\ history[14].classification = "no-finding"
    /\ history[14].savings = UnknownSavings
    /\ history[15] = Result(NoRatesInput)
    /\ history[15].classification = "no-economic-claim"
    /\ history[15].savings = UnknownSavings
    /\ public_result = history[15]
    /\ consumer_result = history[15]
    /\ publication = <<>>
    /\ published = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 14
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 116800000
    /\ history[2] = Result(BelowBoundaryInput)
    /\ history[2].classification = "below-threshold"
    /\ history[3] = Result(AboveBoundaryInput)
    /\ history[3].classification = "priced"
    /\ history[4] = Result(ProtectedInput)
    /\ history[4].classification = "priced"
    /\ history[4].guidance = "blocked-by-protection"
    /\ history[5] = Result(EfsExactBoundaryInput)
    /\ history[5].classification = "priced"
    /\ history[5].savings = 120000000
    /\ history[6] = Result(EfsMissingMeasurementInput)
    /\ history[6].classification = "not-assessed"
    /\ history[6].savings = UnknownSavings
    /\ history[7] = Result(EfsMissingDeployedInput)
    /\ history[7].classification = "not-assessed"
    /\ history[7].savings = UnknownSavings
    /\ history[8] = Result(EfsShortLookbackInput)
    /\ history[8].classification = "not-assessed"
    /\ history[8].savings = UnknownSavings
    /\ history[9] = Result(EfsExcludedInput)
    /\ history[9].classification = "not-assessed"
    /\ history[9].savings = UnknownSavings
    /\ history[10] = Result(EfsMissingLookbackInput)
    /\ history[10].classification = "not-assessed"
    /\ history[10].savings = UnknownSavings
    /\ history[11] = Result(EfsOverBoundInput)
    /\ history[11].classification = "not-assessed"
    /\ history[11].savings = UnknownSavings
    /\ history[12] = Result(EfsNegativeInput)
    /\ history[12].classification = "not-assessed"
    /\ history[12].savings = UnknownSavings
    /\ history[13] = Result(EfsNegativeMissingDeployedInput)
    /\ history[13].classification = "not-assessed"
    /\ history[13].savings = UnknownSavings
    /\ history[14] = Result(EfsZeroProvisionedInput)
    /\ history[14].classification = "no-finding"
    /\ history[14].savings = UnknownSavings
    /\ history[14].guidance = "not-recommended"
    /\ publication = <<>>
    /\ published = <<Result(BoundaryInput), Result(AboveBoundaryInput), Result(EfsExactBoundaryInput)>>
    /\ public_result = history[14]
    /\ consumer_result = history[14]

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
=============================================================================
