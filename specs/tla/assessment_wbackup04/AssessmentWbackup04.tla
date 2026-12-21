---- MODULE AssessmentWbackup04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "missing-tier-subject", "empty-publication", "recovery"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbackup04"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"unneeded-warm-tier", "legal-hold-excluded-cleanup"}
TierStates == {"standard", "cold-configured", "no-cold-transition", "missing-subject", "missing", "partial"}
ProtectionStates == {"unknown", "retention-active", "legal-hold", "cleanup-eligible-legal-hold", "legal-hold-with-active-retention", "vault-lock", "released"}
Classifications == {"not-assessed", "price-offer-unavailable", "excluded", "not-eligible", "priced"}
CallerErrors == {"none", "missing-dependency-scope", "dependency-scope-mismatch", "evidence-source-mismatch"}
WarmTierAgeDays == 90
GiB == 1073741824

ByteQuantity(gib, remainder) == [gib |-> gib, remainder |-> remainder]
SeqElements(sequence) == {sequence[i] : i \in 1..Len(sequence)}

WarmSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(3, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
ForeignScopeSubject == [WarmSubject EXCEPT !.scope_matches_resource = FALSE]
WrongSourceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> FALSE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
NoSourceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> FALSE, source_match |-> FALSE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
ColdSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "cold-configured", bytes |-> ByteQuantity(0, 0), rate |-> 250,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
HoldSubject ==
    [check |-> "legal-hold-excluded-cleanup", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "cold-configured", bytes |-> ByteQuantity(0, 0), rate |-> 250,
     offer |-> "not-applicable", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "cleanup-eligible-legal-hold"]
UnverifiedHoldSubject == [HoldSubject EXCEPT !.protection = "legal-hold"]
ActiveRetentionHoldSubject == [HoldSubject EXCEPT !.protection = "legal-hold-with-active-retention"]
MissingTierSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "missing-subject", bytes |-> ByteQuantity(90, 0), rate |-> 250,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
MissingWindowSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 0, protection |-> "released"]
MissingEvidenceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "missing", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
PartialEvidenceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "partial", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
MissingScopeSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> FALSE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
RecoveryScopeSubject == [MissingScopeSubject EXCEPT !.scope = TRUE]
WrongKindSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::BackupPlan",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
UnmatchedSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "no-cold-transition", bytes |-> ByteQuantity(0, 0), rate |-> 250,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, scope_matches_resource |-> TRUE, window |-> 90, protection |-> "released"]
AllSubjects == {WarmSubject, ColdSubject, HoldSubject, UnverifiedHoldSubject,
                ActiveRetentionHoldSubject, MissingTierSubject, MissingWindowSubject,
                MissingEvidenceSubject, PartialEvidenceSubject, MissingScopeSubject,
                NoSourceSubject, WrongSourceSubject, WrongKindSubject, UnmatchedSubject,
                RecoveryScopeSubject, ForeignScopeSubject}

WarmCheck(s) == s.check = "unneeded-warm-tier"
HoldCheck(s) == s.check = "legal-hold-excluded-cleanup"
EligibleKind(s) == s.kind = "AWS::Backup::RecoveryPoint"
EligibleWarmSignal(s) ==
    s.tier \in {"standard", "cold-configured", "no-cold-transition", "missing-subject", "missing", "partial"}
EligibleSignal(s) ==
    \/ /\ WarmCheck(s) /\ EligibleWarmSignal(s)
    \/ /\ HoldCheck(s) /\ s.tier = "cold-configured"
WarmEvidenceComplete(s) ==
    s.window >= WarmTierAgeDays
    /\ s.tier \in {"standard", "no-cold-transition"}
BlocksWarmTier(s) == s.protection \in {"retention-active", "legal-hold", "cleanup-eligible-legal-hold", "legal-hold-with-active-retention", "vault-lock"}

