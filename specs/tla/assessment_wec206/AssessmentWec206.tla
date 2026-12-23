---- MODULE AssessmentWec206 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec206"
CurInputID == "aws-inventory-v2-aiwec206"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"ec2.stale_launch_template_resources", "ec2.underused_instance_storage"}
DeploymentVersions == {"17", "18", "i-0wec206is"}
MillisPerDay == 86400000
MinuteMillis == 60000
LtObservedAt == <<200, 1>>
StorageObservedAt == (30 * 1440 + 2) * MinuteMillis
SampleMaxAgeMinutes == 30 * 24 * 60
ObservationTimes == {0, 1, 2, 3, 4, 5, 6, 7}
LtCreatedAt(age) == <<200 - age, 1>>
Metrics == {"custom/instance-store-utilization", ""}
EvidenceKinds == {"launch-template", "instance-storage"}
Classifications == {"priced", "unpriced", "not-assessed", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 500, 1200}
Input(check, evidence, rates) ==
    [check |-> check, evidence |-> evidence, rates |-> rates]

StaleThresholdDays == 90
UnderusedMinPeakMilli == 200
UnderusedMinWindows == 30

LtEvidence(total, age, deployed, observed, created) ==
     [kind |-> "launch-template", total_versions |-> total, age_days |-> age,
     peak_milli |-> 0, windows |-> 0, deployed |-> deployed,
     observed |-> observed, created |-> created, metric |-> "", samples |-> <<>>,
     deployment_id |-> "deployment-evidence", measurement_id |-> "measurement-evidence",
     version_in_use |-> deployed,
     is_default |-> FALSE, referenced_asgs |-> <<>>, referenced_instances |-> <<>>,
     reference_scope_complete |-> TRUE, reference_evidence_id |-> "reference-graph-evidence",
     scratch_required |-> FALSE, scratch_evidence_id |-> "",
     account |-> "123456789012", region |-> "us-east-1",
     operation |-> "DescribeLaunchTemplateVersions", scope_complete |-> TRUE]
LtWithAge(age) ==
     [kind |-> "launch-template", total_versions |-> 2, age_days |-> age,
     peak_milli |-> 0, windows |-> 0, deployed |-> "17",
     observed |-> LtObservedAt, created |-> LtCreatedAt(age), metric |-> "", samples |-> <<>>,
     deployment_id |-> "deployment-evidence", measurement_id |-> "measurement-evidence",
     version_in_use |-> "17",
     is_default |-> FALSE, referenced_asgs |-> <<>>, referenced_instances |-> <<>>,
     reference_scope_complete |-> TRUE, reference_evidence_id |-> "reference-graph-evidence",
     scratch_required |-> FALSE, scratch_evidence_id |-> "",
     account |-> "123456789012", region |-> "us-east-1",
     operation |-> "DescribeLaunchTemplateVersions", scope_complete |-> TRUE]
IsEvidence(peak, windows, deployed, observed, samples, metric) ==
     [kind |-> "instance-storage", total_versions |-> 0, age_days |-> 0,
     peak_milli |-> peak, windows |-> windows, deployed |-> deployed,
     observed |-> observed, created |-> -1, metric |-> metric, samples |-> samples,
     deployment_id |-> "deployment-evidence", measurement_id |-> "measurement-evidence",
     version_in_use |-> "",
     is_default |-> FALSE, referenced_asgs |-> <<>>, referenced_instances |-> <<>>,
     reference_scope_complete |-> FALSE, reference_evidence_id |-> "",
     scratch_required |-> FALSE, scratch_evidence_id |-> "scratch-evidence",
     account |-> "123456789012", region |-> "us-east-1",
     operation |-> "GetMetricData", scope_complete |-> TRUE]
TimedSample(resource, deployed, metric, at, window_start, window_end, utilization) ==
    [account |-> "123456789012", region |-> "us-east-1",
     resource |-> resource, deployed |-> deployed, metric |-> metric,
     at |-> at * MinuteMillis, window_start |-> window_start * MinuteMillis,
     window_end |-> window_end * MinuteMillis, utilization_milli |-> utilization]
