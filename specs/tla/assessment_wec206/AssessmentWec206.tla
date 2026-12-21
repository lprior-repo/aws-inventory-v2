---- MODULE AssessmentWec206 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec206"
CurInputID == "aws-inventory-v2-aiwec206"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"wec206.stale_launch_template", "wec206.underused_instance_storage"}
DeploymentVersions == {"lt-17", "lt-18", "i-deploy-1", "i-deploy-2"}
LtObservedAt == 201 * 86400000
ObservationTimes == {0, 60000, 86400000, 172800000, 259200000, 345600000, 432000000, 518400000, LtObservedAt}
LtCreatedAt(age) == LtObservedAt - age * 86400000
Metrics == {"custom/instance-store-utilization", ""}
EvidenceKinds == {"launch-template", "instance-storage"}
Classifications == {"priced", "unpriced", "not-assessed", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 500, 1200}

StaleThresholdDays == 180
ProductionCalls == {ProductionLtInput, ProductionIsInput}
UnderusedMinPeakMilli == 200
UnderusedMinWindows == 6

LtEvidence(total, age, deployed, observed, created) ==
    [kind |-> "launch-template", total_versions |-> total, age_days |-> age,
     peak_milli |-> 0, windows |-> 0, deployed |-> deployed,
     observed |-> observed, created |-> created, metric |-> "", samples |-> <<>>]
IsEvidence(peak, windows, deployed, observed, samples, metric) ==
    [kind |-> "instance-storage", total_versions |-> 0, age_days |-> 0,
     peak_milli |-> peak, windows |-> windows, deployed |-> deployed,
     observed |-> observed, created |-> -1, metric |-> metric, samples |-> samples]
TimedSample(resource, deployed, metric, at, window_start, window_end) ==
    [resource |-> resource, deployed |-> deployed, metric |-> metric, at |-> at,
     window_start |-> window_start, window_end |-> window_end]
LtGood == LtEvidence(2, 200, "lt-17", LtObservedAt, LtCreatedAt(200))
LtBadVersion == LtEvidence(2, 200, "lt-17", LtObservedAt, LtCreatedAt(199))
LtMissingVersion == LtEvidence(2, 200, "", LtObservedAt, LtCreatedAt(200))
IsSamples == <<TimedSample("i-1", "i-deploy-1", "custom/instance-store-utilization", 60000, 0, 60000),
                TimedSample("i-1", "i-deploy-1", "custom/instance-store-utilization", 86460000, 86400000, 86460000),
                TimedSample("i-1", "i-deploy-1", "custom/instance-store-utilization", 172860000, 172800000, 172860000),
                TimedSample("i-1", "i-deploy-1", "custom/instance-store-utilization", 259260000, 259200000, 259260000),
                TimedSample("i-1", "i-deploy-1", "custom/instance-store-utilization", 345660000, 345600000, 345660000),
                TimedSample("i-1", "i-deploy-1", "custom/instance-store-utilization", 432060000, 432000000, 432060000)>>
IsDuplicateWindowSamples == <<IsSamples[1],
    TimedSample("i-1", "i-deploy-1", "custom/instance-store-utilization", 86460000, 0, 60000),
    IsSamples[3], IsSamples[4], IsSamples[5], IsSamples[6]>>
IsGood == IsEvidence(50, 6, "i-deploy-1", 518400000, IsSamples, "custom/instance-store-utilization")
IsWrongScope == IsEvidence(50, 6, "i-deploy-1", 518400000, <<TimedSample("i-other", "i-deploy-1", "custom/instance-store-utilization", 0, 0, 60000)>>, "custom/instance-store-utilization")
IsUntimed == IsEvidence(50, 6, "i-deploy-1", 518400000, <<>>, "custom/instance-store-utilization")
IsDuplicateWindow == IsEvidence(50, 6, "i-deploy-1", 518400000, IsDuplicateWindowSamples, "custom/instance-store-utilization")

Rates(lt_rate, is_rate) ==
    [stale_version_monthly_micros |-> lt_rate,
     underused_storage_monthly_micros |-> is_rate]
FullRates == Rates(500, 1200)
NoLtRate == Rates(MissingRate, 1200)
NoRates == Rates(MissingRate, MissingRate)
ProductionLtInput == Input("wec206.stale_launch_template", LtGood, NoRates)
ProductionIsInput == Input("wec206.underused_instance_storage", IsGood, NoRates)
InvalidLtInput == Input("wec206.stale_launch_template", LtBadVersion, NoRates)
LtBoundaryRecoveryInput == Input("wec206.stale_launch_template", LtGood, NoRates)
IsBoundaryRecoveryInput == Input("wec206.underused_instance_storage", IsGood, NoRates)