Classify(s) ==
    IF ~EligibleKind(s) \/ ~EligibleSignal(s) THEN "not-eligible"
    ELSE IF s.tier = "no-cold-transition" THEN "not-eligible"
    ELSE IF WarmCheck(s) /\ ~WarmEvidenceComplete(s) THEN "not-assessed"
    ELSE IF s.protection = "unknown" THEN "not-assessed"
    ELSE IF WarmCheck(s) /\ BlocksWarmTier(s) THEN "excluded"
    ELSE IF WarmCheck(s) THEN "price-offer-unavailable"
    ELSE IF HoldCheck(s) /\ s.protection = "cleanup-eligible-legal-hold" THEN "excluded"
    ELSE IF HoldCheck(s) /\ s.protection = "legal-hold" THEN "not-assessed"
    ELSE "not-eligible"

AuthorizedPricedClassification(s) ==
    Classify(s) = "priced"
    /\ EligibleKind(s)
    /\ WarmCheck(s)
    /\ s.tier = "standard"
    /\ s.bytes.gib > 0
    /\ s.window >= WarmTierAgeDays
    /\ s.protection = "released"
    /\ s.offer = "mapped"
    /\ s.rate > 0
PublicationSavings(s) == IF AuthorizedPricedClassification(s) THEN s.bytes.gib * s.rate ELSE 0
PublicationAmount(s) ==
    IF PublicationSavings(s) > 0 THEN PublicationSavings(s)
    ELSE IF Classify(s) = "price-offer-unavailable" THEN "unpriced" ELSE "none"

ExclusionOf(s) ==
    IF s.protection \in {"legal-hold", "cleanup-eligible-legal-hold", "legal-hold-with-active-retention"} THEN "legal-hold"
    ELSE IF s.protection = "vault-lock" THEN "vault-lock"
    ELSE "retention-active"

Result(s) ==
    [classification |-> Classify(s),
     exclusion |-> IF Classify(s) = "excluded" THEN ExclusionOf(s) ELSE "none",
     reason |-> IF Classify(s) = "price-offer-unavailable" THEN "no-mapped-aws-backup-offer"
               ELSE IF Classify(s) = "excluded" THEN ExclusionOf(s) ELSE "none",
     amount |-> PublicationAmount(s),
     savings |-> PublicationSavings(s), subject |-> s]
NoResult ==
    [classification |-> "not-eligible", exclusion |-> "none", reason |-> "none",
     amount |-> "none", savings |-> 0,
     subject |-> [check |-> "", kind |-> "", tier |-> "missing-subject",
                  bytes |-> ByteQuantity(0, 0), rate |-> 0, offer |-> "unmapped",
                  source |-> FALSE, source_match |-> FALSE,
                  scope |-> FALSE, scope_matches_resource |-> TRUE, window |-> 0, protection |-> "unknown"]]

CallerError(s) ==
    IF ~EligibleKind(s) \/ Classify(s) = "not-eligible" THEN "none"
    ELSE IF ~s.scope THEN "missing-dependency-scope"
    ELSE IF ~s.scope_matches_resource THEN "dependency-scope-mismatch"
    ELSE IF ~s.source \/ ~s.source_match THEN "evidence-source-mismatch"
    ELSE "none"
PreparedResult(s) ==
    IF CallerError(s) = "none" /\ EligibleKind(s) /\ Classify(s) # "not-eligible"
    THEN Result(s) ELSE NoResult

Calls ==
    CASE Scenario = "happy" -> <<WarmSubject, HoldSubject>>
      [] Scenario = "failure" -> <<MissingWindowSubject, MissingScopeSubject>>
      [] Scenario = "edge" -> <<WrongKindSubject, WrongSourceSubject>>
      [] Scenario = "missing-tier-subject" -> <<MissingTierSubject, WarmSubject>>
      [] Scenario = "empty-publication" -> <<UnmatchedSubject>>
      [] Scenario = "recovery" -> <<MissingWindowSubject, MissingScopeSubject>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(s) : s \in AllSubjects}

VARIABLES phase, call, recovery_started, rejection_seen, discarded_prefix, last_subject, direct_result, caller_error, history, staging, consumer_result, publication
vars == <<phase, call, recovery_started, rejection_seen, discarded_prefix, last_subject, direct_result, caller_error, history, staging, consumer_result, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ recovery_started = FALSE
    /\ rejection_seen = FALSE
    /\ discarded_prefix = <<>>
    /\ last_subject = WarmSubject
    /\ direct_result = NoResult
    /\ caller_error = "none"
    /\ history = <<>>
    /\ staging = <<>>
    /\ consumer_result = <<>>
    /\ publication = <<>>

