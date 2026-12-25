---- MODULE AssessmentWbackup03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbackup03"
CheckAmi == "backup.stale_ami_backing_chain"
CheckDup == "backup.duplicate_policy_schedules"

ThresholdAmi == 91
ThresholdDup == 2
AgeMax == 20000
DefaultWindowStart == 19316

DayMissing == -1
StartMissing == -2
EndMissing == -1
FlagMissing == "observed-missing"
ObservedTrue == "observed-true"
ObservedFalse == "observed-false"
ObservedMissing == FlagMissing

CountMissing == -1
CountInvalid == 0
ProtMissing == "missing"
ScheduleActive == "active"
ScheduleInactive == "inactive"
ScheduleUnknown == "unknown"
PlanLookbackDays == 30

AmiIds == {CheckAmi}
DupIds == {CheckDup}
Checks == AmiIds \union DupIds

ProtectStates == {"unprotected", "legal-hold", "vault-lock", "retained-policy", ProtMissing}
Classifications == {"waste", "below-threshold", "exclusion-protected", "unique-schedule",
                     "schedule-not-duplicated", "live-reference", "not-assessed", "not-assessed-deps", "invalid-observation"}
Effects == {"NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)", "NoEconomicClaim(NoBilledQuantityForScheduleCount)", "NoEconomicClaim(NoVerifiedOpportunity)"}
Remedies == {"owner-review-stale-ami-chain", "owner-review-duplicate-schedules", "none"}

AmiInput(day, start, end, complete, nonempty, prot, id) ==
    [check |-> CheckAmi, kind |-> "ami", subject_id |-> id,
     day |-> day, ami_creation_day |-> day, live_reference |-> ObservedFalse,
     start |-> start, end |-> end, chain_complete |-> complete, chain_nonempty |-> nonempty,
     entries |-> FlagMissing, schedules |-> FlagMissing, sched |-> FlagMissing,
     count |-> CountMissing, prot |-> prot]

DuplicateRuleCount(rules, schedule) ==
    Cardinality({i \in 1..Len(rules) :
        rules[i].active = ScheduleActive /\ rules[i].schedule = schedule})

DerivedActiveScheduleCount(rules) ==
    IF \E i \in 1..Len(rules) : rules[i].active = ScheduleUnknown
    THEN <<"missing", CountMissing>>
    ELSE <<"known", DuplicateRuleCount(rules, "same")>>

ActiveDuplicateWitness ==
    <<[active |-> ScheduleActive, rule_id |-> "rule-a", schedule |-> "same"],
      [active |-> ScheduleActive, rule_id |-> "rule-b", schedule |-> "same"],
      [active |-> ScheduleInactive, rule_id |-> "rule-c", schedule |-> "same"]>>
InactiveDuplicateWitness ==
    <<[active |-> ScheduleInactive, rule_id |-> "rule-a", schedule |-> "same"],
      [active |-> ScheduleInactive, rule_id |-> "rule-b", schedule |-> "same"]>>
MixedActivityWitness ==
    <<[active |-> ScheduleActive, rule_id |-> "rule-a", schedule |-> "same"],
      [active |-> ScheduleInactive, rule_id |-> "rule-b", schedule |-> "same"]>>
UnknownActivityWitness ==
    <<[active |-> ScheduleActive, rule_id |-> "rule-a", schedule |-> "same"],
      [active |-> ScheduleUnknown, rule_id |-> "rule-b", schedule |-> "same"]>>

ActiveScheduleFiltering ==
    /\ DerivedActiveScheduleCount(ActiveDuplicateWitness) = <<"known", 2>>
    /\ DerivedActiveScheduleCount(InactiveDuplicateWitness) = <<"known", 0>>
    /\ DerivedActiveScheduleCount(MixedActivityWitness) = <<"known", 1>>
    /\ DerivedActiveScheduleCount(UnknownActivityWitness) = <<"missing", CountMissing>>

DupInput(start, end, entries, schedules, sched, count, prot, id) ==
    [check |-> CheckDup, kind |-> "plan", subject_id |-> id,
     day |-> DayMissing, ami_creation_day |-> DayMissing, live_reference |-> FlagMissing,
     start |-> start, end |-> end, chain_complete |-> "observed-false", chain_nonempty |-> "observed-false",
     entries |-> entries, schedules |-> schedules, sched |-> sched,
     count |-> count, prot |-> prot]

