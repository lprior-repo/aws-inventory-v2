---- MODULE AssessmentWebs01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"ebs.unattached_volume", "ebs.detached_stale_provisioned_iops"}
VolumeTypes == {"gp2", "gp3", "io1", "io2", "standard", "sc1", "st1", "unknown"}
VolumeStates == {"available", "in-use", "unknown"}
Scopes == {"ec2-describe-volumes", "unknown"}
Classifications == {"priced", "protected", "below-threshold", "not-assessed", "not-eligible"}
Remediations == {"delete-volume", "reduce-iops-to-baseline", "none"}
MissingRate == -1
MissingDays == -1
MissingIops == -1
RateDomain == {MissingRate} \cup (0..8000)
DaysDomain == ({-4, -3, -2, -1} \cup (0..60))
IopsDomain == ({MissingIops, -2} \cup (0..10000))
GibDomain == {-5} \cup (0..200)

UnattachedThreshold == 31
StaleIopsThreshold == 31
Vol(state, vtype, gib, iops, days, locked, scope) ==
    [state |-> state, vtype |-> vtype, gib |-> gib,
     iops |-> iops, days |-> days, locked |-> locked, scope |-> scope]

Rates(storage, iops) == [storage |-> storage, iops |-> iops]
FullRates == Rates(8, 1)
NoStorageRates == Rates(MissingRate, 0)
NoIopsRates == Rates(8, MissingRate)

Input(check, vol, rates) ==
    [check |-> check, vol |-> vol, rates |-> rates,
     evidence_source |-> "ec2:DescribeVolumes"]
UnattachedPricedInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, 31, FALSE, "ec2-describe-volumes"), FullRates)
UnattachedAt30Input ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, 30, FALSE, "ec2-describe-volumes"), FullRates)
UnattachedAt31Input == UnattachedPricedInput
StaleIopsPricedInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, 2000, 31, FALSE, "ec2-describe-volumes"), FullRates)
Gp3ExcludedInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "gp3", 100, 4000, 31, FALSE, "ec2-describe-volumes"), FullRates)
StaleIopsAt30Input ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, 2000, 30, FALSE, "ec2-describe-volumes"), FullRates)
StaleIopsAt31Input == StaleIopsPricedInput
MissingObservationInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, MissingDays, FALSE, "ec2-describe-volumes"), FullRates)
ZeroSavingsInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 0, 0, 31, FALSE, "ec2-describe-volumes"), FullRates)
StaleIopsMissingObservationInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, 2000, MissingDays, FALSE, "ec2-describe-volumes"), FullRates)
StaleIopsMissingIopsInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, MissingIops, 31, FALSE, "ec2-describe-volumes"), FullRates)
UnknownVolumeTypeIopsInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "unknown", 100, 4000, 31, FALSE, "ec2-describe-volumes"), FullRates)
InvalidSourceInput ==
    [Input("ebs.unattached_volume",
            Vol("available", "gp3", 100, 0, 31, FALSE, "ec2-describe-volumes"), FullRates)
        EXCEPT !.evidence_source = ""]
StaleIopsInvalidSourceInput ==
    [StaleIopsPricedInput EXCEPT !.evidence_source = ""]
MissingScopeInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, 500, 20, FALSE, "unknown"), FullRates)
UnknownSubjectInput ==
    [Input("ebs.unattached_volume",
            Vol("available", "gp3", 100, 0, 31, FALSE, "ec2-describe-volumes"), FullRates)
        EXCEPT !.vol.state = "unknown"]

BelowWindowInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, 30, FALSE, "ec2-describe-volumes"), FullRates)
ExactWindowInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, 31, FALSE, "ec2-describe-volumes"), FullRates)
StaleBelowWindowInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, 2000, 30, FALSE, "ec2-describe-volumes"), Rates(8, 1))
StaleExactWindowInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, 500, 31, FALSE, "ec2-describe-volumes"), Rates(8, 1))
UnknownStateInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("unknown", "io2", 100, 500, 20, FALSE, "ec2-describe-volumes"), FullRates)
UnknownVolumeTypeInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "unknown", 100, 500, 31, FALSE, "ec2-describe-volumes"), FullRates)
InUseInput ==
    Input("ebs.unattached_volume",
          Vol("in-use", "gp3", 100, 0, 20, FALSE, "ec2-describe-volumes"), FullRates)
StaleIopsInUseInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("in-use", "io2", 100, 500, 20, FALSE, "ec2-describe-volumes"), FullRates)
UnknownIopsVolumeTypeInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, MissingIops, 31, FALSE, "ec2-describe-volumes"), FullRates)

UnknownIopsInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, MissingIops, 31, FALSE, "ec2-describe-volumes"), FullRates)
UnknownTypeUnattachedInput ==
    Input("ebs.unattached_volume",
          Vol("available", "unknown", 100, 0, 31, FALSE, "ec2-describe-volumes"), FullRates)

LockedInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, 31, TRUE, "ec2-describe-volumes"), FullRates)
MissingIopsInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, MissingIops, 20, FALSE, "ec2-describe-volumes"), FullRates)
NoStorageRateInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, 31, FALSE, "ec2-describe-volumes"), NoStorageRates)
Gp2StaleIopsInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "gp2", 100, 300, 31, FALSE, "ec2-describe-volumes"), FullRates)
StandardStaleIopsInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "standard", 100, 100, 31, FALSE, "ec2-describe-volumes"), FullRates)
NegativeDaysInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, -3, FALSE, "ec2-describe-volumes"), FullRates)
NegativeGibInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", -5, 0, 31, FALSE, "ec2-describe-volumes"), FullRates)
NegativeIopsInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, -2, 20, FALSE, "ec2-describe-volumes"), FullRates)
ZeroUnattachedRateInput ==
    Input("ebs.unattached_volume",
          Vol("available", "gp3", 100, 0, 7, FALSE, "ec2-describe-volumes"), Rates(0, 1))
ZeroIopsRateInput ==
    Input("ebs.detached_stale_provisioned_iops",
          Vol("available", "io2", 100, 2000, 31, FALSE, "ec2-describe-volumes"), Rates(8000, 0))

AllInputs ==
    {UnattachedPricedInput, UnattachedAt30Input, UnattachedAt31Input, StaleIopsPricedInput, StaleIopsAt30Input, StaleIopsAt31Input, Gp3ExcludedInput, MissingObservationInput,
     MissingScopeInput,
     StaleIopsMissingObservationInput, StaleIopsMissingIopsInput, UnknownVolumeTypeIopsInput, UnknownIopsInput, UnknownTypeUnattachedInput, ZeroSavingsInput, ZeroUnattachedRateInput,
     ZeroIopsRateInput,
     BelowWindowInput, ExactWindowInput, StaleBelowWindowInput,
     StaleExactWindowInput, UnknownStateInput, InUseInput, StaleIopsInUseInput, UnknownVolumeTypeInput, UnknownIopsInput, UnknownTypeUnattachedInput, LockedInput, MissingIopsInput, NoStorageRateInput, Gp2StaleIopsInput,
     StandardStaleIopsInput, NegativeDaysInput, NegativeGibInput, NegativeIopsInput,
     UnknownSubjectInput}

BaselineIops(vol) == 0
BillsProvisionedIops(vol) == vol.vtype \in {"io1", "io2"}
StaleThreshold(check) ==
    IF check = "ebs.unattached_volume" THEN UnattachedThreshold ELSE StaleIopsThreshold
LookbackDays(check) == 30

StateKnown(input) == input.vol.state # "unknown"
ObservationKnown(input) == input.vol.days # MissingDays
ScopeKnown(input) == input.vol.scope = "ec2-describe-volumes"
Eligible(input) == input.vol.state = "available"

ClassifyUnattached(input) ==
    IF input.vol.vtype = "unknown"
    THEN "not-assessed"
    ELSE IF input.rates.storage = MissingRate
    THEN "not-assessed"
    ELSE IF input.rates.storage < 0
         THEN "not-assessed"
         ELSE IF input.vol.days < UnattachedThreshold
              THEN "below-threshold"
              ELSE IF input.vol.gib * input.rates.storage <= 0
                   THEN "below-threshold"
                   ELSE IF input.vol.locked
                        THEN "protected"
                        ELSE "priced"

ClassifyStaleIops(input) ==
    IF input.vol.vtype = "unknown"
    THEN "not-assessed"
    ELSE IF input.vol.iops = MissingIops
         THEN "not-assessed"
    ELSE IF ~BillsProvisionedIops(input.vol)
         THEN "not-eligible"
         ELSE IF input.vol.iops <= 0
         THEN "not-eligible"
         ELSE IF input.rates.iops = MissingRate
              THEN "not-assessed"
              ELSE IF input.rates.iops < 0
                   THEN "not-assessed"
                   ELSE IF input.vol.days < StaleIopsThreshold
                        THEN "below-threshold"
                        ELSE IF (input.vol.iops - BaselineIops(input.vol)) * input.rates.iops <= 0
                             THEN "below-threshold"
                             ELSE IF input.vol.locked
                                  THEN "protected"
                                  ELSE "priced"