CallSubject(s) ==
    IF recovery_started /\ Scenario = "recovery" /\ s = MissingScopeSubject
    THEN RecoveryScopeSubject
    ELSE s
Prepare ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ CallerError(CallSubject(Calls[call])) = "none"
    /\ last_subject' = CallSubject(Calls[call])
    /\ direct_result' = PreparedResult(CallSubject(Calls[call]))
    /\ history' = Append(history, PreparedResult(CallSubject(Calls[call])))
    /\ IF direct_result' = NoResult
          THEN staging' = staging
          ELSE staging' = Append(staging, direct_result')
    /\ call' = call + 1
    /\ UNCHANGED <<phase, recovery_started, rejection_seen, discarded_prefix, caller_error, consumer_result, publication>>

Reject ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ CallerError(CallSubject(Calls[call])) # "none"
    /\ last_subject' = CallSubject(Calls[call])
    /\ direct_result' = NoResult
    /\ caller_error' = CallerError(CallSubject(Calls[call]))
    /\ phase' = "rejected"
    /\ staging' = <<>>
    /\ rejection_seen' = TRUE
    /\ discarded_prefix' = staging
    /\ UNCHANGED <<call, recovery_started, history, consumer_result, publication>>

Recover ==
    /\ phase = "rejected"
    /\ recovery_started = FALSE
    /\ Scenario = "recovery"
    /\ recovery_started' = TRUE
    /\ phase' = "ready"
    /\ caller_error' = "none"
    /\ call' = 1
    /\ history' = <<>>
    /\ staging' = <<>>
    /\ direct_result' = NoResult
    /\ last_subject' = WarmSubject
    /\ UNCHANGED <<rejection_seen, discarded_prefix, consumer_result, publication>>
RejectedWait ==
    /\ phase = "rejected"
    /\ UNCHANGED vars

Commit ==
    /\ phase = "ready"
    /\ call = CallLimit + 1
    /\ phase' = "committed"
    /\ consumer_result' = staging
    /\ publication' = staging
    /\ UNCHANGED <<call, recovery_started, rejection_seen, discarded_prefix, last_subject, direct_result, caller_error, history, staging>>

CommittedWait ==
    /\ phase = "committed"
    /\ UNCHANGED vars

Next == Prepare \/ Reject \/ Recover \/ Commit \/ RejectedWait \/ CommittedWait
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "rejected", "committed"}
    /\ call \in 1..(CallLimit + 1)
    /\ recovery_started \in BOOLEAN
    /\ rejection_seen \in BOOLEAN
    /\ discarded_prefix \in Seq(ResultDomain)
    /\ last_subject \in AllSubjects
    /\ direct_result \in ResultDomain
    /\ caller_error \in CallerErrors
    /\ history \in Seq(ResultDomain)
    /\ staging \in Seq(ResultDomain)
    /\ consumer_result \in Seq(ResultDomain)
    /\ publication \in Seq(ResultDomain)
EvidenceTypes ==
    \A s \in AllSubjects :
        /\ s.check \in Checks
        /\ s.kind \in {"AWS::Backup::RecoveryPoint", "AWS::Backup::BackupPlan"}
        /\ s.tier \in TierStates
        /\ s.protection \in ProtectionStates
        /\ s.source \in BOOLEAN
        /\ s.source_match \in BOOLEAN
        /\ s.scope \in BOOLEAN
        /\ s.scope_matches_resource \in BOOLEAN
        /\ s.window \in 0..90
        /\ s.bytes.gib \in 0..90
        /\ s.bytes.remainder \in {0, GiB - 1}
        /\ s.bytes.remainder < GiB
WarmHygieneNeverClaimsSavings ==
    \A s \in AllSubjects : WarmCheck(s) /\ s.offer = "unmapped" =>
        /\ Classify(s) \in {"not-assessed", "price-offer-unavailable", "not-eligible", "excluded"}
        /\ Result(s).savings = 0
        /\ (Classify(s) = "price-offer-unavailable" =>
            /\ Result(s).reason = "no-mapped-aws-backup-offer"
            /\ Result(s).amount = "unpriced")