End == 20000
AmiP == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, ObservedTrue, ObservedTrue, "unprotected", "ami-T1")
AmiAt90 == AmiInput(End - ThresholdAmi + 1, DefaultWindowStart, End, ObservedTrue, ObservedTrue, "unprotected", "ami-T2")
AmiFreshCreation == [AmiP EXCEPT !.ami_creation_day = End - ThresholdAmi + 1]
AmiLiveReference == [AmiP EXCEPT !.live_reference = ObservedTrue]
AmiNoCreationDate == [AmiP EXCEPT !.ami_creation_day = DayMissing]
AmiNoReferenceClosure == [AmiP EXCEPT !.live_reference = ObservedMissing]
AmiEmpty == AmiInput(DayMissing, DefaultWindowStart, End, ObservedTrue, ObservedFalse, "unprotected", "ami-T3")
AmiEmptyMissingCompleteness == AmiInput(DayMissing, DefaultWindowStart, End, ObservedMissing, ObservedFalse, "unprotected", "ami-T18")
AmiEmptyPartialCompleteness == AmiInput(DayMissing, DefaultWindowStart, End, ObservedFalse, ObservedFalse, "unprotected", "ami-T19")
AmiProtected == AmiInput(End - ThresholdAmi - 1, DefaultWindowStart, End, ObservedTrue, ObservedTrue, "legal-hold", "ami-T4")
AmiNoDay == AmiInput(DayMissing, DefaultWindowStart, End, ObservedTrue, ObservedTrue, "unprotected", "ami-T5")
AmiNoDayAfterAccepted == [AmiP EXCEPT !.day = DayMissing]
AmiNoEnd == AmiInput(End - ThresholdAmi, DefaultWindowStart, EndMissing, ObservedTrue, ObservedTrue, "unprotected", "ami-T6")
AmiNoProt == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, ObservedTrue, ObservedTrue, ProtMissing, "ami-T7")
AmiPartialChain == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, ObservedFalse, ObservedTrue, "unprotected", "ami-T8")
AmiMissingChain == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, ObservedMissing, ObservedTrue, "unprotected", "ami-T12")
AmiMissingNonempty == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, ObservedTrue, ObservedMissing, "unprotected", "ami-T13")
AmiInWindow == AmiInput(End - ThresholdAmi + 1, End - ThresholdAmi + 2, End, ObservedTrue, ObservedTrue, "unprotected", "ami-T9")
AmiAtLookback == AmiInput(End - ThresholdAmi, End - ThresholdAmi, End, ObservedTrue, ObservedTrue, "unprotected", "ami-T10")
AmiNoStart == [AmiP EXCEPT !.start = StartMissing]
AmiAfterWindow == AmiInput(End + 1, DefaultWindowStart, End, ObservedTrue, ObservedTrue, "unprotected", "ami-T11")
DupP == DupInput(End - PlanLookbackDays, End, ObservedTrue, ObservedTrue, ObservedTrue, 2, "unprotected", "plan-T1")
DupAt1 == DupInput(End - PlanLookbackDays, End, ObservedTrue, ObservedTrue, ObservedTrue, 1, "unprotected", "plan-T2")
DupDistinct == DupInput(End - PlanLookbackDays, End, ObservedTrue, ObservedTrue, ObservedFalse, 2, "unprotected", "plan-T11")
DupProtected == DupInput(End - PlanLookbackDays, End, ObservedTrue, ObservedTrue, ObservedTrue, 3, "vault-lock", "plan-T3")
DupNoCount == DupInput(End - PlanLookbackDays, End, ObservedTrue, ObservedTrue, ObservedTrue, CountMissing, "unprotected", "plan-T4")
DupNoCountAfterAccepted == [DupP EXCEPT !.count = CountMissing]
DupZeroCount == DupInput(End - PlanLookbackDays, End, ObservedTrue, ObservedTrue, ObservedTrue, CountInvalid, "unprotected", "plan-T5")
DupNoSched == DupInput(End - PlanLookbackDays, End, ObservedTrue, ObservedTrue, ObservedFalse, 2, "unprotected", "plan-T6")
DupPartialEntries == DupInput(End - PlanLookbackDays, End, ObservedFalse, ObservedTrue, ObservedTrue, 2, "unprotected", "plan-T7")
DupPartialSchedules == DupInput(End - PlanLookbackDays, End, ObservedTrue, ObservedFalse, ObservedTrue, 2, "unprotected", "plan-T8")
DupMissingEntries == DupInput(End - PlanLookbackDays, End, FlagMissing, "observed-true", "observed-true", 2, "unprotected", "plan-T12")
DupMissingSchedules == DupInput(End - PlanLookbackDays, End, "observed-true", FlagMissing, "observed-true", 2, "unprotected", "plan-T13")
DupMissingPair == DupInput(End - PlanLookbackDays, End, "observed-true", "observed-true", FlagMissing, 2, "unprotected", "plan-T14")
DupNoEnd == [DupP EXCEPT !.end = EndMissing]
DupNoStart == [DupP EXCEPT !.start = StartMissing]
DupShort == DupInput(End - PlanLookbackDays + 1, End, ObservedTrue, ObservedTrue, ObservedTrue, 2, "unprotected", "plan-T10")
AmiNoChainComplete == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, ObservedMissing, ObservedTrue, "unprotected", "ami-T12")
AmiConflict == [AmiP EXCEPT !.end = EndMissing]
DupConflict == [DupP EXCEPT !.count = CountMissing]
AmiNoChainEntries == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, ObservedTrue, ObservedMissing, "unprotected", "ami-T13")
AmiNoSnapshot == AmiInput(DayMissing, DefaultWindowStart, End, ObservedTrue, ObservedTrue, "unprotected", "ami-T14")
DupNoPlanEnd == DupInput(End - PlanLookbackDays, EndMissing, ObservedTrue, ObservedTrue, ObservedTrue, 2, "unprotected", "plan-T15")
DupNoPlanEntries == DupInput(End - PlanLookbackDays, End, FlagMissing, ObservedTrue, ObservedTrue, 2, "unprotected", "plan-T16")
DupNoScheduleSet == DupInput(End - PlanLookbackDays, End, ObservedTrue, FlagMissing, ObservedTrue, 2, "unprotected", "plan-T17")

AllInputs == {AmiP, AmiAt90, AmiEmpty, AmiProtected, AmiNoDay, AmiNoDayAfterAccepted, AmiNoEnd, AmiNoProt,
              AmiConflict, DupConflict,
              AmiFreshCreation, AmiLiveReference, AmiNoCreationDate, AmiNoReferenceClosure,
              AmiPartialChain, AmiMissingChain, AmiMissingNonempty, AmiEmptyMissingCompleteness,
              AmiEmptyPartialCompleteness, AmiInWindow, AmiAtLookback, AmiAfterWindow, AmiNoStart,
              AmiNoChainComplete, AmiNoChainEntries, AmiNoSnapshot,
              DupP, DupAt1, DupProtected, DupNoCount, DupNoCountAfterAccepted, DupZeroCount, DupNoSched,
              DupPartialEntries, DupPartialSchedules, DupMissingEntries, DupMissingSchedules, DupMissingPair,
              DupNoEnd, DupNoStart, DupShort, DupDistinct, DupNoPlanEnd, DupNoPlanEntries, DupNoScheduleSet}

AmiAge(input) ==
    IF input.end = EndMissing \/ input.day = DayMissing
    THEN DayMissing
    ELSE input.end - input.day

AmiAgeValid(input) == AmiAge(input) >= 0 /\ AmiAge(input) <= AgeMax

AmiEligible(input) ==
    input.check = CheckAmi
    /\ input.start # StartMissing
    /\ input.end # EndMissing

DupEligible(input) ==
    input.check = CheckDup
    /\ input.start # StartMissing
    /\ input.end # EndMissing
    /\ input.entries \in {ObservedTrue, ObservedFalse}
    /\ input.schedules \in {ObservedTrue, ObservedFalse}
    /\ input.sched \in {ObservedTrue, ObservedFalse}