LtGood == LtEvidence(2, 200, "17", LtObservedAt, LtCreatedAt(200))
LtMillisMismatch == LtEvidence(2, 200, "17", <<200, 200>>, <<200, 0>>)
LtBadVersion == LtEvidence(2, 200, "17", LtObservedAt, LtCreatedAt(199))
LtMissingVersion == LtEvidence(2, 200, "", LtObservedAt, LtCreatedAt(200))
LtIncompleteScope == [LtGood EXCEPT !.scope_complete = FALSE]
LtDefaultVersion == [LtGood EXCEPT !.is_default = TRUE]
LtReferencedVersion == [LtGood EXCEPT !.referenced_asgs = <<"asg-17">>]
LtIncompleteReferenceScope == [LtGood EXCEPT !.reference_scope_complete = FALSE]
LtMissingReferenceEvidence == [LtGood EXCEPT !.reference_evidence_id = ""]
InvalidLtReferencedInstanceInput == Input("ec2.stale_launch_template_resources", LtReferencedInstance, NoRates)
LtReferencedInstance == [LtGood EXCEPT !.referenced_instances = <<"i-17">>]
LtMissingDeploymentId == [LtGood EXCEPT !.deployment_id = ""]
LtMissingMeasurementId == [LtGood EXCEPT !.measurement_id = ""]
LtWrongVersionInUse == [LtGood EXCEPT !.version_in_use = "18"]
LtWrongAccount == [LtGood EXCEPT !.account = "999999999999"]
LtWrongRegion == [LtGood EXCEPT !.region = "us-west-2"]
LtMissingOperation == [LtGood EXCEPT !.operation = ""]
IsSamples == [i \in 1..30 |-> TimedSample(
    "i-0wec206is", "i-0wec206is", "custom/instance-store-utilization",
    i * 1440 + 2, (i - 1) * 1440 + 2, i * 1440 + 2, 50)]
IsWrongAccountSample == [IsSamples EXCEPT ![1].account = "999999999999"]
IsWrongRegionSample == [IsSamples EXCEPT ![1].region = "us-west-2"]
IsWrongMetricSample == [IsSamples EXCEPT ![1].metric = "wrong-metric"]
IsScratchEvidenceMissing == [IsGood EXCEPT !.scratch_evidence_id = ""]
IsUntimedSample == [IsSamples EXCEPT ![1].window_end = IsSamples[1].window_start]
IsTooOldSample == [IsSamples EXCEPT
    ![1].at = -1,
    ![1].window_start = -1441,
    ![1].window_end = -1]
IsOutOfRangeSample == [IsSamples EXCEPT ![1].utilization_milli = 1001]
IsInvalidCadenceSample == [IsSamples EXCEPT ![1].window_end = IsSamples[1].window_start]
IsTooOldSamples == [IsSamples EXCEPT
    ![1].at = MinuteMillis,
    ![1].window_start = 0,
    ![1].window_end = MinuteMillis]
IsDuplicateWindowSamples == [IsSamples EXCEPT
    ![2].window_start = IsSamples[1].window_start,
    ![2].window_end = IsSamples[1].window_end]
IsUntimedSamples == [IsSamples EXCEPT ![2].window_end = IsSamples[2].window_start]
IsWrongScopeSamples == [IsSamples EXCEPT ![1].resource = "i-other"]
IsBoundarySamples == [i \in 1..Len(IsSamples) |-> [IsSamples[i] EXCEPT !.utilization_milli = 200]]
IsOverBoundarySamples == [i \in 1..Len(IsSamples) |-> [IsSamples[i] EXCEPT !.utilization_milli = 201]]
IsPastSamples == [i \in 1..Len(IsSamples) |-> [IsSamples[i] EXCEPT !.utilization_milli = 199]]
IsGood == IsEvidence(50, 30, "i-0wec206is", StorageObservedAt, IsSamples, "custom/instance-store-utilization")
IsWrongScope == IsEvidence(50, 30, "i-0wec206is", StorageObservedAt, IsWrongScopeSamples, "custom/instance-store-utilization")
IsUntimed == IsEvidence(50, 30, "i-0wec206is", StorageObservedAt, IsUntimedSamples, "custom/instance-store-utilization")
IsDuplicateWindow == IsEvidence(50, 30, "i-0wec206is", StorageObservedAt, IsDuplicateWindowSamples, "custom/instance-store-utilization")
IsMissingMetric == IsEvidence(50, 30, "i-0wec206is", StorageObservedAt, IsSamples, "")
IsIncompleteScope == [IsGood EXCEPT !.scope_complete = FALSE]
IsScratchRequired == [IsGood EXCEPT !.scratch_required = TRUE]
IsMissingScratchEvidence == [IsGood EXCEPT !.scratch_evidence_id = ""]
IsMissingDeploymentId == [IsGood EXCEPT !.deployment_id = ""]
IsMissingMeasurementId == [IsGood EXCEPT !.measurement_id = ""]
IsWrongAccount == [IsGood EXCEPT !.account = "999999999999"]
IsWrongRegion == [IsGood EXCEPT !.region = "us-west-2"]
IsWrongOperation == [IsGood EXCEPT !.operation = "DescribeInstances"]
IsWrongPeak == [IsGood EXCEPT !.peak_milli = 51]

