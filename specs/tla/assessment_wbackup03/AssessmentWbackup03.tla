---- MODULE AssessmentWbackup03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbackup03"
CheckAmi == "backup.stale_ami_backing_chain"
CheckDup == "backup.duplicate_policy_schedules"

ThresholdAmi == 90
ThresholdDup == 2
AgeMax == 20000
DefaultWindowStart == 19316

DayMissing == -1
StartMissing == -2
EndMissing == -1
FlagMissing == -1

AmiNoChainComplete == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, FlagMissing, TRUE, "unprotected", "ami-T12")
AmiConflict == [AmiP EXCEPT !.end = EndMissing]
DupConflict == [DupP EXCEPT !.count = CountMissing]
AmiNoChainEntries == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, TRUE, FlagMissing, "unprotected", "ami-T13")
AmiNoSnapshot == AmiInput(DayMissing, DefaultWindowStart, End, TRUE, TRUE, "unprotected", "ami-T14")
DupNoPlanEnd == DupInput(End - PlanLookbackDays, EndMissing, TRUE, TRUE, TRUE, 2, "unprotected", "plan-T15")
DupNoPlanEntries == DupInput(End - PlanLookbackDays, End, FlagMissing, TRUE, TRUE, 2, "unprotected", "plan-T16")
DupNoScheduleSet == DupInput(End - PlanLookbackDays, End, TRUE, FlagMissing, TRUE, 2, "unprotected", "plan-T17")
CountMissing == -1
CountInvalid == 0
ProtMissing == "missing"
PlanLookbackDays == 30

AmiIds == {CheckAmi}
DupIds == {CheckDup}
Checks == AmiIds \union DupIds

ProtectStates == {"unprotected", "legal-hold", "vault-lock", "retained-policy", ProtMissing}
Classifications == {"waste", "below-threshold", "exclusion-protected", "unique-schedule",
                     "schedule-not-duplicated", "not-assessed", "not-assessed-deps", "invalid-observation"}
Effects == {"NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)", "NoEconomicClaim(NoBilledQuantityForScheduleCount)", "NoEconomicClaim(NoVerifiedOpportunity)"}
Remedies == {"owner-review-stale-ami-chain", "owner-review-duplicate-schedules", "none"}

AmiInput(day, start, end, complete, nonempty, prot, id) ==
    [check |-> CheckAmi, kind |-> "ami", subject_id |-> id,
     day |-> day, start |-> start, end |-> end, chain_complete |-> complete, chain_nonempty |-> nonempty,
     entries |-> FlagMissing, schedules |-> FlagMissing, sched |-> FlagMissing,
     count |-> CountMissing, prot |-> prot]

DupInput(start, end, entries, schedules, sched, count, prot, id) ==
    [check |-> CheckDup, kind |-> "plan", subject_id |-> id,
     day |-> DayMissing, start |-> start, end |-> end, chain_complete |-> FALSE, chain_nonempty |-> FALSE,
     entries |-> entries, schedules |-> schedules, sched |-> sched,
     count |-> count, prot |-> prot]