AmiClassify(input) ==
    IF input.end = EndMissing \/ input.start = StartMissing
    THEN "not-assessed"
    ELSE IF input.start > input.end
         THEN "invalid-observation"
         ELSE IF input.end - input.start < ThresholdAmi
              THEN "not-assessed-deps"
              ELSE IF input.chain_complete = FlagMissing \/ input.chain_nonempty = FlagMissing
                   THEN "not-assessed"
                   ELSE IF input.chain_complete = ObservedFalse
                        THEN "not-assessed-deps"
                        ELSE IF input.chain_nonempty = FlagMissing
                             THEN "not-assessed"
                             ELSE IF input.chain_nonempty = ObservedFalse
                                  THEN IF input.prot # "unprotected"
                                       THEN IF input.prot = ProtMissing
                                            THEN "not-assessed"
                                            ELSE "exclusion-protected"
                                       ELSE "not-assessed"
                                  ELSE IF input.day = DayMissing
                                       THEN "not-assessed"
                                       ELSE IF input.day > input.end
                                            THEN "invalid-observation"
                                            ELSE IF ~AmiAgeValid(input)
                                                 THEN "invalid-observation"
                                                 ELSE IF input.prot # "unprotected"
                                                      THEN IF input.prot = ProtMissing
                                                           THEN "not-assessed"
                                                           ELSE "exclusion-protected"
                                                      ELSE IF AmiAge(input) >= ThresholdAmi
                                                           THEN IF input.ami_creation_day = DayMissing \/ input.live_reference = FlagMissing
                                                                THEN "not-assessed"
                                                                ELSE IF input.ami_creation_day > input.end
                                                                     THEN "invalid-observation"
                                                                     ELSE IF input.end - input.ami_creation_day < ThresholdAmi
                                                                          THEN "below-threshold"
                                                                          ELSE IF input.live_reference = ObservedTrue
                                                                               THEN "live-reference"
                                                                               ELSE "waste"
                                                           ELSE "below-threshold"


DupClassify(input) ==
    IF ~DupEligible(input)
    THEN "not-assessed"
    ELSE IF input.start > input.end
         THEN "invalid-observation"
         ELSE IF input.end - input.start < PlanLookbackDays
              THEN "not-assessed-deps"
              ELSE IF input.entries = "observed-false"
                   THEN "not-assessed-deps"
                   ELSE IF input.schedules = "observed-false"
                        THEN "not-assessed-deps"
                        ELSE IF input.sched = "observed-false"
                             THEN "schedule-not-duplicated"
                             ELSE IF input.count = CountMissing
                                  THEN "not-assessed"
                                  ELSE IF input.count < 1
                                       THEN "invalid-observation"
                                       ELSE IF input.count < ThresholdDup
                                            THEN "unique-schedule"
                                            ELSE IF input.prot # "unprotected"
                                                 THEN IF input.prot = ProtMissing
                                                      THEN "not-assessed"
                                                      ELSE "exclusion-protected"
                                                 ELSE "waste"

Classify(input) ==
    IF input.check = CheckAmi
    THEN AmiClassify(input)
    ELSE DupClassify(input)

Effect(input) ==
    IF Classify(input) = "waste" /\ input.check = CheckAmi
    THEN "NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)"
    ELSE IF Classify(input) = "waste" /\ input.check = CheckDup
         THEN "NoEconomicClaim(NoBilledQuantityForScheduleCount)"
         ELSE "NoEconomicClaim(NoVerifiedOpportunity)"

Savings(input) == 0

PolicyAmi ==
    [check |-> CheckAmi,
     eligible_kind |-> "ami-backing-chain",
     source |-> "EC2 DescribeImages/DescribeSnapshots/DescribeLaunchTemplateVersions",
     account_region_scope |-> "per AWS account and EC2 region; AMI and every referenced EBS snapshot share the collected scope",
     evidence_unit |-> "elapsed UTC days; AMI ID to EBS snapshot ID identity chain",
     signal |-> "complete AMI-to-EBS chain and launch-template closure; every AMI CreationDate and snapshot StartTime meets the age threshold",
     threshold |-> ThresholdAmi,
     lookback_days |-> ThresholdAmi,
     excludes |-> <<"incomplete-chain", "missing-protection", "legal-hold", "vault-lock", "retained-policy">>,
     remediation |-> "owner-review-stale-ami-chain",
     economic_limit |-> "no-proven-billed-incremental-snapshot-bytes-or-dated-regional-tier-quote",
     pricing_authority |-> "none-established",
     pricing_source |-> "none-until-incremental-EBS-snapshot-quantity-proven",
     pricing_effective_date |-> "not-applicable-no-offer-selected",
     pricing_unit |-> "none-snapshot-age-is-not-billed-storage-quantity",
     pricing_currency |-> "none-no-monetary-conversion",
     pricing_scope |-> "none-account-region-tier-applicability-unestablished"]

PolicyDup ==
    [check |-> CheckDup,
     eligible_kind |-> "aws-backup-plan",
     source |-> "AWS Backup ListBackupPlans/GetBackupPlan",
     account_region_scope |-> "per AWS account and AWS Backup region; only completely collected plans and rules in scope",
     evidence_unit |-> "identical vault, resource-selector, frequency, expression, and retention tuples per plan across distinct rule IDs",
     signal |-> "complete plan pages and GetBackupPlan rules/selections; count exact matching vault, selector, frequency, expression, and retention tuples across distinct rule IDs",
     threshold |-> ThresholdDup,
     lookback_days |-> PlanLookbackDays,
     excludes |-> <<"incomplete-pagination", "missing-UTC-window", "missing-schedule", "missing-protection", "legal-hold", "vault-lock", "retained-policy">>,
     remediation |-> "owner-review-duplicate-schedules",
     economic_limit |-> "configuration-hygiene-only; no billed quantity",
     pricing_authority |-> "none-established",
     pricing_source |-> "none-schedule-count-is-not-billed-usage",
     pricing_effective_date |-> "not-applicable-no-offer-selected",
     pricing_unit |-> "none-no-billed-quantity",
     pricing_currency |-> "none-no-monetary-conversion",
     pricing_scope |-> "none-no-billed-backup-usage-scope"]