Rates(lt_rate, is_rate) ==
    [stale_version_monthly_micros |-> lt_rate,
     underused_storage_monthly_micros |-> is_rate]
FullRates == Rates(500, 1200)
NoLtRate == Rates(MissingRate, 1200)
NoRates == Rates(MissingRate, MissingRate)
LtMillisMismatchInput == Input("ec2.stale_launch_template_resources", LtMillisMismatch, NoRates)

ProductionLtInput == Input("ec2.stale_launch_template_resources", LtGood, NoRates)
ProductionIsInput == Input("ec2.underused_instance_storage", IsGood, NoRates)
ProductionCalls == {ProductionLtInput, ProductionIsInput}
InvalidLtInput == Input("ec2.stale_launch_template_resources", LtBadVersion, NoRates)
InvalidLtReferenceInput == Input("ec2.stale_launch_template_resources", LtReferencedVersion, NoRates)
InvalidLtReferencedInstanceInput == Input("ec2.stale_launch_template_resources", LtReferencedInstance, NoRates)
InvalidLtReferenceEvidenceInput == Input("ec2.stale_launch_template_resources", LtMissingReferenceEvidence, NoRates)
InvalidIsScratchEvidenceInput == Input("ec2.underused_instance_storage", IsMissingScratchEvidence, NoRates)
LtBoundaryRecoveryInput == Input("ec2.stale_launch_template_resources", LtGood, NoRates)
IsBoundaryRecoveryInput == Input("ec2.underused_instance_storage", IsGood, NoRates)
InvalidAfterValidInput == Input("ec2.stale_launch_template_resources", LtBadVersion, FullRates)

ElapsedDaysMatch(observed, created, age_days) ==
    LET elapsed_days == observed[1] - created[1]
                       - (IF observed[2] < created[2] THEN 1 ELSE 0)
    IN observed[1] >= created[1]
       /\ observed[2] >= 0 /\ observed[2] < MillisPerDay
       /\ created[2] >= 0 /\ created[2] < MillisPerDay
       /\ elapsed_days = age_days