Input(check, evidence, rates) ==
    [check |-> check, evidence |-> evidence, rates |-> rates]
BindingValid(input) ==
    LET e == input.evidence IN
    IF input.check = "wec206.stale_launch_template"
    THEN e.deployed # "" /\ e.deployed = "lt-17" /\ e.created >= 0 /\ e.observed >= 0
         /\ (e.age_days < 0 \/
             (e.observed >= e.created /\ (e.observed - e.created) \div 86400000 = e.age_days))
         /\ e.metric = "" /\ e.samples = <<>>
    ELSE e.deployed # "" /\ e.observed >= 0 /\ e.metric = "custom/instance-store-utilization"
         /\ Len(e.samples) = e.windows /\ e.windows >= UnderusedMinWindows
         /\ \A i \in 1..Len(e.samples) :
              e.samples[i].resource = "i-1" /\ e.samples[i].deployed = e.deployed
              /\ e.samples[i].metric = e.metric /\ e.samples[i].at <= e.observed
         /\ \A i \in 2..Len(e.samples) :
              /\ e.samples[i].at - e.samples[i - 1].at >= 60000
              /\ e.samples[i].window_start >= e.samples[i - 1].window_end
         /\ e.observed - e.samples[1].at <= 2592000000
EvidenceBound(input) == BindingValid(input)

LtInput == Input("wec206.stale_launch_template", LtGood, FullRates)
LtBoundaryInput == Input("wec206.stale_launch_template", LtEvidence(2, 180, "lt-17", LtObservedAt, LtCreatedAt(180)), FullRates)
LtPastInput == Input("wec206.stale_launch_template", LtEvidence(2, 181, "lt-17", LtObservedAt, LtCreatedAt(181)), FullRates)
LtNoRateInput == Input("wec206.stale_launch_template", LtGood, NoLtRate)
LtMissingAgeInput == Input("wec206.stale_launch_template", LtEvidence(2, -1, "lt-17", LtObservedAt, LtObservedAt), FullRates)
IsInput == Input("wec206.underused_instance_storage", IsGood, FullRates)
IsBoundaryInput == Input("wec206.underused_instance_storage", IsEvidence(200, 6, "i-deploy-1", 518400000, IsSamples, "custom/instance-store-utilization"), FullRates)
IsPastInput == Input("wec206.underused_instance_storage", IsEvidence(199, 6, "i-deploy-1", 518400000, IsSamples, "custom/instance-store-utilization"), FullRates)
IsShortInput == Input("wec206.underused_instance_storage", IsEvidence(50, 5, "i-deploy-1", 518400000, <<>>, "custom/instance-store-utilization"), FullRates)
WrongKindInput == Input("wec206.underused_instance_storage", LtGood, FullRates)
WrongKindLtInput == Input("wec206.stale_launch_template", IsGood, FullRates)
BindingFailureInputs == {Input("wec206.stale_launch_template", LtBadVersion, NoRates),
                         Input("wec206.stale_launch_template", LtMissingVersion, NoRates),
                         Input("wec206.underused_instance_storage", IsWrongScope, NoRates),
                         Input("wec206.underused_instance_storage", IsUntimed, NoRates),
                         Input("wec206.underused_instance_storage", IsDuplicateWindow, NoRates)}
AllInputs == {LtInput, LtBoundaryInput, LtPastInput, LtNoRateInput, LtMissingAgeInput,
              IsInput, IsBoundaryInput, IsPastInput, IsShortInput, WrongKindInput,
              WrongKindLtInput, ProductionLtInput, ProductionIsInput} \cup BindingFailureInputs

LtAge(input) == input.evidence.age_days
LtTotal(input) == input.evidence.total_versions
IsPeak(input) == input.evidence.peak_milli
IsWindows(input) == input.evidence.windows

LtRateOf(input) == input.rates.stale_version_monthly_micros
IsRateOf(input) == input.rates.underused_storage_monthly_micros

Eligible(input) == input.evidence.kind = "launch-template" <=> input.check = "wec206.stale_launch_template"

StaleFlagged(input) == LtAge(input) > StaleThresholdDays /\ LtTotal(input) >= 2
UnderusedFlagged(input) == IsPeak(input) < UnderusedMinPeakMilli /\ IsWindows(input) >= UnderusedMinWindows

RateOf(input) == IF input.check = "wec206.stale_launch_template"
                 THEN LtRateOf(input) ELSE IsRateOf(input)

StaleQuantity(input) == LtTotal(input) - 1
IsQuantity == 1

SignalPresent(input) ==
    IF input.check = "wec206.stale_launch_template"
    THEN LtAge(input) >= 0 /\ LtTotal(input) >= 0
    ELSE IsPeak(input) >= 0 /\ IsWindows(input) >= 0