End == 20000
AmiP == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, TRUE, TRUE, "unprotected", "ami-T1")
AmiAt89 == AmiInput(End - ThresholdAmi + 1, DefaultWindowStart, End, TRUE, TRUE, "unprotected", "ami-T2")
AmiEmpty == AmiInput(DayMissing, DefaultWindowStart, End, TRUE, FALSE, "unprotected", "ami-T3")
AmiEmptyMissingCompleteness == AmiInput(DayMissing, DefaultWindowStart, End, FlagMissing, FALSE, "unprotected", "ami-T18")
AmiEmptyPartialCompleteness == AmiInput(DayMissing, DefaultWindowStart, End, FALSE, FALSE, "unprotected", "ami-T19")
AmiProtected == AmiInput(End - ThresholdAmi - 1, DefaultWindowStart, End, TRUE, TRUE, "legal-hold", "ami-T4")
AmiNoDay == AmiInput(DayMissing, DefaultWindowStart, End, TRUE, TRUE, "unprotected", "ami-T5")
AmiNoEnd == AmiInput(End - ThresholdAmi, DefaultWindowStart, EndMissing, TRUE, TRUE, "unprotected", "ami-T6")
AmiNoProt == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, TRUE, TRUE, ProtMissing, "ami-T7")
AmiPartialChain == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, FALSE, TRUE, "unprotected", "ami-T8")
AmiMissingChain == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, FlagMissing, TRUE, "unprotected", "ami-T12")
AmiMissingNonempty == AmiInput(End - ThresholdAmi, DefaultWindowStart, End, TRUE, FlagMissing, "unprotected", "ami-T13")
AmiInWindow == AmiInput(End - ThresholdAmi + 1, End - ThresholdAmi + 2, End, TRUE, TRUE, "unprotected", "ami-T9")
AmiAtLookback == AmiInput(End - ThresholdAmi, End - ThresholdAmi, End, TRUE, TRUE, "unprotected", "ami-T10")
AmiNoStart == [AmiP EXCEPT !.start = StartMissing]
AmiAfterWindow == AmiInput(End + 1, DefaultWindowStart, End, TRUE, TRUE, "unprotected", "ami-T11")
DupP == DupInput(End - PlanLookbackDays, End, TRUE, TRUE, TRUE, 2, "unprotected", "plan-T1")
DupAt1 == DupInput(End - PlanLookbackDays, End, TRUE, TRUE, TRUE, 1, "unprotected", "plan-T2")
DupDistinct == DupInput(End - PlanLookbackDays, End, TRUE, TRUE, FALSE, 2, "unprotected", "plan-T11")
DupProtected == DupInput(End - PlanLookbackDays, End, TRUE, TRUE, TRUE, 3, "vault-lock", "plan-T3")
DupNoCount == DupInput(End - PlanLookbackDays, End, TRUE, TRUE, TRUE, CountMissing, "unprotected", "plan-T4")
DupZeroCount == DupInput(End - PlanLookbackDays, End, TRUE, TRUE, TRUE, CountInvalid, "unprotected", "plan-T5")
DupNoSched == DupInput(End - PlanLookbackDays, End, TRUE, TRUE, FALSE, 2, "unprotected", "plan-T6")
DupPartialEntries == DupInput(End - PlanLookbackDays, End, FALSE, TRUE, TRUE, 2, "unprotected", "plan-T7")
DupPartialSchedules == DupInput(End - PlanLookbackDays, End, TRUE, FALSE, TRUE, 2, "unprotected", "plan-T8")
DupMissingEntries == DupInput(End - PlanLookbackDays, End, FlagMissing, TRUE, TRUE, 2, "unprotected", "plan-T12")
DupMissingSchedules == DupInput(End - PlanLookbackDays, End, TRUE, FlagMissing, TRUE, 2, "unprotected", "plan-T13")
DupMissingPair == DupInput(End - PlanLookbackDays, End, TRUE, TRUE, FlagMissing, 2, "unprotected", "plan-T14")
DupNoEnd == [DupP EXCEPT !.end = EndMissing]
DupNoStart == [DupP EXCEPT !.start = StartMissing]
DupShort == DupInput(End - PlanLookbackDays + 1, End, TRUE, TRUE, TRUE, 2, "unprotected", "plan-T10")

AllInputs == {AmiP, AmiAt89, AmiEmpty, AmiProtected, AmiNoDay, AmiNoEnd, AmiNoProt,
              AmiConflict, DupConflict,
              AmiPartialChain, AmiMissingChain, AmiMissingNonempty, AmiEmptyMissingCompleteness,
              AmiEmptyPartialCompleteness, AmiInWindow, AmiAtLookback, AmiAfterWindow, AmiNoStart,
              AmiNoChainComplete, AmiNoChainEntries, AmiNoSnapshot,
              DupP, DupAt1, DupProtected, DupNoCount, DupZeroCount, DupNoSched,
              DupPartialEntries, DupPartialSchedules, DupMissingEntries, DupMissingSchedules, DupMissingPair,
              DupNoEnd, DupNoStart, DupShort, DupDistinct, DupNoPlanEnd, DupNoPlanEntries, DupNoScheduleSet}

AmiAge(input) ==
    IF input.end = EndMissing
    THEN DayMissing
    ELSE IF input.day = DayMissing
         THEN input.end - input.start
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
    /\ input.entries # FlagMissing
    /\ input.schedules # FlagMissing
    /\ input.sched # FlagMissing