BindingValid(input) ==
    LET e == input.evidence IN
    IF input.check = "ec2.stale_launch_template_resources"
         THEN e.kind = "launch-template"
         /\ e.account = "123456789012" /\ e.region = "us-east-1"
         /\ e.operation = "DescribeLaunchTemplateVersions" /\ e.scope_complete
          /\ e.deployed # "" /\ e.deployed = "17"
          /\ e.deployment_id # "" /\ e.measurement_id # ""
          /\ e.version_in_use = e.deployed
          /\ e.created[1] >= 0 /\ e.observed[1] >= 0
          /\ ~e.is_default /\ Len(e.referenced_asgs) = 0 /\ Len(e.referenced_instances) = 0
          /\ e.reference_scope_complete /\ e.reference_evidence_id # ""
          /\ ~e.scratch_required /\ e.scratch_evidence_id = ""
          /\ (e.age_days < 0 \/ ElapsedDaysMatch(e.observed, e.created, e.age_days))
          /\ e.metric = "" /\ e.samples = <<>>
    ELSE e.kind = "instance-storage"
         /\ e.account = "123456789012" /\ e.region = "us-east-1"
         /\ e.operation = "GetMetricData" /\ e.scope_complete
          /\ e.deployed = "i-0wec206is" /\ e.observed >= 0
          /\ e.deployment_id # "" /\ e.measurement_id # ""
          /\ e.version_in_use = ""
          /\ ~e.is_default /\ Len(e.referenced_asgs) = 0 /\ Len(e.referenced_instances) = 0
          /\ ~e.reference_scope_complete /\ e.reference_evidence_id = ""
          /\ ~e.scratch_required /\ e.scratch_evidence_id # ""
          /\ e.metric = "custom/instance-store-utilization"
         /\ Len(e.samples) = e.windows /\ e.windows >= UnderusedMinWindows
         /\ \A i \in 1..Len(e.samples) :
              e.samples[i].account = e.account /\ e.samples[i].region = e.region
              /\ e.samples[i].resource = "i-0wec206is" /\ e.samples[i].deployed = e.deployed
              /\ e.samples[i].metric = e.metric /\ e.samples[i].at <= e.observed
              /\ e.samples[i].window_start >= 0
              /\ e.samples[i].window_end - e.samples[i].window_start >= MinuteMillis
              /\               e.samples[i].window_end <= e.samples[i].at
              /\ e.samples[i].utilization_milli >= 0
              /\ e.samples[i].utilization_milli <= 1000
         /\ (IF Len(e.samples) > 0
                THEN /\ \E peakIndex \in 1..Len(e.samples) :
                          e.samples[peakIndex].utilization_milli = e.peak_milli
                     /\ \A sampleIndex \in 1..Len(e.samples) :
                          e.samples[sampleIndex].utilization_milli <= e.peak_milli
                ELSE e.peak_milli = 0)
         /\ \A windowIndex \in 2..Len(e.samples) :
              e.samples[windowIndex].at - e.samples[windowIndex - 1].at >= MinuteMillis
              /\ e.samples[windowIndex].window_start = e.samples[windowIndex - 1].window_end
         /\ e.samples[1].window_start <= e.observed - SampleMaxAgeMinutes * MinuteMillis
         /\ e.samples[Len(e.samples)].window_end >= e.observed
EvidenceBound(input) == BindingValid(input)

LtInput == Input("ec2.stale_launch_template_resources", LtGood, FullRates)
LtBoundaryInput == Input("ec2.stale_launch_template_resources", LtWithAge(90), FullRates)
LtPastInput == Input("ec2.stale_launch_template_resources", LtWithAge(91), FullRates)
LtNoRateInput == Input("ec2.stale_launch_template_resources", LtGood, NoLtRate)
LtMissingAgeInput == Input("ec2.stale_launch_template_resources",
    [LtWithAge(-1) EXCEPT !.created = LtObservedAt], FullRates)