Classify(input) ==
    IF ~ScopeKnown(input)
    THEN "not-assessed"
    ELSE IF ~StateKnown(input)
         THEN "not-assessed"
         ELSE IF input.vol.state = "in-use"
              THEN "not-eligible"
              ELSE IF ~ObservationKnown(input)
                   THEN "not-assessed"
                   ELSE IF (input.vol.days < 0)
                            \/ (input.vol.gib < 0)
                            \/ (input.vol.iops < 0 /\ input.vol.iops # MissingIops)
                        THEN "not-assessed"
                        ELSE IF input.check = "ebs.unattached_volume"
                             THEN ClassifyUnattached(input)
                             ELSE ClassifyStaleIops(input)

ComponentUnattached(input) == IF input.rates.storage = MissingRate THEN 0 ELSE input.vol.gib * input.rates.storage
ComponentStaleIops(input) ==
    IF input.vol.iops = MissingIops \/ input.rates.iops = MissingRate
    THEN 0
    ELSE (input.vol.iops - BaselineIops(input.vol)) * input.rates.iops

ComponentOf(input) ==
    IF input.check = "ebs.unattached_volume"
    THEN ComponentUnattached(input)
    ELSE ComponentStaleIops(input)

Savings(input) ==
    IF Classify(input) = "priced" THEN ComponentOf(input) ELSE 0

Remediation(input) ==
    IF Classify(input) # "priced"
    THEN "none"
    ELSE IF input.check = "ebs.unattached_volume"
              THEN "delete-volume"
              ELSE "reduce-iops-to-baseline"

Result(input) ==
    [kind |-> "assessment",
     classification |-> Classify(input),
     savings |-> Savings(input),
     remediation |-> Remediation(input),
     check |-> input.check,
     input |-> input]


NoResult ==
    [kind |-> "no-result",
     classification |-> "not-eligible",
     savings |-> 0,
     remediation |-> "none",
     check |-> "",
     input |-> Input("", Vol("available", "standard", 0, MissingIops, MissingDays, FALSE, "unknown"),
                      Rates(MissingRate, MissingRate))]

ConsumerInput(check, row) ==
    [check |-> check, vol |-> row.vol, rates |-> row.rates,
     evidence_source |-> row.evidence_source]
NoConsumerResult == <<>>
ConsumerRows(input) ==
    <<[subject |-> "vol-1", vol |-> input.vol, rates |-> input.rates,
       evidence_source |-> input.evidence_source]>>

ConsumerOutput(check, input, subject) ==
    LET result == Result(ConsumerInput(check, input))
    IN [subject |-> subject, check |-> check,
        classification |-> result.classification,
        savings |-> result.savings, remediation |-> result.remediation,
        input |-> ConsumerInput(check, input)]

RejectedConsumerOutput(check, subject, input) ==
    [subject |-> subject, check |-> check,
     classification |-> "not-assessed", savings |-> 0,
     remediation |-> "none", input |-> input]

RECURSIVE ConsumerBoundaryAt(_, _, _)
ConsumerBoundaryAt(rows, index, outputs) ==
    IF index > Len(rows)
    THEN outputs
    ELSE LET subject == rows[index].subject
             seen == \E i \in 1..(index - 1) : rows[i].subject = subject
             same_subject_conflict ==
                 \E i, j \in 1..Len(rows) :
                     /\ rows[i].subject = subject
                     /\ rows[j].subject = subject
                     /\ rows[i].vol # rows[j].vol
             unattached ==
                 IF same_subject_conflict
                 THEN RejectedConsumerOutput("ebs.unattached_volume", subject, ConsumerInput("ebs.unattached_volume", rows[index]))
                 ELSE ConsumerOutput("ebs.unattached_volume", rows[index], subject)
             stale_iops ==
                 IF same_subject_conflict
                 THEN RejectedConsumerOutput("ebs.detached_stale_provisioned_iops", subject, ConsumerInput("ebs.detached_stale_provisioned_iops", rows[index]))
                 ELSE ConsumerOutput("ebs.detached_stale_provisioned_iops", rows[index], subject)
         IN IF seen
            THEN ConsumerBoundaryAt(rows, index + 1, outputs)
            ELSE ConsumerBoundaryAt(rows, index + 1,
                                    Append(Append(outputs, unattached), stale_iops))

ConsumerBoundary(rows) == ConsumerBoundaryAt(rows, 1, <<>>)

ConsumerResult(input) ==
    IF input.evidence_source = ""
    THEN NoConsumerResult
    ELSE ConsumerBoundary(ConsumerRows(input))
ConsumerBoundaryResultDomain ==
    {NoConsumerResult} \cup {ConsumerResult(input) : input \in AllInputs}
IntakeFailure(input) ==
    [kind |-> "intake-error", error |-> "UnsupportedEvidenceSource",
     check |-> input.check, input |-> input]

FailureInputs == {InvalidSourceInput, StaleIopsInvalidSourceInput}
InputDomain == AllInputs \cup FailureInputs
Calls ==
    CASE Scenario = "happy" -> <<UnattachedPricedInput, StaleIopsPricedInput>>
      [] Scenario = "failure" -> <<UnattachedPricedInput, InvalidSourceInput,
                                    StaleIopsPricedInput, StaleIopsInvalidSourceInput,
                                    StaleIopsPricedInput, UnattachedPricedInput>>
      [] Scenario = "edge" -> <<BelowWindowInput, ExactWindowInput,
                                 StaleBelowWindowInput, StaleExactWindowInput>>
CallLimit == Len(Calls)

EvidenceTypes ==
    /\ \A input \in InputDomain :
         /\ input.check \in Checks
         /\ input.vol.state \in VolumeStates
         /\ input.vol.vtype \in VolumeTypes
         /\ input.vol.scope \in Scopes
         /\ (IF input \in FailureInputs
             THEN input.evidence_source = ""
             ELSE input.evidence_source = "ec2:DescribeVolumes")
         /\ input.vol.gib \in GibDomain
         /\ input.vol.iops \in IopsDomain
         /\ input.vol.days \in DaysDomain
         /\ input.rates.storage \in RateDomain
         /\ input.rates.iops \in RateDomain
    /\ UnattachedPricedInput.check # StaleIopsPricedInput.check

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        ((input.vol.state = "unknown" /\ ScopeKnown(input)) =>
            Classify(input) = "not-assessed")
    /\ (\A v \in AllInputs :
            (v.vol.state = "in-use" /\ ScopeKnown(v)) => Classify(v) = "not-eligible")
    /\ Classify(InUseInput) = "not-eligible"
    /\ Classify(StaleIopsInUseInput) = "not-eligible"
    /\ Classify(UnknownStateInput) = "not-assessed"
    /\ Classify(UnattachedPricedInput) = "priced"
    /\ Classify(StaleIopsPricedInput) = "priced"
    /\ Classify(Gp2StaleIopsInput) = "not-eligible"
    /\ Result(UnattachedPricedInput).check = "ebs.unattached_volume"
    /\ Result(StaleIopsPricedInput).check = "ebs.detached_stale_provisioned_iops"

ThresholdEitherSide ==
    \A input \in AllInputs :
        ((Eligible(input) /\ ObservationKnown(input) /\ ScopeKnown(input)
          /\ input.vol.days >= 0) =>
            ((Classify(input) = "priced") => (input.vol.days >= StaleThreshold(input.check)))
            /\ ((Classify(input) = "below-threshold") =>
                ((input.vol.days < StaleThreshold(input.check))
                 \/ (ComponentOf(input) <= 0)
                 \/ (input.check = "ebs.detached_stale_provisioned_iops" /\ input.rates.iops = MissingRate))))
    /\ UnattachedPricedInput.vol.days = UnattachedThreshold
    /\ UnattachedAt30Input.vol.days = UnattachedThreshold - 1
    /\ UnattachedAt31Input.vol.days = UnattachedThreshold
    /\ BelowWindowInput.vol.days = UnattachedThreshold - 1
    /\ Classify(UnattachedPricedInput) = "priced"
    /\ Classify(UnattachedAt30Input) = "below-threshold"
    /\ Classify(UnattachedAt31Input) = "priced"
    /\ Classify(BelowWindowInput) = "below-threshold"
    /\ Classify(ExactWindowInput) = "priced"
    /\ StaleIopsAt30Input.vol.days = StaleIopsThreshold - 1
    /\ StaleExactWindowInput.vol.days = StaleIopsThreshold
    /\ StaleBelowWindowInput.vol.days = StaleIopsThreshold - 1
    /\ Classify(StaleIopsAt30Input) = "below-threshold"
    /\ Classify(StaleIopsAt31Input) = "priced"
    /\ Classify(Gp3ExcludedInput) = "not-eligible"
    /\ Classify(StaleExactWindowInput) = "priced"
    /\ Classify(StaleBelowWindowInput) = "below-threshold"

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs :
        Classify(input) = "not-assessed" => Savings(input) = 0
    /\ Classify(ZeroSavingsInput) = "below-threshold"
    /\ Savings(ZeroSavingsInput) = 0
    /\ Classify(ZeroUnattachedRateInput) = "below-threshold"
    /\ Savings(ZeroUnattachedRateInput) = 0
    /\ Classify(ZeroIopsRateInput) = "below-threshold"
    /\ Savings(ZeroIopsRateInput) = 0
    /\ Classify(Gp3ExcludedInput) = "not-eligible"
    /\ Savings(Gp3ExcludedInput) = 0
    /\ Classify(StaleIopsMissingObservationInput) = "not-assessed"
    /\ Savings(StaleIopsMissingObservationInput) = 0
    /\ Classify(StaleIopsMissingIopsInput) = "not-assessed"
    /\ Savings(StaleIopsMissingIopsInput) = 0
    /\ Classify(MissingObservationInput) = "not-assessed"
    /\ Savings(MissingObservationInput) = 0
    /\ Classify(MissingScopeInput) = "not-assessed"
    /\ Savings(MissingScopeInput) = 0
    /\ Classify(MissingIopsInput) = "not-assessed"
    /\ Savings(MissingIopsInput) = 0
    /\ Classify(StaleIopsMissingIopsInput) = "not-assessed"
    /\ Savings(StaleIopsMissingIopsInput) = 0
    /\ Classify(UnknownVolumeTypeIopsInput) = "not-assessed"
    /\ Savings(UnknownVolumeTypeIopsInput) = 0
    /\ Classify(UnknownIopsInput) = "not-assessed"
    /\ Savings(UnknownIopsInput) = 0
    /\ Classify(UnknownTypeUnattachedInput) = "not-assessed"
    /\ Savings(UnknownTypeUnattachedInput) = 0
    /\ Classify(NoStorageRateInput) = "not-assessed"
    /\ Savings(NoStorageRateInput) = 0

PricedSavingsEqualsComponent ==
    \A input \in AllInputs :
        Classify(input) = "priced" => Savings(input) = ComponentOf(input)
    /\ ComponentOf(UnattachedPricedInput) = 800
    /\ ComponentOf(StaleIopsPricedInput) = 2000
    /\ Savings(UnattachedPricedInput) = 800
    /\ Savings(StaleIopsPricedInput) = 2000
    /\ Classify(Gp3ExcludedInput) = "not-eligible"
    /\ Savings(Gp3ExcludedInput) = 0
    /\ LookbackDays("ebs.unattached_volume") = 30
    /\ LookbackDays("ebs.detached_stale_provisioned_iops") = 30
    /\ UnattachedThreshold = 31
    /\ StaleIopsThreshold = 31

NegativeQuantitiesNotAssessed ==
    /\ Classify(NegativeDaysInput) = "not-assessed"
    /\ Savings(NegativeDaysInput) = 0
    /\ Classify(NegativeGibInput) = "not-assessed"
    /\ Savings(NegativeGibInput) = 0
    /\ Classify(NegativeIopsInput) = "not-assessed"

    /\ Savings(NegativeIopsInput) = 0

StaleIopsNonBilledTypesNotEligible ==
    /\ \A input \in AllInputs :
         ((input.check = "ebs.detached_stale_provisioned_iops"
           /\ input.vol.state = "available"
           /\ input.vol.iops # MissingIops
           /\ ObservationKnown(input)
           /\ ScopeKnown(input)
           /\ input.vol.days >= 0
          /\ input.vol.gib >= 0
          /\ input.vol.vtype # "unknown"
          /\ ~BillsProvisionedIops(input.vol))
             => Classify(input) = "not-eligible")
    /\ Classify(Gp2StaleIopsInput) = "not-eligible"
    /\ Savings(Gp2StaleIopsInput) = 0
    /\ Classify(StandardStaleIopsInput) = "not-eligible"
    /\ Savings(StandardStaleIopsInput) = 0

RetentionBlocksGuidance ==
    \A input \in AllInputs :
        input.vol.locked => Classify(input) # "priced"
    /\ Classify(LockedInput) = "protected"
    /\ Savings(LockedInput) = 0
    /\ Remediation(LockedInput) = "none"

HistoryEntry(input) ==
    IF input \in FailureInputs THEN IntakeFailure(input) ELSE Result(input)
HistoryEntryDomain == {HistoryEntry(i) : i \in InputDomain}
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerHistory(input) ==
    IF input \in FailureInputs THEN NoConsumerResult ELSE ConsumerResult(input)



VARIABLES phase, call, public_result, consumer_result, history, consumer_history, publication, section_status
vars == <<phase, call, public_result, consumer_result, history, consumer_history, publication, section_status>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoConsumerResult
    /\ history = <<>>
    /\ consumer_history = <<>>
    /\ publication = <<>>
    /\ section_status = "unavailable"

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ IF Calls[call] \in FailureInputs
       THEN /\ public_result' = NoResult
            /\ consumer_result' = NoConsumerResult
            /\ history' = Append(history, IntakeFailure(Calls[call]))
            /\ consumer_history' = Append(consumer_history, NoConsumerResult)
            /\ publication' = <<>>
            /\ section_status' = "unavailable"
       ELSE LET result == Result(Calls[call])
                consumer == ConsumerResult(Calls[call])
            IN /\ public_result' = result
               /\ consumer_result' = consumer
               /\ history' = Append(history, result)
               /\ consumer_history' = Append(consumer_history, consumer)
               /\ publication' = IF result.classification = "priced"
                                 THEN <<result.savings>>
                                 ELSE <<>>
               /\ section_status' = IF result.classification = "not-assessed"
                                    THEN "partial"
                                    ELSE "complete"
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
    /\ Calls \in Seq(InputDomain)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ConsumerBoundaryResultDomain
    /\ history \in Seq(HistoryEntryDomain)
    /\ Len(history) <= CallLimit
    /\ consumer_history \in Seq(ConsumerBoundaryResultDomain)
    /\ Len(consumer_history) <= CallLimit
    /\ publication \in ({<<n>> : n \in 0..80000} \cup {<<>>})
    /\ section_status \in {"unavailable", "partial", "complete"}

DuplicateRows ==
    << [subject |-> "vol-1", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |-> Vol("available", "gp3", 100, 4000, 31, FALSE, "ec2-describe-volumes")],
       [subject |-> "vol-1", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |-> Vol("available", "gp3", 100, 4000, 31, FALSE, "ec2-describe-volumes")] >>
ConflictRows ==
    << [subject |-> "vol-1", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |-> Vol("available", "gp3", 100, 4000, 31, FALSE, "ec2-describe-volumes")],
       [subject |-> "vol-1", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |-> Vol("available", "gp3", 200, 4000, 30, FALSE, "ec2-describe-volumes")] >>
DifferentSubjectRows ==
    << [subject |-> "vol-1", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |-> Vol("available", "gp3", 100, 4000, 31, FALSE, "ec2-describe-volumes")],
       [subject |-> "vol-2", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |->           Vol("available", "gp3", 200, 4000, 30, FALSE, "ec2-describe-volumes")] >>
UnknownSubjectRows ==
    << [subject |-> "vol-unknown", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |-> Vol("unknown", "gp3", 100, 0, 7, FALSE, "ec2-describe-volumes")] >>

MixedSubjectRows ==
    << [subject |-> "vol-1", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |-> Vol("available", "gp3", 100, 4000, 31, FALSE, "ec2-describe-volumes")],
       [subject |-> "vol-1", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |->           Vol("available", "gp3", 200, 4000, 30, FALSE, "ec2-describe-volumes")],
       [subject |-> "vol-2", rates |-> FullRates,
        evidence_source |-> "ec2:DescribeVolumes",
        vol |->           Vol("available", "gp3", 300, 4000, 30, FALSE, "ec2-describe-volumes")] >>

ConsumerDedupesAndFailsClosed ==
    /\ Len(ConsumerBoundary(DuplicateRows)) = 2
    /\ Len(ConsumerBoundary(UnknownSubjectRows)) = 2
    /\ ConsumerBoundary(UnknownSubjectRows)[1].check = "ebs.unattached_volume"
    /\ ConsumerBoundary(UnknownSubjectRows)[1].classification = "not-assessed"
    /\ ConsumerBoundary(UnknownSubjectRows)[2].check = "ebs.detached_stale_provisioned_iops"
    /\ ConsumerBoundary(UnknownSubjectRows)[2].classification = "not-assessed"
    /\ ConsumerBoundary(UnknownSubjectRows)[1].savings = 0
    /\ ConsumerBoundary(UnknownSubjectRows)[2].savings = 0
    /\ ConsumerBoundary(UnknownSubjectRows)[1].input.check = "ebs.unattached_volume"
    /\ ConsumerBoundary(UnknownSubjectRows)[2].input.check = "ebs.detached_stale_provisioned_iops"
    /\ ConsumerBoundary(DuplicateRows)[1].classification = "priced"
    /\ ConsumerBoundary(DuplicateRows)[1].check = "ebs.unattached_volume"
    /\ ConsumerBoundary(DuplicateRows)[1].savings = 800
    /\ ConsumerBoundary(DuplicateRows)[1].remediation = "delete-volume"
    /\ ConsumerBoundary(DuplicateRows)[2].classification = "not-eligible"
    /\ ConsumerBoundary(DuplicateRows)[2].check = "ebs.detached_stale_provisioned_iops"
    /\ ConsumerBoundary(DuplicateRows)[2].savings = 0
    /\ ConsumerBoundary(DuplicateRows)[2].remediation = "none"
    /\ Len(ConsumerBoundary(ConflictRows)) = 2
    /\ ConsumerBoundary(ConflictRows)[1].classification = "not-assessed"
    /\ ConsumerBoundary(ConflictRows)[1].check = "ebs.unattached_volume"
    /\ ConsumerBoundary(ConflictRows)[1].savings = 0
    /\ ConsumerBoundary(ConflictRows)[2].classification = "not-assessed"
    /\ ConsumerBoundary(ConflictRows)[2].check = "ebs.detached_stale_provisioned_iops"
    /\ ConsumerBoundary(ConflictRows)[2].savings = 0
    /\ Len(ConsumerBoundary(DifferentSubjectRows)) = 4
    /\ ConsumerBoundary(DifferentSubjectRows)[1].subject = "vol-1"
    /\ ConsumerBoundary(DifferentSubjectRows)[1].check = "ebs.unattached_volume"
    /\ ConsumerBoundary(DifferentSubjectRows)[1].classification = "priced"
    /\ ConsumerBoundary(DifferentSubjectRows)[1].savings = 800
    /\ ConsumerBoundary(DifferentSubjectRows)[2].subject = "vol-1"
    /\ ConsumerBoundary(DifferentSubjectRows)[2].check = "ebs.detached_stale_provisioned_iops"
    /\ ConsumerBoundary(DifferentSubjectRows)[2].classification = "not-eligible"
    /\ ConsumerBoundary(DifferentSubjectRows)[2].savings = 0
    /\ ConsumerBoundary(DifferentSubjectRows)[3].subject = "vol-2"
    /\ ConsumerBoundary(DifferentSubjectRows)[3].check = "ebs.unattached_volume"
    /\ ConsumerBoundary(DifferentSubjectRows)[3].classification = "below-threshold"
    /\ ConsumerBoundary(DifferentSubjectRows)[3].savings = 0
    /\ ConsumerBoundary(DifferentSubjectRows)[4].subject = "vol-2"
    /\ ConsumerBoundary(DifferentSubjectRows)[4].check = "ebs.detached_stale_provisioned_iops"
    /\ ConsumerBoundary(DifferentSubjectRows)[4].classification = "not-eligible"
    /\ ConsumerBoundary(DifferentSubjectRows)[4].savings = 0
    /\ Len(ConsumerBoundary(MixedSubjectRows)) = 4
    /\ ConsumerBoundary(MixedSubjectRows)[1].subject = "vol-1"
    /\ ConsumerBoundary(MixedSubjectRows)[1].check = "ebs.unattached_volume"
    /\ ConsumerBoundary(MixedSubjectRows)[1].classification = "not-assessed"
    /\ ConsumerBoundary(MixedSubjectRows)[2].subject = "vol-1"
    /\ ConsumerBoundary(MixedSubjectRows)[2].check = "ebs.detached_stale_provisioned_iops"
    /\ ConsumerBoundary(MixedSubjectRows)[2].classification = "not-assessed"
    /\ ConsumerBoundary(MixedSubjectRows)[1].savings = 0
    /\ ConsumerBoundary(MixedSubjectRows)[2].savings = 0
    /\ ConsumerBoundary(MixedSubjectRows)[3].subject = "vol-2"
    /\ ConsumerBoundary(MixedSubjectRows)[3].check = "ebs.unattached_volume"
    /\ ConsumerBoundary(MixedSubjectRows)[3].classification = "below-threshold"
    /\ ConsumerBoundary(MixedSubjectRows)[3].savings = 0
    /\ ConsumerBoundary(MixedSubjectRows)[4].subject = "vol-2"
    /\ ConsumerBoundary(MixedSubjectRows)[4].check = "ebs.detached_stale_provisioned_iops"
    /\ ConsumerBoundary(MixedSubjectRows)[4].classification = "not-eligible"
    /\ ConsumerBoundary(MixedSubjectRows)[4].savings = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ Len(consumer_history) = Len(history)
    /\ \A i \in 1..Len(history) : history[i] = HistoryEntry(Calls[i])
    /\ \A i \in 1..Len(consumer_history) :
        consumer_history[i] = ConsumerHistory(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 =>
        IF history[Len(history)].kind = "intake-error"
        THEN public_result = NoResult
        ELSE public_result = history[Len(history)])
    /\ (Len(consumer_history) = 0 => consumer_result = NoConsumerResult)
    /\ (Len(consumer_history) > 0 => consumer_result = consumer_history[Len(consumer_history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 => consumer_result = NoConsumerResult)
    /\ (Len(history) > 0 =>
        consumer_result = ConsumerHistory(Calls[Len(history)]))

NoUnverifiedPublication ==
    /\ (public_result.kind = "no-result" => publication = <<>>)
    /\ (Len(history) > 0 /\ history[Len(history)].kind = "intake-error" =>
        public_result = NoResult /\ consumer_result = NoConsumerResult
        /\ publication = <<>> /\ section_status = "unavailable")
    /\ (public_result.kind = "assessment" /\ public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.kind = "assessment" /\ public_result.classification = "not-assessed" => section_status = "partial")
    /\ (public_result.kind = "assessment" /\ public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.kind = "assessment" /\ public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.kind = "assessment" /\ public_result.classification = "protected" => publication = <<>>)
    /\ (public_result.kind = "assessment" /\ public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

RejectionAfterPricedHasNoStalePublication ==
    /\ (Scenario = "failure" /\ call = 1 => publication = <<>>)
    /\ (Scenario = "failure" /\ call = 2 /\ phase = "ready" =>
        publication = <<800>>
        /\ consumer_result[1].classification = "priced"
        /\ consumer_result[1].check = "ebs.unattached_volume")
    /\ (Scenario = "failure" /\ call = 3 /\ phase = "ready" =>
        publication = <<>>
        /\ public_result = NoResult
        /\ consumer_result = NoConsumerResult
        /\ section_status = "unavailable")
    /\ (Scenario = "failure" /\ call = 4 /\ phase = "ready" =>
        publication = <<2000>>
        /\ consumer_result[2].classification = "priced"
        /\ consumer_result[2].check = "ebs.detached_stale_provisioned_iops")
    /\ (Scenario = "failure" /\ call = 5 /\ phase = "ready" =>
        publication = <<>>
        /\ public_result = NoResult
        /\ consumer_result = NoConsumerResult
        /\ section_status = "unavailable")
    /\ (Scenario = "failure" /\ call = 6 /\ phase = "ready" =>
        publication = <<2000>>
        /\ consumer_result[2].classification = "priced"
        /\ consumer_result[2].check = "ebs.detached_stale_provisioned_iops")
    /\ (Scenario = "failure" /\ phase = "done" =>
        publication = <<800>>
        /\ consumer_result[2].classification = "not-eligible"
        /\ consumer_result[2].check = "ebs.detached_stale_provisioned_iops")

ValidRecoveryPublishesAgain ==
    /\ (Scenario = "failure" /\ call = 4 /\ phase = "ready" =>
        public_result = Result(StaleIopsPricedInput)
        /\ publication = <<public_result.savings>>
        /\ section_status = "complete")
    /\ (Scenario = "failure" /\ phase = "done" =>
        public_result = Result(UnattachedPricedInput)
        /\ publication = <<public_result.savings>>
        /\ section_status = "complete")

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(UnattachedPricedInput)
    /\ history[2] = Result(StaleIopsPricedInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 800
    /\ history[1].remediation = "delete-volume"
    /\ history[2].classification = "priced"
    /\ history[2].savings = 2000
    /\ history[2].remediation = "reduce-iops-to-baseline"
    /\ history[1].check # history[2].check
    /\ public_result = history[2]
    /\ consumer_history[1][1].check = "ebs.unattached_volume"
    /\ consumer_history[1][1].classification = "priced"
    /\ consumer_history[1][1].savings = 800
    /\ consumer_history[1][1].remediation = "delete-volume"
    /\ consumer_history[1][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[1][2].classification = "not-eligible"
    /\ consumer_history[1][2].savings = 0
    /\ consumer_history[1][2].remediation = "none"
    /\ consumer_history[2][1].check = "ebs.unattached_volume"
    /\ consumer_history[2][1].classification = "priced"
    /\ consumer_history[2][1].savings = 800
    /\ consumer_history[2][1].remediation = "delete-volume"
    /\ consumer_history[2][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[2][2].classification = "priced"
    /\ consumer_history[2][2].savings = 2000
    /\ consumer_history[2][2].remediation = "reduce-iops-to-baseline"
    /\ consumer_result[1].check = "ebs.unattached_volume"
    /\ consumer_result[2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_result[2].classification = "priced"
    /\ consumer_result[2].savings = 2000
    /\ consumer_result[2].remediation = "reduce-iops-to-baseline"
    /\ publication = <<2000>>
    /\ section_status = "complete"

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 6
    /\ history[1] = Result(UnattachedPricedInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 800
    /\ history[2] = IntakeFailure(InvalidSourceInput)
    /\ history[2].kind = "intake-error"
    /\ history[2].error = "UnsupportedEvidenceSource"
    /\ history[3] = Result(StaleIopsPricedInput)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 2000
    /\ history[4] = IntakeFailure(StaleIopsInvalidSourceInput)
    /\ history[4].kind = "intake-error"
    /\ history[4].error = "UnsupportedEvidenceSource"
    /\ history[5] = Result(StaleIopsPricedInput)
    /\ history[5].classification = "priced"
    /\ history[5].savings = 2000
    /\ history[6] = Result(UnattachedPricedInput)
    /\ history[6].classification = "priced"
    /\ history[6].savings = 800
    /\ history[2].input.evidence_source = ""
    /\ history[4].input.evidence_source = ""
    /\ history[2].check # history[4].check
    /\ consumer_history[2] = NoConsumerResult
    /\ consumer_history[4] = NoConsumerResult
    /\ consumer_history[1][1].classification = "priced"
    /\ consumer_history[1][1].check = "ebs.unattached_volume"
    /\ consumer_history[1][1].savings = 800
    /\ consumer_history[1][1].remediation = "delete-volume"
    /\ consumer_history[1][2].classification = "not-eligible"
    /\ consumer_history[1][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[1][2].savings = 0
    /\ consumer_history[1][2].remediation = "none"
    /\ consumer_history[3][1].classification = "priced"
    /\ consumer_history[3][1].check = "ebs.unattached_volume"
    /\ consumer_history[3][1].savings = 800
    /\ consumer_history[3][1].remediation = "delete-volume"
    /\ consumer_history[3][2].classification = "priced"
    /\ consumer_history[3][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[3][2].savings = 2000
    /\ consumer_history[3][2].remediation = "reduce-iops-to-baseline"
    /\ consumer_history[5][1].classification = "priced"
    /\ consumer_history[5][1].check = "ebs.unattached_volume"
    /\ consumer_history[5][1].savings = 800
    /\ consumer_history[5][1].remediation = "delete-volume"
    /\ consumer_history[5][2].classification = "priced"
    /\ consumer_history[5][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[5][2].savings = 2000
    /\ consumer_history[5][2].remediation = "reduce-iops-to-baseline"
    /\ consumer_history[6][1].classification = "priced"
    /\ consumer_history[6][1].check = "ebs.unattached_volume"
    /\ consumer_history[6][1].savings = 800
    /\ consumer_history[6][1].remediation = "delete-volume"
    /\ consumer_history[6][2].classification = "not-eligible"
    /\ consumer_history[6][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[6][2].savings = 0
    /\ consumer_history[6][2].remediation = "none"
    /\ history[5].check # history[6].check
    /\ section_status = "complete"
    /\ public_result = history[6]
    /\ consumer_result[2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_result[2].classification = "not-eligible"
    /\ consumer_result[2].savings = 0
    /\ consumer_result[2].remediation = "none"
    /\ publication = <<800>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(BelowWindowInput)
    /\ history[1].classification = "below-threshold"
    /\ history[1].savings = 0
    /\ history[2] = Result(ExactWindowInput)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 800
    /\ history[3] = Result(StaleBelowWindowInput)
    /\ history[3].classification = "below-threshold"
    /\ history[3].savings = 0
    /\ history[4] = Result(StaleExactWindowInput)
    /\ history[4].classification = "priced"
    /\ history[4].savings = 500
    /\ ExactWindowInput.vol.days = UnattachedThreshold
    /\ BelowWindowInput.vol.days = UnattachedThreshold - 1
    /\ StaleExactWindowInput.vol.days = StaleIopsThreshold
    /\ StaleBelowWindowInput.vol.days = StaleIopsThreshold - 1
    /\ consumer_history[1][1].classification = "below-threshold"
    /\ consumer_history[1][1].check = "ebs.unattached_volume"
    /\ consumer_history[1][2].classification = "not-eligible"
    /\ consumer_history[1][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[2][1].classification = "priced"
    /\ consumer_history[2][1].check = "ebs.unattached_volume"
    /\ consumer_history[2][1].savings = 800
    /\ consumer_history[2][2].classification = "not-eligible"
    /\ consumer_history[2][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[3][1].classification = "below-threshold"
    /\ consumer_history[3][1].check = "ebs.unattached_volume"
    /\ consumer_history[3][1].savings = 0
    /\ consumer_history[3][2].classification = "below-threshold"
    /\ consumer_history[3][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[4][1].classification = "priced"
    /\ consumer_history[4][1].check = "ebs.unattached_volume"
    /\ consumer_history[4][1].savings = 800
    /\ consumer_history[4][2].classification = "priced"
    /\ consumer_history[4][2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_history[4][2].savings = 500
    /\ public_result = history[4]
    /\ consumer_result[2].check = "ebs.detached_stale_provisioned_iops"
    /\ consumer_result[2].classification = "priced"
    /\ consumer_result[2].savings = 500
    /\ consumer_result[2].remediation = "reduce-iops-to-baseline"
    /\ publication = <<500>>
    /\ section_status = "complete"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