PolicyTable == <<PolicyAmi, PolicyDup>>
PolicyIdsDistinct == PolicyAmi.check # PolicyDup.check
PolicyTableExact ==
    /\ Len(PolicyTable) = 2
    /\ PolicyTable[1].check = CheckAmi
    /\ PolicyTable[1].threshold = ThresholdAmi
    /\ PolicyTable[1].lookback_days = ThresholdAmi
    /\ PolicyTable[1].eligible_kind = "ami-backing-chain"
     /\ PolicyTable[1].source = "EC2 DescribeImages/DescribeSnapshots/DescribeLaunchTemplateVersions"
    /\ PolicyTable[1].account_region_scope = "per AWS account and EC2 region; AMI and every referenced EBS snapshot share the collected scope"
    /\ PolicyTable[1].evidence_unit = "elapsed UTC days; AMI ID to EBS snapshot ID identity chain"
     /\ PolicyTable[1].signal = "complete AMI-to-EBS chain and launch-template closure; every AMI CreationDate and snapshot StartTime meets the age threshold"
    /\ PolicyTable[1].excludes = <<"incomplete-chain", "missing-protection", "legal-hold", "vault-lock", "retained-policy">>
    /\ PolicyTable[1].remediation = "owner-review-stale-ami-chain"
    /\ PolicyTable[1].threshold = 91
    /\ PolicyTable[1].lookback_days = 91
    /\ PolicyTable[1].lookback_days = PolicyTable[1].threshold
    /\ PolicyTable[1].economic_limit = "no-proven-billed-incremental-snapshot-bytes-or-dated-regional-tier-quote"
    /\ PolicyTable[1].pricing_authority = "none-established"
    /\ PolicyTable[1].pricing_source = "none-until-incremental-EBS-snapshot-quantity-proven"
    /\ PolicyTable[1].pricing_effective_date = "not-applicable-no-offer-selected"
    /\ PolicyTable[1].pricing_unit = "none-snapshot-age-is-not-billed-storage-quantity"
    /\ PolicyTable[1].pricing_currency = "none-no-monetary-conversion"
    /\ PolicyTable[1].pricing_scope = "none-account-region-tier-applicability-unestablished"
    /\ PolicyTable[2].check = CheckDup
    /\ PolicyTable[2].threshold = ThresholdDup
    /\ PolicyTable[2].lookback_days = PlanLookbackDays
    /\ PolicyTable[2].eligible_kind = "aws-backup-plan"
    /\ PolicyTable[2].source = "AWS Backup ListBackupPlans/GetBackupPlan"
    /\ PolicyTable[2].account_region_scope = "per AWS account and AWS Backup region; only completely collected plans and rules in scope"
     /\ PolicyTable[2].evidence_unit = "identical vault, resource-selector, frequency, expression, and retention tuples per plan across distinct rule IDs"
     /\ PolicyTable[2].signal = "complete plan pages and GetBackupPlan rules/selections; count exact matching vault, selector, frequency, expression, and retention tuples across distinct rule IDs"
    /\ PolicyTable[2].excludes = <<"incomplete-pagination", "missing-UTC-window", "missing-schedule", "missing-protection", "legal-hold", "vault-lock", "retained-policy">>
    /\ PolicyTable[2].remediation = "owner-review-duplicate-schedules"
    /\ PolicyTable[2].threshold = 2
    /\ PolicyTable[2].lookback_days = 30
    /\ PolicyTable[2].lookback_days = PlanLookbackDays
    /\ PolicyTable[2].economic_limit = "configuration-hygiene-only; no billed quantity"
    /\ PolicyTable[2].pricing_authority = "none-established"
    /\ PolicyTable[2].pricing_source = "none-schedule-count-is-not-billed-usage"
    /\ PolicyTable[2].pricing_effective_date = "not-applicable-no-offer-selected"
    /\ PolicyTable[2].pricing_unit = "none-no-billed-quantity"
    /\ PolicyTable[2].pricing_currency = "none-no-monetary-conversion"
    /\ PolicyTable[2].pricing_scope = "none-no-billed-backup-usage-scope"
Remedy(input) ==
    CASE Classify(input) = "waste" /\ input.check = CheckAmi -> "owner-review-stale-ami-chain"
    [] Classify(input) = "waste" -> "owner-review-duplicate-schedules"
    [] OTHER -> "none"

Result(input) ==
    [classification |-> Classify(input),
     effect |-> Effect(input),
     savings |-> Savings(input),
     remedy |-> Remedy(input),
     input |-> input]

PackConflict(left, right) ==
    left.check = right.check /\ left.subject_id = right.subject_id /\ left # right

ConflictResult(input) ==
     [check |-> input.check,
     subject_id |-> input.subject_id,
     classification |-> "not-assessed",
     effect |-> "NoEconomicClaim(NoVerifiedOpportunity)",
     savings |-> 0,
     remedy |-> "none"]


PackAdd(pack, input) ==
    LET matching == {i \in 1..Len(pack) :
        pack[i].input.check = input.check
            /\ pack[i].input.subject_id = input.subject_id}
    IN IF matching = {}
       THEN Append(pack, [input |-> input, result |-> Result(input), conflicting |-> FALSE])
       ELSE LET index == CHOOSE i \in matching : TRUE
            IN IF pack[index].conflicting \/ pack[index].input = input
               THEN pack
               ELSE [pack EXCEPT
                   ![index].result = ConflictResult(input),
                   ![index].conflicting = TRUE]


PackResults(pack) == [i \in 1..Len(pack) |-> pack[i].result]