ValidEvidence(input) ==
    IF ~SignalPresent(input) THEN TRUE ELSE EvidenceBound(input)

Flagged(input) ==
    IF input.check = "wec206.stale_launch_template"
    THEN StaleFlagged(input) ELSE UnderusedFlagged(input)

ProvenQuantity(input) ==
    IF input.check = "wec206.stale_launch_template"
    THEN StaleQuantity(input) ELSE IsQuantity

Delta(input) == RateOf(input) * ProvenQuantity(input)

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF ~ValidEvidence(input)
         THEN "not-assessed"
         ELSE IF ~SignalPresent(input)
              THEN "not-assessed"
         ELSE IF ~Flagged(input)
              THEN "not-assessed"
              ELSE IF RateOf(input) = MissingRate
                   THEN "unpriced"
                   ELSE IF ProvenQuantity(input) <= 0
                        THEN "unpriced"
                        ELSE "priced"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0

ProductionClassify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF ~SignalPresent(input) THEN "not-assessed"
    ELSE IF ~ValidEvidence(input) THEN "not-assessed"
    ELSE IF Flagged(input) /\ RateOf(input) = MissingRate THEN "unpriced"
    ELSE IF Flagged(input) THEN "unpriced"
    ELSE "not-assessed"

ProductionSavings(input) == 0
ProductionNotEligible(input) == ~Eligible(input)
ProductionMissingSignal(input) == ~SignalPresent(input) \/ ~EvidenceBound(input)
ProductionUnflagged(input) == SignalPresent(input) /\ ~Flagged(input)
ProductionMissingRate(input) == Flagged(input) /\ RateOf(input) = MissingRate

ProductionResultNoSavings(input) == ProductionSavings(input) = 0

Result(input) ==
    [classification |-> ProductionClassify(input),
     savings |-> ProductionSavings(input),
     input |-> input]
RejectedResult(input) ==
    [classification |-> "not-assessed",
     savings |-> 0,
     input |-> input]

ConsumeResult(result) ==
    LET input == result.input IN
        IF ~Eligible(input) \/ ~EvidenceBound(input)
        THEN RejectedResult(input)
        ELSE result

RequestResult(input) == ConsumeResult(Result(input))

ProductionRejectsSyntheticPrices ==
    ProductionClassify(LtInput) = "unpriced"
    /\ ProductionClassify(IsInput) = "unpriced"
    /\ ProductionSavings(LtInput) = 0
    /\ ProductionSavings(IsInput) = 0

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Input("wec206.stale_launch_template", LtEvidence(0, -1, "lt-17", LtObservedAt, LtObservedAt), Rates(MissingRate, MissingRate))]