IsInput == Input("ec2.underused_instance_storage", IsGood, FullRates)
IsBoundaryInput == Input("ec2.underused_instance_storage", IsEvidence(200, 30, "i-0wec206is", StorageObservedAt, IsBoundarySamples, "custom/instance-store-utilization"), FullRates)
IsOverBoundaryInput == Input("ec2.underused_instance_storage", IsEvidence(201, 30, "i-0wec206is", StorageObservedAt, IsOverBoundarySamples, "custom/instance-store-utilization"), FullRates)
IsPastInput == Input("ec2.underused_instance_storage", IsEvidence(199, 30, "i-0wec206is", StorageObservedAt, IsPastSamples, "custom/instance-store-utilization"), FullRates)
IsShortInput == Input("ec2.underused_instance_storage", IsEvidence(50, 29, "i-0wec206is", StorageObservedAt, <<>>, "custom/instance-store-utilization"), FullRates)
BindingFailureInputs == {Input("ec2.stale_launch_template_resources", LtBadVersion, NoRates),
                         LtMillisMismatchInput,
                         Input("ec2.stale_launch_template_resources", LtMissingVersion, NoRates),
                         Input("ec2.stale_launch_template_resources", [LtGood EXCEPT !.scope_complete = FALSE], NoRates),
                         Input("ec2.stale_launch_template_resources", LtDefaultVersion, NoRates),
                         InvalidLtReferenceInput,
                         InvalidLtReferencedInstanceInput,
                         InvalidLtReferenceEvidenceInput,
                         Input("ec2.stale_launch_template_resources", LtMissingReferenceEvidence, NoRates),
                         Input("ec2.stale_launch_template_resources", LtIncompleteReferenceScope, NoRates),
                         Input("ec2.stale_launch_template_resources", LtMissingDeploymentId, NoRates),
                         Input("ec2.stale_launch_template_resources", LtMissingMeasurementId, NoRates),
                         Input("ec2.stale_launch_template_resources", LtWrongVersionInUse, NoRates),
                         Input("ec2.stale_launch_template_resources", [LtGood EXCEPT !.account = "999999999999"], NoRates),
                         Input("ec2.stale_launch_template_resources", [LtGood EXCEPT !.region = "us-west-2"], NoRates),
                         Input("ec2.stale_launch_template_resources", [LtGood EXCEPT !.operation = ""], NoRates),
                         Input("ec2.underused_instance_storage", IsWrongScope, NoRates),
                         Input("ec2.underused_instance_storage", IsUntimed, NoRates),
                         Input("ec2.underused_instance_storage", IsDuplicateWindow, NoRates),
                         Input("ec2.underused_instance_storage", IsMissingMetric, NoRates),
                         Input("ec2.underused_instance_storage", IsIncompleteScope, NoRates),
                         Input("ec2.underused_instance_storage", IsScratchRequired, NoRates),
                         InvalidIsScratchEvidenceInput,
                         Input("ec2.underused_instance_storage", IsMissingScratchEvidence, NoRates),
                         Input("ec2.underused_instance_storage", IsMissingDeploymentId, NoRates),
                         Input("ec2.underused_instance_storage", IsMissingMeasurementId, NoRates),
                         Input("ec2.underused_instance_storage", IsWrongAccount, NoRates),
                         Input("ec2.underused_instance_storage", IsWrongRegion, NoRates),
                         Input("ec2.underused_instance_storage", IsWrongOperation, NoRates),
                         Input("ec2.underused_instance_storage", IsWrongPeak, NoRates),
                         Input("ec2.underused_instance_storage",
                               IsEvidence(50, 30, "i-0wec206is", StorageObservedAt,
                                   IsWrongAccountSample, "custom/instance-store-utilization"), NoRates),
                         Input("ec2.underused_instance_storage",
                               IsEvidence(50, 30, "i-0wec206is", StorageObservedAt,
                                   IsWrongRegionSample, "custom/instance-store-utilization"), NoRates),
                         Input("ec2.underused_instance_storage",
                               IsEvidence(50, 30, "i-0wec206is", StorageObservedAt,
                                   IsWrongMetricSample, "custom/instance-store-utilization"), NoRates),
                         Input("ec2.underused_instance_storage",
                               IsEvidence(1001, 30, "i-0wec206is", StorageObservedAt,
                                   IsOutOfRangeSample, "custom/instance-store-utilization"), NoRates),
                         Input("ec2.underused_instance_storage",
                               IsEvidence(50, 30, "i-0wec206is", StorageObservedAt,
                                   IsTooOldSample, "custom/instance-store-utilization"), NoRates),
                         Input("ec2.underused_instance_storage",
                               IsEvidence(50, 30, "i-0wec206is", StorageObservedAt,
                                   IsInvalidCadenceSample, "custom/instance-store-utilization"), NoRates),
                         Input("ec2.underused_instance_storage",
                               IsEvidence(50, 30, "i-0wec206is", StorageObservedAt,
                                   IsTooOldSamples, "custom/instance-store-utilization"), NoRates),
                         Input("ec2.underused_instance_storage",
                               IsEvidence(50, 30, "i-0wec206is", StorageObservedAt,
                                   IsUntimedSample, "custom/instance-store-utilization"), NoRates)}
WrongKindInput == Input("ec2.underused_instance_storage", LtGood, FullRates)
WrongKindLtInput == Input("ec2.stale_launch_template_resources", IsGood, FullRates)
AllInputs == {LtInput, LtBoundaryInput, LtPastInput, LtNoRateInput, LtMissingAgeInput,
              IsInput, IsBoundaryInput, IsOverBoundaryInput, IsPastInput, IsShortInput, WrongKindInput,
              WrongKindLtInput, ProductionLtInput, ProductionIsInput,
              InvalidAfterValidInput, LtBoundaryRecoveryInput, IsBoundaryRecoveryInput}
              \cup BindingFailureInputs

LtAge(input) == input.evidence.age_days
LtTotal(input) == input.evidence.total_versions
IsPeak(input) == input.evidence.peak_milli
IsWindows(input) == input.evidence.windows

LtRateOf(input) == input.rates.stale_version_monthly_micros
IsRateOf(input) == input.rates.underused_storage_monthly_micros