PublishedRemedies(results) ==
    SelectSeq(
        [i \in 1..Len(results) |-> results[i].remedy],
        LAMBDA remedy: remedy # "none")

ConflictResolutionOrderIndependent(left, right) ==
    PackResults(PackAdd(PackAdd(<<>>, left), right))
        = PackResults(PackAdd(PackAdd(<<>>, right), left))

ConflictingPackEvidenceIsNotAssessed ==
    /\ ConflictResolutionOrderIndependent(AmiP, AmiConflict)
    /\ ConflictResolutionOrderIndependent(AmiConflict, AmiP)
    /\ ConflictResolutionOrderIndependent(DupP, DupConflict)
    /\ ConflictResolutionOrderIndependent(DupConflict, DupP)
    /\ PackConflict(AmiP, AmiConflict)
    /\ PackConflict(AmiConflict, AmiP)
    /\ PackConflict(DupP, DupConflict)
    /\ PackConflict(DupConflict, DupP)
    /\ Classify(AmiP) = "waste"
    /\ Classify(DupP) = "waste"
    /\ Classify(AmiConflict) = "not-assessed"
    /\ Classify(DupConflict) = "not-assessed"
    /\ Savings(AmiConflict) = 0
    /\ Savings(DupConflict) = 0
    /\ Effect(AmiConflict) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Effect(DupConflict) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Remedy(AmiConflict) = "none"
    /\ Remedy(DupConflict) = "none"

NoResult == Result(AmiNoDay)

AssessmentPriceComponent == "none-no-proven-billable-quantity-or-applicable-offer"
PriceComponentPolicyBound ==
    /\ AssessmentPriceComponent = "none-no-proven-billable-quantity-or-applicable-offer"
    /\ PolicyTable[1].pricing_authority = "none-established"
    /\ PolicyTable[1].pricing_effective_date = "not-applicable-no-offer-selected"
    /\ PolicyTable[1].pricing_currency = "none-no-monetary-conversion"
    /\ PolicyTable[1].pricing_scope = "none-account-region-tier-applicability-unestablished"
    /\ PolicyTable[2].pricing_authority = "none-established"
    /\ PolicyTable[2].pricing_effective_date = "not-applicable-no-offer-selected"
    /\ PolicyTable[2].pricing_currency = "none-no-monetary-conversion"
    /\ PolicyTable[2].pricing_scope = "none-no-billed-backup-usage-scope"

Calls ==
    CASE Scenario = "happy" -> <<AmiP, AmiConflict, DupP>>
      [] Scenario = "failure" -> <<AmiP, AmiNoDayAfterAccepted, DupP, DupNoCountAfterAccepted>>
      [] Scenario = "edge" -> <<DupP, DupConflict, AmiAt90>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs} \cup {ConflictResult(i) : i \in AllInputs}
PackEntryDomain ==
    {[input |-> input, result |-> Result(input), conflicting |-> FALSE] : input \in AllInputs}
        \cup {[input |-> input, result |-> ConflictResult(input), conflicting |-> TRUE] : input \in AllInputs}

VARIABLES phase, call, public_result, consumer_pack, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_pack, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_pack = <<>>
    /\ consumer_result = <<>>
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           result == Result(input)
           next_pack == PackAdd(consumer_pack, input)
           next_results == PackResults(next_pack)
       IN /\ public_result' = result
          /\ consumer_pack' = next_pack
          /\ consumer_result' = next_results
          /\ history' = Append(history, result)
          /\ publication' = PublishedRemedies(next_results)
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

DeployedExamplesHaveMatchingIdsAndEvidence ==
    /\ CheckAmi = "backup.stale_ami_backing_chain"
    /\ CheckDup = "backup.duplicate_policy_schedules"
    /\ AmiP.check = CheckAmi
    /\ AmiP.kind = "ami"
    /\ AmiP.subject_id = "ami-T1"
    /\ AmiP.chain_complete = "observed-true"
    /\ AmiP.day = End - ThresholdAmi
    /\ AmiClassify(AmiP) = "waste"
    /\ Classify(AmiP) = "waste"
    /\ Effect(AmiP) = "NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)"
    /\ Savings(AmiP) = 0
    /\ Result(AmiP).input = AmiP
    /\ DupP.check = CheckDup
    /\ DupP.kind = "plan"
    /\ DupP.subject_id = "plan-T1"
    /\ DupP.entries = "observed-true"
    /\ DupP.schedules = "observed-true"
    /\ DupP.sched = "observed-true"
    /\ DupP.count = ThresholdDup
    /\ DupClassify(DupP) = "waste"
    /\ Classify(DupP) = "waste"
    /\ Effect(DupP) = "NoEconomicClaim(NoBilledQuantityForScheduleCount)"
    /\ Savings(DupP) = 0
    /\ Result(DupP).input = DupP

PolicyTableAndSubjectKinds ==
    /\ PolicyIdsDistinct
    /\ PolicyTableExact
    /\ PriceComponentPolicyBound
    /\ \A input \in AllInputs :
        (input.check = CheckAmi => input.kind = "ami")
        /\ (input.check = CheckDup => input.kind = "plan")

TypeOK ==
    /\ Scenario \in Scenarios
    /\ PolicyTableAndSubjectKinds
    /\ DeployedExamplesHaveMatchingIdsAndEvidence
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_pack \in Seq(PackEntryDomain)
    /\ consumer_result \in Seq(ResultDomain)
    /\ consumer_result = PackResults(consumer_pack)
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<r>> : r \in Remedies} \cup {<<>>}

EvidenceTypes ==
    \A input \in AllInputs :
        /\ (input.check = CheckDup => input.kind = "plan")
        /\ input.check \in Checks
        /\ input.kind \in {"ami", "plan"}
        /\ input.subject_id \in {"ami-T1", "ami-T2", "ami-T3", "ami-T4", "ami-T5",
                                  "ami-T6", "ami-T7", "ami-T8", "ami-T9", "ami-T10", "ami-T11", "ami-T12", "ami-T13", "ami-T14",
                                  "ami-T15", "ami-T16", "ami-T17", "ami-T18", "ami-T19",
                                  "plan-T1", "plan-T2", "plan-T3", "plan-T4", "plan-T5",
                                  "plan-T6", "plan-T7", "plan-T8", "plan-T9", "plan-T10", "plan-T11", "plan-T12", "plan-T13", "plan-T14", "plan-T15", "plan-T16", "plan-T17", "plan-T18", "plan-T19"}
        /\ input.prot \in ProtectStates
        /\ input.chain_complete \in {"observed-true", "observed-false", FlagMissing}
        /\ input.chain_nonempty \in {"observed-true", "observed-false", FlagMissing}
        /\ input.entries \in {"observed-true", "observed-false", FlagMissing}
        /\ input.schedules \in {"observed-true", "observed-false", FlagMissing}
        /\ input.sched \in {"observed-true", "observed-false", FlagMissing}
        /\ input.day \in {DayMissing, DefaultWindowStart, End - ThresholdAmi - 1,
                           End - ThresholdAmi, End - ThresholdAmi + 1, End, End + 1}
        /\ input.ami_creation_day \in {DayMissing, DefaultWindowStart, End - ThresholdAmi - 1,
                           End - ThresholdAmi, End - ThresholdAmi + 1, End, End + 1}
        /\ input.live_reference \in {ObservedTrue, ObservedFalse, FlagMissing}
        /\ input.start \in {StartMissing, DefaultWindowStart, End - ThresholdAmi, End - ThresholdAmi + 1, End - ThresholdAmi + 2, End - ThresholdAmi - 1, End - PlanLookbackDays, End - PlanLookbackDays + 1}
        /\ (input.check = CheckAmi => (input.end - input.start >= ThresholdAmi \/ input.start = StartMissing \/ input.end = EndMissing \/ input.subject_id = "ami-T9"))
        /\ (input.check = CheckDup => (input.end - input.start >= PlanLookbackDays \/ input.start = StartMissing \/ input.end = EndMissing \/ input.subject_id = "plan-T10"))

        /\ input.end \in {EndMissing, End}
        /\ input.count \in {CountMissing, CountInvalid, 1, 2, 3}