AmiClassify(input) ==
    IF input.end = EndMissing \/ input.start = StartMissing
    THEN "not-assessed"
    ELSE IF input.start > input.end
         THEN "invalid-observation"
         ELSE IF input.end - input.start < ThresholdAmi
              THEN "not-assessed-deps"
              ELSE IF input.chain_complete = FlagMissing \/ input.chain_nonempty = FlagMissing
                   THEN "not-assessed"
              ELSE IF input.chain_complete = FALSE
                   THEN "not-assessed-deps"
                   ELSE IF input.chain_nonempty = FALSE
                        THEN IF input.chain_complete # TRUE
                             THEN "not-assessed"
                             ELSE IF input.prot # "unprotected"
                                  THEN IF input.prot = ProtMissing
                                       THEN "not-assessed"
                                       ELSE "exclusion-protected"
                                  ELSE "waste"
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
                                                      THEN "waste"
                                                      ELSE "below-threshold"


DupClassify(input) ==
    IF ~DupEligible(input)
    THEN "not-assessed"
    ELSE IF input.start > input.end
         THEN "invalid-observation"
         ELSE IF input.end - input.start < PlanLookbackDays
              THEN "not-assessed-deps"
              ELSE IF input.entries = FALSE
                   THEN "not-assessed-deps"
                   ELSE IF input.schedules = FALSE
                        THEN "not-assessed-deps"
                        ELSE IF input.sched = FALSE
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
     source |-> "EC2 DescribeImages/DescribeSnapshots",
     account_region_scope |-> "per AWS account and EC2 region; AMI and every referenced EBS snapshot share the collected scope",
     evidence_unit |-> "elapsed UTC days; AMI ID to EBS snapshot ID identity chain",
     signal |-> "complete AMI-to-EBS backing chain and newest backing snapshot StartTime age; classify at or above the strict UTC age threshold",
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
     evidence_unit |-> "identical frequency-and-expression rule pairs per plan, counted across distinct entries",
     signal |-> "complete ListBackupPlans pages and GetBackupPlan rule schedules; exact same frequency/expression pair count across plan entries",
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
    /\ PolicyTable[1].source = "EC2 DescribeImages/DescribeSnapshots"
    /\ PolicyTable[1].account_region_scope = "per AWS account and EC2 region; AMI and every referenced EBS snapshot share the collected scope"
    /\ PolicyTable[1].evidence_unit = "elapsed UTC days; AMI ID to EBS snapshot ID identity chain"
    /\ PolicyTable[1].signal = "complete AMI-to-EBS backing chain and newest backing snapshot StartTime age; classify at or above the strict UTC age threshold"
    /\ PolicyTable[1].excludes = <<"incomplete-chain", "missing-protection", "legal-hold", "vault-lock", "retained-policy">>
    /\ PolicyTable[1].remediation = "owner-review-stale-ami-chain"
    /\ PolicyTable[1].threshold = 90
    /\ PolicyTable[1].lookback_days = 90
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
    /\ PolicyTable[2].evidence_unit = "identical frequency-and-expression rule pairs per plan, counted across distinct entries"
    /\ PolicyTable[2].signal = "complete ListBackupPlans pages and GetBackupPlan rule schedules; exact same frequency/expression pair count across plan entries"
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

PackResult(pair) ==
    IF pair[1] = pair[2]
    THEN Result(pair[1])
    ELSE ConflictResult(pair[1])

ConflictResolutionOrderIndependent(left, right) ==
    PackConflict(left, right)
        => PackResult(<<left, right>>) = PackResult(<<right, left>>)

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
    CASE Scenario = "happy" -> <<AmiP, AmiP, DupP>>
      [] Scenario = "failure" -> <<AmiP, AmiNoDay, DupNoCount>>
      [] Scenario = "edge" -> <<AmiAt89, DupAt1, AmiP>>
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
          /\ publication' = IF result.classification = "waste"
                            THEN <<result.remedy>>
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
    /\ PolicyTableAndSubjectKinds
    /\ DeployedExamplesHaveMatchingIdsAndEvidence
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<r>> : r \in Remedies} \cup {<<>>}