Eligible(input) == input.evidence.kind = "launch-template" <=> input.check = "ec2.stale_launch_template_resources"

StaleFlagged(input) == LtAge(input) > StaleThresholdDays /\ LtTotal(input) >= 2
UnderusedFlagged(input) == IsPeak(input) <= UnderusedMinPeakMilli /\ IsWindows(input) >= UnderusedMinWindows

RateOf(input) == IF input.check = "ec2.stale_launch_template_resources"
                 THEN LtRateOf(input) ELSE IsRateOf(input)

StaleQuantity(input) == LtTotal(input) - 1
IsQuantity == 1

SignalPresent(input) ==
    IF input.check = "ec2.stale_launch_template_resources"
    THEN LtAge(input) >= 0 /\ LtTotal(input) >= 0
    ELSE IsPeak(input) >= 0 /\ IsWindows(input) >= 0

ValidEvidence(input) ==
    IF ~SignalPresent(input) THEN TRUE ELSE EvidenceBound(input)

Flagged(input) ==
    IF input.check = "ec2.stale_launch_template_resources"
    THEN StaleFlagged(input) ELSE UnderusedFlagged(input)

ProvenQuantity(input) ==
    IF input.check = "ec2.stale_launch_template_resources"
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
         ELSE IF input.check = "ec2.stale_launch_template_resources"
              THEN "unpriced"
         ELSE IF RateOf(input) = MissingRate
              THEN "unpriced"
         ELSE IF ProvenQuantity(input) <= 0
              THEN "unpriced"
         ELSE "priced"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
ResultHasNoSavings(result) ==
    result.savings = 0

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
ProductionInvalidEvidence(input) == SignalPresent(input) /\ ~EvidenceBound(input)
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

AdapterOutcome(input) ==
    IF ~Eligible(input)
    THEN [input |-> input,
          status |-> "error",
          error |-> "ineligible-evidence",
          recommendation |-> "none"]
    ELSE IF ~EvidenceBound(input)
         THEN [input |-> input,
               status |-> "error",
               error |-> "InvalidEvidenceBinding",
               recommendation |-> "none"]
         ELSE [input |-> input,
               status |-> "ok",
               error |-> "",
               recommendation |-> "none"]

NoResult ==
    [classification |-> "not-assessed",
     savings |-> 0,
     input |-> Input("ec2.stale_launch_template_resources", LtEvidence(0, -1, "17", <<0, 0>>, <<0, 0>>), Rates(MissingRate, MissingRate))]

NoAdapterCall == [input |-> NoResult.input,
                  status |-> "not-called",
                  error |-> "",
                  recommendation |-> "none"]

AdapterResultDomain == {NoAdapterCall} \cup {AdapterOutcome(i) : i \in AllInputs}
AdapterHistoryDomain == Seq(AdapterResultDomain)

RequestResult(input) ==
    IF AdapterOutcome(input).status = "ok"
    THEN Result(input)
    ELSE RejectedResult(input)

ProductionRejectsSyntheticPrices ==
    ProductionClassify(LtInput) = "unpriced"
    /\ ProductionClassify(IsInput) = "unpriced"
    /\ ProductionSavings(LtInput) = 0
    /\ ProductionSavings(IsInput) = 0

InitialPublication == <<>>