AmiShortLookback ==
    AmiClassify(AmiInWindow) = "not-assessed-deps"

AmiThresholdEitherSide ==
    /\ (\A input \in AllInputs :
        input.check = CheckAmi /\ AmiEligible(input) /\ input.end - input.start >= ThresholdAmi
        /\ input.chain_complete = "observed-true" /\ input.chain_nonempty = "observed-true"
        /\ input.day # DayMissing /\ input.day <= input.end /\ AmiAgeValid(input)
        /\ input.ami_creation_day # DayMissing /\ input.ami_creation_day <= input.end
        /\ input.end - input.ami_creation_day >= ThresholdAmi /\ input.live_reference = ObservedFalse
        /\ input.prot = "unprotected" =>
            (            (AmiClassify(input) = "waste" <=> AmiAge(input) >= ThresholdAmi)
             /\ (AmiClassify(input) = "below-threshold" <=> AmiAge(input) < ThresholdAmi)))
    /\ AmiAge(AmiP) = ThresholdAmi
    /\ AmiAge(AmiAt90) = ThresholdAmi - 1
    /\ AmiClassify(AmiP) = "waste"
    /\ AmiClassify(AmiAt90) = "below-threshold"
    /\ AmiClassify(AmiFreshCreation) = "below-threshold"
    /\ AmiClassify(AmiLiveReference) = "live-reference"
    /\ AmiClassify(AmiNoCreationDate) = "not-assessed"
    /\ AmiClassify(AmiNoReferenceClosure) = "not-assessed"
    /\ AmiClassify(AmiInWindow) = "not-assessed-deps"
    /\ AmiShortLookback

DupThresholdEitherSide ==
    /\ (\A input \in AllInputs :
        input.check = CheckDup /\ DupEligible(input) /\ input.start <= input.end
        /\ input.end - input.start >= PlanLookbackDays
        /\ input.entries = "observed-true" /\ input.schedules = "observed-true"
        /\ input.sched = "observed-true" /\ input.count >= 1
        /\ input.prot = "unprotected" =>
            ((DupClassify(input) = "waste" <=> input.count >= ThresholdDup)
             /\ (DupClassify(input) = "unique-schedule" <=> input.count < ThresholdDup)))
    /\ DupClassify(DupDistinct) = "schedule-not-duplicated"
    /\ Classify(DupDistinct) = "schedule-not-duplicated"
    /\ Savings(DupDistinct) = 0
    /\ Effect(DupDistinct) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Remedy(DupDistinct) = "none"
    /\ DupClassify(DupP) = "waste"
    /\ DupClassify(DupAt1) = "unique-schedule"
    /\ DupClassify(DupNoSched) = "schedule-not-duplicated"

ProtectionExcludesGuidance ==
    AmiClassify(AmiProtected) = "exclusion-protected"
    /\ Remedy(AmiProtected) = "none"
    /\ Effect(AmiProtected) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ DupClassify(DupProtected) = "exclusion-protected"
    /\ Remedy(DupProtected) = "none"
    /\ \A input \in AllInputs :
         input.prot \in {"legal-hold", "vault-lock", "retained-policy"}
             /\ AmiEligible(input) /\ input.chain_complete = "observed-true" /\ input.chain_nonempty = "observed-true"
             /\ input.day <= input.end /\ AmiAgeValid(input)
             => AmiClassify(input) = "exclusion-protected"

MissingEvidenceIsNotAssessed ==
    /\ AmiClassify(AmiNoStart) = "not-assessed"
    /\ AmiClassify(AmiNoDay) = "not-assessed"
    /\ AmiClassify(AmiNoCreationDate) = "not-assessed"
    /\ AmiClassify(AmiNoReferenceClosure) = "not-assessed"
    /\ AmiClassify(AmiEmpty) = "not-assessed"
    /\ AmiClassify(AmiNoEnd) = "not-assessed"
    /\ AmiClassify(AmiNoProt) = "not-assessed"
    /\ AmiClassify(AmiPartialChain) = "not-assessed-deps"
    /\ AmiClassify(AmiMissingChain) = "not-assessed"
    /\ AmiClassify(AmiMissingNonempty) = "not-assessed"
    /\ DupClassify(DupNoCount) = "not-assessed"
    /\ DupClassify(DupMissingEntries) = "not-assessed"
    /\ DupClassify(DupMissingSchedules) = "not-assessed"
    /\ DupClassify(DupMissingPair) = "not-assessed"
    /\ AmiClassify(AmiNoChainComplete) = "not-assessed"
    /\ AmiClassify(AmiNoChainEntries) = "not-assessed"
    /\ AmiClassify(AmiNoSnapshot) = "not-assessed"
    /\ DupClassify(DupNoPlanEnd) = "not-assessed"
    /\ DupClassify(DupNoPlanEntries) = "not-assessed"
    /\ DupClassify(DupNoScheduleSet) = "not-assessed"
    /\ DupClassify(DupNoSched) = "schedule-not-duplicated"
    /\ DupClassify(DupNoStart) = "not-assessed"
    /\ DupClassify(DupShort) = "not-assessed-deps"
    /\ Savings(DupNoCount) = 0
    /\ Effect(DupNoCount) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Savings(DupNoStart) = 0
    /\ Effect(DupNoStart) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Savings(DupShort) = 0
    /\ Effect(DupShort) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Effect(DupNoSched) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Savings(DupNoSched) = 0
    /\ DupClassify(DupPartialEntries) = "not-assessed-deps"
    /\ DupClassify(DupPartialSchedules) = "not-assessed-deps"
    /\ \A input \in AllInputs :
         Classify(input) \in {"not-assessed", "not-assessed-deps", "invalid-observation"} =>
             (Effect(input) = "NoEconomicClaim(NoVerifiedOpportunity)" /\ Savings(input) = 0
              /\ Remedy(input) = "none")