PolicyTableAndSubjectKinds ==
    /\ PolicyIdsDistinct
    /\ PolicyTableExact
    /\ PriceComponentPolicyBound
    /\ \A input \in AllInputs :
        (input.check = CheckAmi => input.kind = "ami")
        /\ (input.check = CheckDup => input.kind = "plan")

DeployedExamplesHaveMatchingIdsAndEvidence ==
    /\ CheckAmi = "backup.stale_ami_backing_chain"
    /\ CheckDup = "backup.duplicate_policy_schedules"
    /\ AmiP.check = CheckAmi
    /\ AmiP.kind = "ami"
    /\ AmiP.subject_id = "ami-T1"
    /\ AmiP.chain_complete = TRUE
    /\ AmiP.day = End - ThresholdAmi
    /\ AmiClassify(AmiP) = "waste"
    /\ Classify(AmiP) = "waste"
    /\ Effect(AmiP) = "NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)"
    /\ Savings(AmiP) = 0
    /\ Result(AmiP).input = AmiP
    /\ DupP.check = CheckDup
    /\ DupP.kind = "plan"
    /\ DupP.subject_id = "plan-T1"
    /\ DupP.entries = TRUE
    /\ DupP.schedules = TRUE
    /\ DupP.sched = TRUE
    /\ DupP.count = ThresholdDup
    /\ DupClassify(DupP) = "waste"
    /\ Classify(DupP) = "waste"
    /\ Effect(DupP) = "NoEconomicClaim(NoBilledQuantityForScheduleCount)"
    /\ Savings(DupP) = 0
    /\ Result(DupP).input = DupP

EvidenceTypes ==
    \A input \in AllInputs :
        /\ (input.check = CheckDup => input.kind = "plan")
        /\ input.check \in Checks
        /\ input.kind \in {"ami", "plan"}
        /\ input.subject_id \in {"ami-T1", "ami-T2", "ami-T3", "ami-T4", "ami-T5",
                                  "ami-T6", "ami-T7", "ami-T8", "ami-T9", "ami-T10", "ami-T11", "ami-T12", "ami-T13", "ami-T14",
                                  "plan-T1", "plan-T2", "plan-T3", "plan-T4", "plan-T5",
                                  "plan-T6", "plan-T7", "plan-T8", "plan-T9", "plan-T10", "plan-T11", "plan-T12", "plan-T13", "plan-T14", "plan-T15", "plan-T16", "plan-T17"}
        /\ input.prot \in ProtectStates
        /\ input.day \in {DayMissing, DefaultWindowStart, End - ThresholdAmi - 1,
                           End - ThresholdAmi, End - ThresholdAmi + 1, End, End + 1}
        /\ input.start \in {StartMissing, DefaultWindowStart, End - ThresholdAmi, End - ThresholdAmi + 1, End - ThresholdAmi - 1, End - PlanLookbackDays, End - PlanLookbackDays + 1}
        /\ (input.check = CheckAmi => (input.end - input.start >= ThresholdAmi \/ input.start = StartMissing \/ input.end = EndMissing \/ input.subject_id = "ami-T9"))
        /\ (input.check = CheckDup => (input.end - input.start >= PlanLookbackDays \/ input.start = StartMissing \/ input.end = EndMissing))
        /\ input.end \in {EndMissing, End}
        /\ input.count \in {CountMissing, CountInvalid, 1, 2, 3}

AmiThresholdEitherSide ==
    /\ (\A input \in AllInputs :
        input.check = CheckAmi /\ AmiEligible(input) /\ input.chain_complete
        /\ input.chain_nonempty /\ input.day <= input.end /\ AmiAgeValid(input)
        /\ input.prot = "unprotected" =>
            ((AmiClassify(input) = "waste" <=> AmiAge(input) >= ThresholdAmi)
             /\ (AmiClassify(input) = "below-threshold" <=> AmiAge(input) < ThresholdAmi)))
    /\ AmiAge(AmiP) = ThresholdAmi
    /\ AmiAge(AmiAt89) = ThresholdAmi - 1
    /\ AmiClassify(AmiP) = "waste"
    /\ AmiClassify(AmiAt89) = "below-threshold"
    /\ AmiClassify(AmiInWindow) = "not-assessed-deps"
    /\ AmiShortLookback