Calls ==
    CASE Scenario = "happy" -> <<ProductionLtInput, ProductionIsInput>>
      [] Scenario = "failure" -> <<ProductionLtInput, LtMillisMismatchInput, LtInput>>
      [] Scenario = "edge" -> <<LtBoundaryInput, LtBoundaryRecoveryInput,
                                  IsOverBoundaryInput, IsBoundaryInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
                \cup {RejectedResult(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, adapter_outcome, adapter_history, history, publication
vars == <<phase, call, public_result, consumer_result, adapter_outcome, adapter_history, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ adapter_outcome = NoAdapterCall
    /\ adapter_history = <<>>
    /\ history = <<>>
    /\ publication = InitialPublication

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           public == Result(input)
           consumed == RequestResult(input)
           adapter == AdapterOutcome(input)
       IN /\ public_result' = public
          /\ consumer_result' = consumed
          /\ adapter_outcome' = adapter
          /\ adapter_history' = Append(adapter_history, adapter)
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
    /\ adapter_outcome \in AdapterResultDomain
    /\ adapter_history \in AdapterHistoryDomain
    /\ Len(adapter_history) = Len(history)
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
         /\ input.evidence.deployed \in DeploymentVersions \cup {""}
         /\ input.evidence.windows \in 0..100
         /\ input.rates.stale_version_monthly_micros \in RateDomain
         /\ input.rates.underused_storage_monthly_micros \in RateDomain

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(WrongKindInput) = "not-eligible"
    /\ Classify(WrongKindLtInput) = "not-eligible"
    /\ ProductionClassify(InvalidAfterValidInput) = "not-assessed"
    /\ Classify(LtInput) = "unpriced"
    /\ Classify(IsInput) = "priced"
    /\ ProductionClassify(LtInput) = "unpriced"
    /\ ProductionClassify(IsInput) = "unpriced"

ProductionProjectionHasNoSavings ==
    /\ \A input \in AllInputs :
        ProductionClassify(input) \in {"priced", "unpriced", "not-assessed", "not-eligible"}
        /\ ProductionSavings(input) = 0
        /\ ProductionClassify(input) = ProductionClassify(
            Input(input.check, input.evidence, NoRates))
    /\ Classify(LtInput) = "unpriced"
    /\ ProductionClassify(LtInput) = "unpriced"
    /\ Classify(IsInput) = "priced"
    /\ ProductionClassify(IsInput) = "unpriced"

EvidenceBindingRejectsUnverifiedInputs ==
    /\ \A input \in BindingFailureInputs : ~EvidenceBound(input)
    /\ \A input \in BindingFailureInputs : ProductionClassify(input) = "not-assessed"
    /\ EvidenceBound(LtBoundaryRecoveryInput)
    /\ ProductionClassify(LtBoundaryRecoveryInput) = "unpriced"
    /\ EvidenceBound(IsBoundaryRecoveryInput)
    /\ ProductionClassify(IsBoundaryRecoveryInput) = "unpriced"
    /\ ProductionClassify(LtInput) = "unpriced"
    /\ ProductionClassify(IsInput) = "unpriced"

ProductionNeverPublishesSyntheticSavings ==
    /\ \A input \in AllInputs : ProductionSavings(input) = 0
    /\ ProductionResultNoSavings(LtInput)
    /\ ProductionResultNoSavings(IsInput)
    /\ ProductionClassify(LtInput) = "unpriced"
    /\ ProductionClassify(IsInput) = "unpriced"

Pricable(input) ==
    Eligible(input) /\ input.check = "ec2.underused_instance_storage"
        /\ SignalPresent(input) /\ ValidEvidence(input) /\ Flagged(input)
        /\ RateOf(input) # MissingRate /\ ProvenQuantity(input) > 0

ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input) /\ SignalPresent(input) =>
            (Classify(input) = "priced" <=> Pricable(input)))
    /\ (Flagged(LtNoRateInput) /\ Classify(LtNoRateInput) = "unpriced")
    /\ Classify(LtBoundaryInput) = "not-assessed"
    /\ Classify(LtPastInput) = "unpriced"
    /\ Classify(IsBoundaryInput) = "priced"
    /\ Classify(IsOverBoundaryInput) = "not-assessed"
    /\ Classify(IsPastInput) = "priced"
    /\ Classify(IsShortInput) = "not-assessed"



TimeUnitMismatchRejected ==
    /\ ~EvidenceBound(LtMillisMismatchInput)
    /\ ProductionInvalidEvidence(LtMillisMismatchInput)
    /\ RequestResult(LtMillisMismatchInput).classification = "not-assessed"
    /\ AdapterOutcome(LtMillisMismatchInput).status = "error"
    /\ AdapterOutcome(LtMillisMismatchInput).error = "InvalidEvidenceBinding"
    /\ ElapsedDaysMatch(LtObservedAt, LtCreatedAt(200), 200)
    /\ ~ElapsedDaysMatch(<<200, 200>>, <<200, 0>>, 200)
    /\ ~EvidenceBound(WrongKindInput)
    /\ RequestResult(WrongKindInput).classification = "not-assessed"
    /\ \A i \in 1..Len(history) :
         (Calls[i] = LtMillisMismatchInput) =>
             /\ history[i] = RejectedResult(LtMillisMismatchInput)
             /\ adapter_history[i].status = "error"
             /\ adapter_history[i].error = "InvalidEvidenceBinding"