InvalidObservationIsNotAssessed ==
    AmiClassify(AmiAtLookback) = "waste"
    /\ AmiClassify(AmiAfterWindow) = "invalid-observation"
    /\ DupClassify(DupZeroCount) = "invalid-observation"
    /\ \A input \in AllInputs :
        Classify(input) = "invalid-observation" =>
            (Effect(input) = "NoEconomicClaim(NoVerifiedOpportunity)" /\ Savings(input) = 0)

HygieneHasNoSavings ==
    \A input \in AllInputs :
        (Classify(input) = "waste" => Savings(input) = 0
            /\ Effect(input) \in {"NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)", "NoEconomicClaim(NoBilledQuantityForScheduleCount)"})
    /\ Effect(AmiP) = "NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)"
    /\ Effect(DupP) = "NoEconomicClaim(NoBilledQuantityForScheduleCount)"
    /\ \A inp \in AllInputs : Effect(inp) \in Effects

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) \in {"not-assessed", "not-assessed-deps", "invalid-observation"}
            => Savings(input) = 0 /\ Effect(input) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Savings(AmiNoChainComplete) = 0
    /\ Savings(AmiNoChainEntries) = 0
    /\ Savings(AmiNoSnapshot) = 0
    /\ Savings(DupNoPlanEnd) = 0
    /\ Savings(DupNoPlanEntries) = 0
    /\ Savings(DupNoScheduleSet) = 0
    /\ Savings(DupMissingPair) = 0
    /\ Effect(DupMissingPair) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Savings(AmiMissingChain) = 0
    /\ Effect(AmiMissingChain) = "NoEconomicClaim(NoVerifiedOpportunity)"

IsolatesCheck ==
    /\ (\A input \in AllInputs :
        (AmiClassify(input) = "waste" <=>
            (input.check = CheckAmi /\ input.chain_complete = "observed-true"
             /\ input.prot = "unprotected"
             /\ input.start # StartMissing /\ input.end # EndMissing
             /\ input.start <= input.end /\ input.end - input.start >= ThresholdAmi
             /\ input.chain_nonempty = "observed-true"
             /\ input.day # DayMissing
             /\ input.day <= input.end
             /\ AmiAgeValid(input)
             /\ AmiAge(input) >= ThresholdAmi
             /\ input.ami_creation_day # DayMissing
             /\ input.ami_creation_day <= input.end
             /\ input.end - input.ami_creation_day >= ThresholdAmi
             /\ input.live_reference = ObservedFalse)))
    /\ (\A input \in AllInputs :
        (DupClassify(input) = "waste" <=>
            (input.check = CheckDup /\ input.start # StartMissing /\ input.end # EndMissing
             /\ input.start <= input.end /\ input.end - input.start >= PlanLookbackDays
             /\ input.entries = "observed-true" /\ input.schedules = "observed-true" /\ input.sched = "observed-true"
             /\ input.count >= ThresholdDup /\ input.prot = "unprotected")))
    /\ (\A input \in AllInputs :
        (DupClassify(input) = "schedule-not-duplicated" <=>
            (input.check = CheckDup /\ input.start # StartMissing /\ input.end # EndMissing
             /\ input.start <= input.end /\ input.end - input.start >= PlanLookbackDays
             /\ input.entries = "observed-true" /\ input.schedules = "observed-true" /\ input.sched = "observed-false")))
    /\ AmiEmpty.chain_nonempty = "observed-false"
    /\ AmiEmpty.chain_complete = "observed-true"
    /\ Classify(AmiEmpty) = "not-assessed"
    /\ Classify(AmiEmptyMissingCompleteness) = "not-assessed"
    /\ Classify(AmiEmptyPartialCompleteness) = "not-assessed-deps"
    /\ Savings(AmiEmptyMissingCompleteness) = 0
    /\ Savings(AmiEmptyPartialCompleteness) = 0
    /\ Effect(AmiEmptyMissingCompleteness) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Effect(AmiEmptyPartialCompleteness) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Remedy(AmiEmptyMissingCompleteness) = "none"
    /\ Remedy(AmiEmptyPartialCompleteness) = "none"
    /\ DupClassify(DupShort) = "not-assessed-deps"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = PackResults(consumer_pack)
    /\ Len(consumer_pack) = Cardinality({<<consumer_pack[i].input.check, consumer_pack[i].input.subject_id>> : i \in 1..Len(consumer_pack)})
    /\ \A i \in 1..Len(consumer_pack) :
        consumer_pack[i].conflicting =>
            consumer_pack[i].result = ConflictResult(consumer_pack[i].input)
                /\ consumer_pack[i].result.classification = "not-assessed"
                /\ consumer_pack[i].result.effect = "NoEconomicClaim(NoVerifiedOpportunity)"
                /\ consumer_pack[i].result.savings = 0
                /\ consumer_pack[i].result.remedy = "none"
    /\ (Scenario = "happy" /\ call >= 3 =>
        \E i \in 1..Len(consumer_pack) :
            consumer_pack[i].input.subject_id = AmiP.subject_id
                /\ consumer_pack[i].conflicting
                /\ consumer_pack[i].result = ConflictResult(AmiConflict)
                /\ consumer_pack[i].result.effect = "NoEconomicClaim(NoVerifiedOpportunity)"
                /\ consumer_pack[i].result.savings = 0
                /\ consumer_pack[i].result.remedy = "none")
    /\ (Scenario = "failure" /\ call >= 3 =>
        \E i \in 1..Len(consumer_pack) :
            consumer_pack[i].input.check = CheckAmi
                /\ consumer_pack[i].input.subject_id = AmiP.subject_id
                /\ consumer_pack[i].conflicting
                /\ consumer_pack[i].result = ConflictResult(AmiNoDayAfterAccepted))
    /\ (Scenario = "failure" /\ phase = "done" =>
        \E i \in 1..Len(consumer_pack) :
            consumer_pack[i].input.check = CheckDup
                /\ consumer_pack[i].input.subject_id = DupP.subject_id
                /\ consumer_pack[i].conflicting
                /\ consumer_pack[i].result = ConflictResult(DupNoCountAfterAccepted))
    /\ (Scenario = "edge" /\ call >= 3 =>
        \E i \in 1..Len(consumer_pack) :
            consumer_pack[i].input.subject_id = DupP.subject_id
                /\ consumer_pack[i].conflicting
                /\ consumer_pack[i].result = ConflictResult(DupConflict))