EligibilityIsolatesCheck ==
    \A s \in AllSubjects : Classify(s) # "not-eligible" =>
        /\ EligibleKind(s)
        /\ EligibleSignal(s)

ActiveCounterexampleNeverMatches ==
    /\ last_subject.tier = "no-cold-transition" =>
        /\ EligibleSignal(last_subject)
        /\ Classify(last_subject) = "not-eligible"
        /\ PreparedResult(last_subject) = NoResult
        /\ direct_result = NoResult
        /\ (Len(history) > 0 => history[Len(history)] = NoResult)
        /\ \A r \in SeqElements(staging) : r.subject.tier # "no-cold-transition"
        /\ \A r \in SeqElements(publication) : r.subject.tier # "no-cold-transition"
ScalarRateCannotPrice ==
    /\ Classify([WarmSubject EXCEPT !.rate = 0]) = Classify(WarmSubject)
    /\ Classify([WarmSubject EXCEPT !.rate = 250]) = Classify(WarmSubject)
    /\ Classify(WarmSubject) = "price-offer-unavailable"
    /\ Result(WarmSubject).reason = "no-mapped-aws-backup-offer"
    /\ Result(WarmSubject).amount = "unpriced"
    /\ Result(WarmSubject).savings = 0
    /\ Classify([ColdSubject EXCEPT !.rate = 0]) = Classify(ColdSubject)
    /\ Classify([ColdSubject EXCEPT !.rate = 250]) = Classify(ColdSubject)
RemainderBoundaries ==
    \A remainder \in {0, GiB - 1} :
        /\ ByteQuantity(90, remainder).remainder < GiB
        /\ Result([WarmSubject EXCEPT !.bytes = ByteQuantity(90, remainder)]).savings = 0
NotAssessedHasNoSavings ==
    \A s \in AllSubjects : Classify(s) = "not-assessed" => Result(s).savings = 0

PublicationMappingMatchesAuthorization ==
    \A s \in AllSubjects :
        /\ (AuthorizedPricedClassification(s) =>
            /\ Result(s).classification = "priced"
            /\ Result(s).savings = s.bytes.gib * s.rate
            /\ Result(s).amount = s.bytes.gib * s.rate)
        /\ (~AuthorizedPricedClassification(s) =>
            /\ Result(s).savings = 0
            /\ Result(s).amount \in {"none", "unpriced"})
UnmappedOfferNeverPrices ==
    \A s \in AllSubjects : s.offer = "unmapped" =>
        /\ Classify(s) # "priced"
        /\ ~AuthorizedPricedClassification(s)
        /\ Result(s).savings = 0
ExclusionNeverPrices ==
    \A s \in AllSubjects : Classify(s) = "excluded" => Result(s).savings = 0
MissingTierSubjectSafety ==
    /\ Classify(MissingTierSubject) = "not-assessed"
    /\ Result(MissingTierSubject).savings = 0
    /\ (direct_result.subject.tier = "missing-subject" => direct_result.savings = 0)
    /\ \A s \in AllSubjects : s.tier = "missing-subject" => Result(s).savings = 0
    /\ \A r \in SeqElements(staging) : r.subject.tier = "missing-subject" => r.savings = 0
    /\ \A r \in SeqElements(publication) : r.subject.tier = "missing-subject" => r.savings = 0
CallerErrorsAreNotClassifications ==
    /\ Classify(ForeignScopeSubject) = "price-offer-unavailable"
    /\ CallerError(ForeignScopeSubject) = "dependency-scope-mismatch"
    /\ PreparedResult(ForeignScopeSubject) = NoResult
    /\ Classify(MissingScopeSubject) = "price-offer-unavailable"
    /\ CallerError(MissingScopeSubject) = "missing-dependency-scope"
    /\ CallerError([MissingScopeSubject EXCEPT !.scope = TRUE, !.scope_matches_resource = FALSE]) = "dependency-scope-mismatch"
    /\ PreparedResult([MissingScopeSubject EXCEPT !.scope = TRUE, !.scope_matches_resource = FALSE]) = NoResult
    /\ PreparedResult(MissingScopeSubject) = NoResult
    /\ Classify(NoSourceSubject) = "price-offer-unavailable"
    /\ CallerError(NoSourceSubject) = "evidence-source-mismatch"
    /\ PreparedResult(NoSourceSubject) = NoResult
    /\ Classify(WrongSourceSubject) = "price-offer-unavailable"
    /\ CallerError(WrongSourceSubject) = "evidence-source-mismatch"
    /\ PreparedResult(WrongSourceSubject) = NoResult
    /\ CallerError([MissingScopeSubject EXCEPT !.scope = TRUE]) = "none"
    /\ CallerError([WrongSourceSubject EXCEPT !.source_match = TRUE]) = "none"