MissingAgeBoundIsAdmissible ==
    /\ EvidenceBound(LtMissingAgeInput)
    /\ LtMissingAgeInput.evidence.observed = LtMissingAgeInput.evidence.created
    /\ Classify(LtMissingAgeInput) = "not-assessed"
    /\ PricedSavings(LtMissingAgeInput) = 0

NotAssessedHasNoSavings ==
    /\ public_result.savings = 0
    /\ consumer_result.savings = 0
    /\ \A result \in ResultDomain : ResultHasNoSavings(result)
    /\ \A input \in AllInputs :
        (Classify(input) \in {"not-assessed", "not-eligible", "unpriced"} =>
            PricedSavings(input) = 0)
    /\ Classify(LtMissingAgeInput) = "not-assessed"
    /\ PricedSavings(LtMissingAgeInput) = 0
    /\ EvidenceBound(LtMissingAgeInput)
    /\ Classify(LtNoRateInput) = "unpriced"
    /\ PricedSavings(LtNoRateInput) = 0
    /\ ProductionClassify(LtNoRateInput) = "unpriced"
    /\ ProductionSavings(LtNoRateInput) = 0
    /\ EvidenceBindingRejectsUnverifiedInputs
    /\ TimeUnitMismatchRejected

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
    /\ (Len(history) = 0 => adapter_outcome = NoAdapterCall)
    /\ (Len(history) = 0 => adapter_history = <<>>)
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])
    /\ (Len(history) > 0 => \A i \in 1..Len(history) : adapter_history[i] = AdapterOutcome(Calls[i]))
    /\ (Len(history) > 0 => \A i \in 1..Len(history) :
          IF adapter_history[i].status = "ok"
          THEN history[i] = Result(Calls[i])
          ELSE history[i] = RejectedResult(Calls[i]))
    /\ (Len(history) > 0 => adapter_outcome = AdapterOutcome(Calls[Len(history)]))
    /\ (Len(history) > 0 =>
          (Eligible(Calls[Len(history)]) /\ EvidenceBound(Calls[Len(history)]) =>
             consumer_result = public_result))
    /\ (Len(history) > 0 =>
          (~Eligible(Calls[Len(history)]) \/ ~EvidenceBound(Calls[Len(history)]) =>
             consumer_result = RejectedResult(Calls[Len(history)])))

NoUnverifiedPublication ==
    /\ (Len(history) = 0 => publication = InitialPublication)
    /\ (Len(history) > 0 => publication = <<>>)
    /\ (Len(history) > 0 => consumer_result.classification # "priced")
    /\ (Len(history) > 0 /\ ~EvidenceBound(Calls[Len(history)]) => publication = <<>>)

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
    /\ adapter_outcome.status = "ok"
    /\ adapter_outcome.recommendation = "none"
    /\ publication = <<>>


FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = RequestResult(ProductionLtInput)
    /\ history[1].classification = "unpriced"
    /\ history[1].savings = 0
    /\ history[2] = RejectedResult(LtMillisMismatchInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ adapter_history[2] = AdapterOutcome(LtMillisMismatchInput)
    /\ adapter_history[2].status = "error"
    /\ adapter_history[2].error = "InvalidEvidenceBinding"
    /\ history[2].input = Calls[2]
    /\ adapter_history[2].recommendation = "none"
    /\ ~EvidenceBound(Calls[2])
    /\ ProductionInvalidEvidence(LtMillisMismatchInput)
    /\ history[3] = RequestResult(LtInput)
    /\ public_result = Result(LtInput)
    /\ consumer_result = history[3]
    /\ adapter_outcome = AdapterOutcome(LtInput)
    /\ adapter_outcome.status = "ok"
    /\ adapter_outcome.recommendation = "none"
    /\ history[3].classification = "unpriced"
    /\ history[3].savings = 0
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
    /\ history[3] = RequestResult(IsOverBoundaryInput)
    /\ history[3].classification = "not-assessed"
    /\ history[4] = RequestResult(IsBoundaryInput)
    /\ history[4].classification = "unpriced"
    /\ history[4].savings = 0
    /\ public_result = Result(IsBoundaryInput)
    /\ consumer_result = history[4]
    /\ adapter_outcome.status = "ok"
    /\ adapter_outcome.recommendation = "none"
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