NoUnverifiedPublication ==
    /\ publication = PublishedRemedies(consumer_result)
    /\ (\A i \in 1..Len(consumer_result) :
        consumer_result[i].classification = "waste" => consumer_result[i].savings = 0)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

RequiredEvidenceFailClosed ==
    /\ \A input \in AllInputs :
        Classify(input) = "schedule-not-duplicated"
            => Savings(input) = 0 /\ Effect(input) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ \A input \in AllInputs :
        Classify(input) \in {"not-assessed", "not-assessed-deps", "invalid-observation"}
            => Savings(input) = 0 /\ Effect(input) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Classify(DupDistinct) = "schedule-not-duplicated"
    /\ Savings(DupDistinct) = 0
    /\ Effect(DupDistinct) = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ Remedy(DupDistinct) = "none"

DuplicateIsolation ==
    /\ Len(consumer_pack) = Cardinality({<<consumer_pack[i].input.check, consumer_pack[i].input.subject_id>> : i \in 1..Len(consumer_pack)})
    /\ (Scenario = "happy" /\ call >= 3 =>
        \E i \in 1..Len(consumer_pack) :
            consumer_pack[i].input.subject_id = AmiP.subject_id
                /\ consumer_pack[i].conflicting
                /\ consumer_pack[i].result.classification = "not-assessed"
                /\ consumer_pack[i].result.effect = "NoEconomicClaim(NoVerifiedOpportunity)"
                /\ consumer_pack[i].result.savings = 0
                /\ consumer_pack[i].result.remedy = "none")

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(AmiP)
    /\ history[2] = Result(AmiConflict)
    /\ history[2].classification = "not-assessed"
    /\ history[2].effect = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ history[2].savings = 0
    /\ history[2].remedy = "none"
    /\ history[3] = Result(DupP)
    /\ history[1].classification = "waste"
    /\ history[1].remedy = "owner-review-stale-ami-chain"
    /\ history[3].classification = "waste"
    /\ history[3].remedy = "owner-review-duplicate-schedules"
    /\ history[1].effect = "NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)"
    /\ history[1].savings = 0
    /\ history[3].effect = "NoEconomicClaim(NoBilledQuantityForScheduleCount)"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result[1] = ConflictResult(AmiP)
    /\ consumer_result[2] = Result(DupP)
    /\ \E i \in 1..Len(consumer_pack) :
        consumer_pack[i].input.subject_id = DupP.subject_id
            /\ consumer_pack[i].result.classification = "waste"
            /\ consumer_pack[i].result.remedy = "owner-review-duplicate-schedules"
    /\ \E i \in 1..Len(consumer_pack) :
        consumer_pack[i].input.subject_id = AmiP.subject_id
            /\ consumer_pack[i].result.classification = "not-assessed"
            /\ consumer_pack[i].result.remedy = "none"
    /\ publication = <<"owner-review-duplicate-schedules">>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(AmiP)
    /\ history[2] = Result(AmiNoDayAfterAccepted)
    /\ history[2].input.check = history[1].input.check
    /\ history[2].input.subject_id = history[1].input.subject_id
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].remedy = "none"
    /\ history[3] = Result(DupP)
    /\ history[3].classification = "waste"
    /\ history[4] = Result(DupNoCountAfterAccepted)
    /\ history[4].input.check = history[3].input.check
    /\ history[4].input.subject_id = history[3].input.subject_id
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[4].remedy = "none"
    /\ Len(consumer_pack) = 2
    /\ Len(consumer_result) = 2
    /\ consumer_pack[1].input.check = CheckAmi
    /\ consumer_pack[1].input.subject_id = AmiP.subject_id
    /\ consumer_result[1] = ConflictResult(AmiNoDayAfterAccepted)
    /\ consumer_result[2] = ConflictResult(DupNoCountAfterAccepted)
    /\ consumer_pack[1].input.check = history[1].input.check
    /\ consumer_pack[1].input.subject_id = history[1].input.subject_id
    /\ consumer_pack[1].conflicting
    /\ consumer_pack[1].result.classification = "not-assessed"
    /\ consumer_pack[1].result.effect = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ consumer_pack[1].result.savings = 0
    /\ consumer_pack[1].result.remedy = "none"
    /\ consumer_pack[2].input.check = history[3].input.check
    /\ consumer_pack[2].input.subject_id = history[3].input.subject_id
    /\ consumer_pack[2].conflicting
    /\ consumer_pack[2].result.classification = "not-assessed"
    /\ consumer_pack[2].result.effect = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ consumer_pack[2].result.savings = 0
    /\ consumer_pack[2].result.remedy = "none"
    /\ publication = <<>>
    /\ history[1].classification = "waste"
    /\ history[1].effect = "NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)"
    /\ history[1].savings = 0
    /\ history[3].effect = "NoEconomicClaim(NoBilledQuantityForScheduleCount)"
    /\ history[3].savings = 0
    /\ public_result = history[4]
    /\ \E i \in 1..Len(consumer_pack) :
        consumer_pack[i].input.subject_id = AmiP.subject_id
            /\ consumer_pack[i].result.classification = "not-assessed"
            /\ consumer_pack[i].result.remedy = "none"
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ consumer_result[1] = ConflictResult(DupP)
    /\ consumer_result[2] = Result(AmiAt90)
    /\ history[1] = Result(DupP)
    /\ history[1].classification = "waste"
    /\ history[2] = Result(DupConflict)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].remedy = "none"
    /\ history[3] = Result(AmiAt90)
    /\ history[3].classification = "below-threshold"
    /\ history[3].savings = 0
    /\ DupClassify(DupAt1) = "unique-schedule"
    /\ DupAt1.sched = "observed-true"
    /\ history[3].effect = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ AmiAge(AmiAt90) = ThresholdAmi - 1
    /\ AmiAge(AmiP) = ThresholdAmi
    /\ public_result = history[3]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

============================================================================