DupThresholdEitherSide ==
    /\ (\A input \in AllInputs :
        input.check = CheckDup /\ DupEligible(input) /\ input.sched /\ input.count >= 1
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
             /\ AmiEligible(input) /\ input.chain_complete /\ input.chain_nonempty
             /\ input.day <= input.end /\ AmiAgeValid(input)
             => AmiClassify(input) = "exclusion-protected"

AmiShortLookback ==
    AmiClassify(AmiInWindow) = "not-assessed-deps"

MissingEvidenceIsNotAssessed ==
    /\ AmiClassify(AmiNoStart) = "not-assessed"
    /\ AmiClassify(AmiNoDay) = "not-assessed"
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
            (input.check = CheckAmi /\ input.chain_complete
             /\ input.prot = "unprotected"
             /\ input.start # StartMissing /\ input.end # EndMissing
             /\ input.start <= input.end /\ input.end - input.start >= ThresholdAmi
             /\ ((input.chain_nonempty = FALSE /\ AmiAgeValid(input))
                 \/ (input.chain_nonempty /\ input.day # DayMissing
                     /\ input.day <= input.end /\ AmiAgeValid(input)
                     /\ AmiAge(input) >= ThresholdAmi)))))
    /\ (\A input \in AllInputs :
        (DupClassify(input) = "waste" <=>
            (input.check = CheckDup /\ input.start # StartMissing /\ input.end # EndMissing
             /\ input.start <= input.end /\ input.end - input.start >= PlanLookbackDays
             /\ input.entries /\ input.schedules /\ input.sched
             /\ input.count >= ThresholdDup /\ input.prot = "unprotected")))
    /\ (\A input \in AllInputs :
        (DupClassify(input) = "schedule-not-duplicated" <=>
            (input.check = CheckDup /\ input.start # StartMissing /\ input.end # EndMissing
             /\ input.start <= input.end /\ input.end - input.start >= PlanLookbackDays
             /\ input.entries /\ input.schedules /\ ~input.sched)))
    /\ AmiEmpty.chain_nonempty = FALSE
    /\ AmiEmpty.chain_complete = TRUE
    /\ Classify(AmiEmpty) = "waste"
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
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification = "waste" => publication = <<public_result.remedy>>)
    /\ (public_result.classification = "waste" => public_result.savings = 0)
    /\ (public_result.classification # "waste" => publication = <<>>)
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
    Scenario = "happy" =>
        (\A i \in 1..Len(history) :
            (\A j \in 1..Len(history) :
                i # j /\ history[i].input.subject_id = history[j].input.subject_id
                    /\ history[i].input.check = history[j].input.check
                    => (history[i].input = history[j].input
                        => history[i].classification = history[j].classification
                           /\ history[i].remedy = history[j].remedy)
                       /\ (history[i].input # history[j].input
                           => history[i].classification = "not-assessed"
                              /\ history[i].remedy = "none")))

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(AmiP)
    /\ history[2] = Result(AmiP)
    /\ history[1] = history[2]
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
    /\ consumer_result = history[3]
    /\ publication = <<"owner-review-duplicate-schedules">>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1].classification = "waste"
    /\ history[2] = Result(AmiNoDay)
    /\ history[1].effect = "NoEconomicClaim(NoProvenBilledQuantityOrApplicableCatalogQuote)"
    /\ history[1].savings = 0
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].remedy = "none"
    /\ history[3] = Result(DupNoCount)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(AmiAt89)
    /\ history[1].classification = "below-threshold"
    /\ history[1].savings = 0
    /\ history[2] = Result(DupAt1)
    /\ history[2].classification = "unique-schedule"
    /\ history[2].input.sched = TRUE
    /\ history[2].effect = "NoEconomicClaim(NoVerifiedOpportunity)"
    /\ history[2].savings = 0
    /\ history[3] = Result(AmiP)
    /\ history[3].classification = "waste"
    /\ AmiAge(AmiAt89) = ThresholdAmi - 1
    /\ AmiAge(AmiP) = ThresholdAmi
    /\ public_result = history[3]
    /\ publication = <<"owner-review-stale-ami-chain">>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

============================================================================