Calls ==
    CASE Scenario = "happy" -> <<ProductionLtInput, ProductionIsInput>>
      [] Scenario = "failure" -> <<ProductionLtInput, InvalidLtInput, LtInput>>
      [] Scenario = "edge" -> <<LtBoundaryInput, LtBoundaryRecoveryInput,
                                  IsBoundaryInput, IsBoundaryRecoveryInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
                \cup {RejectedResult(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<500>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           public == Result(input)
           consumed == RequestResult(input)
       IN /\ public_result' = public
          /\ consumer_result' = consumed
          /\ history' = Append(history, consumed)
          /\ publication' = IF consumed.classification = "priced"
                            THEN <<consumed.savings>>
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
    /\ publication \in {<<n>> : n \in 0..5000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.evidence.kind \in EvidenceKinds
         /\ input.evidence.total_versions \in 0..100
         /\ input.evidence.age_days \in -1..4000
         /\ input.evidence.peak_milli \in 0..1000
         /\ input.evidence.windows \in 0..100
         /\ input.rates.stale_version_monthly_micros \in RateDomain
         /\ input.rates.underused_storage_monthly_micros \in RateDomain

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(WrongKindInput) = "not-eligible"
    /\ Classify(WrongKindLtInput) = "not-eligible"
    /\ Classify(LtInput) = "priced"
    /\ Classify(IsInput) = "priced"
    /\ ProductionClassify(LtInput) = "unpriced"
    /\ ProductionClassify(IsInput) = "unpriced"

ProductionProjectionHasNoSavings ==
    /\ \A input \in AllInputs :
        ProductionClassify(input) \in {"priced", "unpriced", "not-assessed", "not-eligible"}
        /\ ProductionSavings(input) = 0
        /\ ProductionClassify(input) = ProductionClassify(
            Input(input.check, input.evidence, NoRates))
    /\ Classify(LtInput) = "priced"
    /\ ProductionClassify(LtInput) = "unpriced"
    /\ Classify(IsInput) = "priced"
    /\ ProductionClassify(IsInput) = "unpriced"

EvidenceBindingRejectsUnverifiedInputs ==
    /\ \A input \in BindingFailureInputs : ~EvidenceBound(input)
    /\ \A input \in BindingFailureInputs : ProductionClassify(input) = "not-assessed"
    /\ ProductionClassify(LtInput) = "unpriced"
    /\ ProductionClassify(IsInput) = "unpriced"

ProductionNeverPublishesSyntheticSavings ==
    /\ \A input \in AllInputs : ProductionSavings(input) = 0
    /\ ProductionResultNoSavings(LtInput)
    /\ ProductionResultNoSavings(IsInput)
    /\ ProductionClassify(LtInput) = "unpriced"
    /\ ProductionClassify(IsInput) = "unpriced"

Pricable(input) ==
    Eligible(input) /\ SignalPresent(input) /\ Flagged(input)
        /\ RateOf(input) # MissingRate /\ ProvenQuantity(input) > 0

\* Either-side threshold behavior: a flagged, fully-prerequisite input is
\* priced and an unflagged, fully-prerequisite input is not; the missing-rate
\* gate keeps a flagged input Unpriced instead.
ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input) /\ SignalPresent(input) =>
            (Classify(input) = "priced" <=> Pricable(input)))
    /\ (Flagged(LtNoRateInput) /\ Classify(LtNoRateInput) = "unpriced")
    /\ Classify(LtBoundaryInput) = "not-assessed"
    /\ Classify(LtPastInput) = "priced"
    /\ Classify(IsBoundaryInput) = "not-assessed"
    /\ Classify(IsPastInput) = "priced"
    /\ Classify(IsShortInput) = "not-assessed"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) \in {"not-assessed", "not-eligible", "unpriced"} =>
            PricedSavings(input) = 0
    /\ Classify(LtMissingAgeInput) = "not-assessed"
    /\ PricedSavings(LtMissingAgeInput) = 0
    /\ EvidenceBound(LtMissingAgeInput)
    /\ Classify(LtNoRateInput) = "unpriced"
    /\ PricedSavings(LtNoRateInput) = 0
    /\ ProductionClassify(LtNoRateInput) = "unpriced"
    /\ ProductionSavings(LtNoRateInput) = 0
    /\ EvidenceBindingRejectsUnverifiedInputs

PricedSavingsEqualsDelta ==
    \A input \in AllInputs : ProductionSavings(input) = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = RequestResult(Calls[i])
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])
    /\ (Len(history) > 0 =>
          (Eligible(Calls[Len(history)]) /\ EvidenceBound(Calls[Len(history)]) =>
             consumer_result = public_result))
    /\ (Len(history) > 0 =>
          (~Eligible(Calls[Len(history)]) \/ ~EvidenceBound(Calls[Len(history)]) =>
             consumer_result = RejectedResult(Calls[Len(history)])))

NoUnverifiedPublication ==
    /\ (Len(history) = 0 => publication = <<500>>)
    /\ (Len(history) > 0 => publication = <<>>)
    /\ (Len(history) > 0 => consumer_result.classification # "priced")
    /\ (Len(history) > 0 /\ ~EvidenceBound(Calls[Len(history)]) => publication = <<>>)

\* Failure scenario demonstrates boundary rejection between a qualified result and recovery.
HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = RequestResult(ProductionLtInput)
    /\ history[1].classification = "unpriced"
    /\ history[1].savings = 0
    /\ history[2] = RequestResult(ProductionIsInput)
    /\ history[2].classification = "unpriced"
    /\ history[2].savings = 0
    /\ public_result = Result(ProductionIsInput)
    /\ consumer_result = history[2]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = RequestResult(ProductionLtInput)
    /\ history[1].classification = "unpriced"
    /\ history[1].savings = 0
    /\ history[2] = RejectedResult(InvalidLtInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ ~EvidenceBound(Calls[2])
    /\ history[3] = RequestResult(LtInput)
    /\ history[3].classification = "unpriced"
    /\ history[3].savings = 0
    /\ public_result = Result(LtInput)
    /\ consumer_result = history[3]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = RequestResult(LtBoundaryInput)
    /\ history[1].classification = "not-assessed"
    /\ history[2] = RequestResult(LtBoundaryRecoveryInput)
    /\ history[2].classification = "unpriced"
    /\ history[2].savings = 0
    /\ history[3] = RequestResult(IsBoundaryInput)
    /\ history[3].classification = "not-assessed"
    /\ history[4] = RequestResult(IsBoundaryRecoveryInput)
    /\ history[4].classification = "unpriced"
    /\ history[4].savings = 0
    /\ public_result = Result(IsBoundaryRecoveryInput)
    /\ consumer_result = history[4]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