AtomicPublicationBoundary ==
    /\ (phase # "committed" => publication = <<>> /\ consumer_result = <<>>)
    /\ (phase = "committed" => publication = staging /\ consumer_result = publication)
    /\ (phase = "rejected" => caller_error # "none")
    /\ (phase # "rejected" => caller_error = "none")
    /\ (phase = "rejected" => publication = <<>> /\ consumer_result = <<>>)
    /\ (phase = "rejected" => staging = <<>>)
NoDirectResultCopy ==
    /\ (phase = "rejected" => direct_result = NoResult)
    /\ (phase = "committed" /\ Len(staging) > 1 => consumer_result # <<direct_result>>)
SuccessfulEmptyPublication ==
    /\ (phase = "committed" /\ Len(staging) = 0 => publication = <<>> /\ consumer_result = <<>>)
EligibilityAndHoldAreSeparate ==
    /\ Classify(HoldSubject) = "excluded"
    /\ Classify([HoldSubject EXCEPT !.protection = "released"]) = "not-eligible"
MissingRequirementsFailClosed ==
    /\ Classify(MissingWindowSubject) = "not-assessed"
    /\ Classify(MissingEvidenceSubject) = "not-assessed"
    /\ Classify(PartialEvidenceSubject) = "not-assessed"
    /\ Classify(MissingTierSubject) = "not-assessed"
    /\ Result(MissingWindowSubject).savings = 0
    /\ Result(MissingEvidenceSubject).savings = 0
    /\ Result(PartialEvidenceSubject).savings = 0
    /\ Result(MissingTierSubject).savings = 0
HistoryMatchesCalls ==
    /\ \A i \in 1..Len(history) :
        history[i] = (IF CallerError(CallSubject(Calls[i])) = "none"
                      THEN PreparedResult(CallSubject(Calls[i])) ELSE NoResult)
    /\ (Len(history) = 0 => direct_result = NoResult)
    /\ (phase = "ready" /\ Len(history) > 0 => direct_result = history[Len(history)])
    /\ (phase = "committed" => direct_result = history[Len(history)])
    /\ (phase = "rejected" => direct_result = NoResult)
ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = publication
    /\ (phase = "committed" => publication = staging)
    /\ (phase # "committed" => publication = <<>>)
NoUnverifiedPublication ==
    /\ (phase # "committed" => publication = <<>>)
    /\ \A r \in SeqElements(publication) :
        /\ r.classification = Classify(r.subject)
        /\ (r.classification = "priced" =>
            /\ AuthorizedPricedClassification(r.subject)
            /\ r.savings = PublicationSavings(r.subject)
            /\ r.amount = PublicationAmount(r.subject)
            /\ r.savings > 0
            /\ r.amount = r.savings)
        /\ (~AuthorizedPricedClassification(r.subject) =>
            /\ r.savings = 0
            /\ r.amount \in {"unpriced", "none"})
        /\ (r.classification = "price-offer-unavailable" => r.amount = "unpriced")
        /\ (r.classification \notin {"priced", "price-offer-unavailable"} => r.amount = "none")
    /\ \A r \in SeqElements(staging) :
        /\ r.classification = Classify(r.subject)
        /\ (r.classification = "priced" =>
            /\ AuthorizedPricedClassification(r.subject)
            /\ r.savings = PublicationSavings(r.subject)
            /\ r.amount = PublicationAmount(r.subject)
            /\ r.savings > 0
            /\ r.amount = r.savings)
        /\ (~AuthorizedPricedClassification(r.subject) =>
            /\ r.savings = 0
            /\ r.amount \in {"unpriced", "none"})
        /\ (r.classification = "price-offer-unavailable" => r.amount = "unpriced")
        /\ (r.classification \notin {"priced", "price-offer-unavailable"} => r.amount = "none")
    /\ (phase = "rejected" => consumer_result = <<>>)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "committed" /\ call = CallLimit + 1
    /\ Len(history) = 2 /\ history[1] = Result(WarmSubject)
    /\ history[1].classification = "price-offer-unavailable"
    /\ history[1].reason = "no-mapped-aws-backup-offer"
    /\ history[1].amount = "unpriced"
    /\ history[2] = Result(HoldSubject)
    /\ history[2].classification = "excluded"
    /\ history[2].exclusion = "legal-hold"
    /\ history[1].savings = 0
    /\ Len(staging) = 2 /\ publication = staging

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "rejected" /\ call = 2
    /\ Len(history) = 1 /\ history[1] = Result(MissingWindowSubject)
    /\ history[1].classification = "not-assessed"
    /\ caller_error = "missing-dependency-scope"
    /\ direct_result = NoResult
    /\ staging = <<>> /\ publication = <<>> /\ consumer_result = <<>>
EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "rejected" /\ call = 2
    /\ Len(history) = 1 /\ history[1] = NoResult
    /\ caller_error = "evidence-source-mismatch"
    /\ direct_result = NoResult
    /\ staging = <<>> /\ publication = <<>> /\ consumer_result = <<>>
MissingTierSubjectNotPriced ==
    /\ Scenario = "missing-tier-subject" /\ phase = "committed" /\ call = CallLimit + 1
    /\ history[1] = Result(MissingTierSubject)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[2] = Result(WarmSubject)
    /\ history[2].classification = "price-offer-unavailable"
    /\ Len(publication) = 2
    /\ publication[1].savings = 0 /\ publication[2].savings = 0
EmptyPublicationWitness ==
    /\ Scenario = "empty-publication" /\ phase = "committed" /\ call = CallLimit + 1
    /\ Len(history) = 1 /\ history[1] = NoResult
    /\ Calls[1] = UnmatchedSubject /\ last_subject = UnmatchedSubject
    /\ UnmatchedSubject.tier = "no-cold-transition"
    /\ PreparedResult(UnmatchedSubject) = NoResult
    /\ Classify(UnmatchedSubject) = "not-eligible"
    /\ direct_result = NoResult
    /\ staging = <<>> /\ publication = staging /\ consumer_result = publication
RecoveryWitness ==
    /\ Scenario = "recovery" /\ recovery_started = TRUE /\ rejection_seen = TRUE
    /\ discarded_prefix = <<Result(MissingWindowSubject)>>
    /\ phase = "committed" /\ call = CallLimit + 1
    /\ Len(history) = 2
    /\ history[1] = Result(MissingWindowSubject)
    /\ history[2] = Result(RecoveryScopeSubject)
    /\ staging = <<Result(MissingWindowSubject), Result(RecoveryScopeSubject)>>
    /\ publication = staging /\ consumer_result = publication
    /\ caller_error = "none"
RecoveryFailsClosed ==
    /\ Scenario = "recovery"
    /\ (phase = "rejected" =>
        /\ caller_error = "missing-dependency-scope"
        /\ publication = <<>>
        /\ consumer_result = <<>>
        /\ staging = <<>>)
    /\ (phase = "committed" => publication = staging)
    /\ (recovery_started => rejection_seen /\ discarded_prefix = <<Result(MissingWindowSubject)>>)
RecoveryCanCompleteAfterEvidenceRestored ==
    /\ Scenario = "recovery"
    /\ (recovery_started =>
        /\ rejection_seen
        /\ discarded_prefix = <<Result(MissingWindowSubject)>>
        /\ (phase = "ready" => Len(history) = call - 1)
        /\ (phase = "committed" => RecoveryWitness))
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedMissingTierSubject == ~MissingTierSubjectNotPriced
NotReachedEmptyPublication == ~EmptyPublicationWitness
NotReachedRecovery == ~RecoveryWitness

====
