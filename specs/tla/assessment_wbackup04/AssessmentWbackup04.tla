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
Classifications == {"not-assessed", "excluded", "not-eligible"}
CallerErrors == {"none", "missing-dependency-scope", "evidence-source-mismatch"}
WarmTierAgeDays == 90
GiB == 1073741824

(* ByteQuantity is a bounded quotient/remainder representation of AWS byte
   evidence. A scalar rate is evidence only: no Backup offer is mapped. *)
ByteQuantity(gib, remainder) == [gib |-> gib, remainder |-> remainder]

WarmSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
WrongSourceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> FALSE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
NoSourceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> FALSE, source_match |-> FALSE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
ColdSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "cold-configured", bytes |-> ByteQuantity(0, 0), rate |-> 250,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
HoldSubject ==
    [check |-> "legal-hold-excluded-cleanup", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "cold-configured", bytes |-> ByteQuantity(0, 0), rate |-> 250,
     offer |-> "not-applicable", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "cleanup-eligible-legal-hold"]
UnverifiedHoldSubject ==
    [HoldSubject EXCEPT !.protection = "legal-hold"]
ActiveRetentionHoldSubject ==
    [HoldSubject EXCEPT !.protection = "legal-hold-with-active-retention"]
MissingTierSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "missing-subject", bytes |-> ByteQuantity(90, 0), rate |-> 250,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
MissingWindowSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 0, protection |-> "released"]
MissingEvidenceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "missing", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
PartialEvidenceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "partial", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
MissingScopeSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> FALSE, window |-> 90, protection |-> "released"]
RecoveryScopeSubject == [MissingScopeSubject EXCEPT !.scope = TRUE]
WrongKindSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::BackupPlan",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
UnmatchedSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "no-cold-transition", bytes |-> ByteQuantity(0, 0), rate |-> 250,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "released"]
AllSubjects == {WarmSubject, ColdSubject, HoldSubject, UnverifiedHoldSubject,
                ActiveRetentionHoldSubject, MissingTierSubject, MissingWindowSubject,
                MissingEvidenceSubject, PartialEvidenceSubject, MissingScopeSubject,
                NoSourceSubject, WrongSourceSubject, WrongKindSubject, UnmatchedSubject,
                RecoveryScopeSubject}

WarmCheck(s) == s.check = "unneeded-warm-tier"
HoldCheck(s) == s.check = "legal-hold-excluded-cleanup"
EligibleKind(s) == s.kind = "AWS::Backup::RecoveryPoint"
EligibleSignal(s) ==
    \/ /\ WarmCheck(s) /\ EligibleWarmSignal(s)
    \/ /\ HoldCheck(s) /\ s.tier = "cold-configured"
WarmEvidenceComplete(s) ==
    s.window >= WarmTierAgeDays
    /\ s.tier = "standard"
EligibleWarmSignal(s) ==
    s.tier \in {"standard", "cold-configured", "missing-subject", "missing", "partial"}
BlocksWarmTier(s) == s.protection \in {"retention-active", "legal-hold", "cleanup-eligible-legal-hold", "legal-hold-with-active-retention", "vault-lock"}

(* This is classifier output only. Dependency-scope and source failures happen
   later in consumer preparation and are modeled by CallerError below. *)
Classify(s) ==
    IF ~EligibleKind(s) \/ ~EligibleSignal(s) THEN "not-eligible"
    ELSE IF WarmCheck(s) /\ ~WarmEvidenceComplete(s) THEN "not-assessed"
    ELSE IF s.protection = "unknown" THEN "not-assessed"
    ELSE IF WarmCheck(s) /\ BlocksWarmTier(s) THEN "excluded"
    ELSE IF WarmCheck(s) THEN "not-assessed"  (* no mapped Backup offer; never price a scalar rate *)
    ELSE IF s.protection = "cleanup-eligible-legal-hold" THEN "excluded"
    ELSE IF s.protection = "legal-hold" THEN "not-assessed"
    ELSE "not-eligible"

ExclusionOf(s) ==
    IF s.protection \in {"legal-hold", "cleanup-eligible-legal-hold", "legal-hold-with-active-retention"} THEN "legal-hold"
    ELSE IF s.protection = "vault-lock" THEN "vault-lock"
    ELSE "retention-active"
Result(s) ==
    [classification |-> Classify(s),
     exclusion |-> IF Classify(s) = "excluded" THEN ExclusionOf(s) ELSE "none",
     savings |-> 0, subject |-> s]
NoResult ==
    [classification |-> "not-eligible", exclusion |-> "none", savings |-> 0,
     subject |-> [check |-> "", kind |-> "", tier |-> "missing-subject",
                  bytes |-> ByteQuantity(0, 0), rate |-> 0, offer |-> "unmapped",
                  source |-> FALSE, source_match |-> FALSE,
                  scope |-> FALSE, window |-> 0, protection |-> "unknown"]]

(* prepare() returns None for ineligible subjects before validating caller
   scope/source. Eligible outputs fail with these exact consumer errors. *)
CallerError(s) ==
    IF ~EligibleKind(s) \/ Classify(s) = "not-eligible" THEN "none"
    ELSE IF ~s.scope THEN "missing-dependency-scope"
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
      [] Scenario = "empty-publication" -> <<WrongKindSubject, UnmatchedSubject>>
      [] Scenario = "recovery" -> <<MissingWindowSubject, MissingScopeSubject>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(s) : s \in AllSubjects}

(* history records each completed preparation attempt, including the NoResult
   sentinel for None; staging contains only actual prepared findings. *)
VARIABLES phase, call, recovery_started, direct_result, caller_error, history, staging, consumer_result, publication
vars == <<phase, call, recovery_started, direct_result, caller_error, history, staging, consumer_result, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ recovery_started = FALSE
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
    /\ direct_result' = PreparedResult(CallSubject(Calls[call]))
    /\ history' = Append(history, PreparedResult(CallSubject(Calls[call])))
    /\ IF direct_result' = NoResult
          THEN staging' = staging
          ELSE staging' = Append(staging, direct_result')
    /\ call' = call + 1
    /\ caller_error' = "none"
    /\ UNCHANGED <<phase, recovery_started, consumer_result, publication>>
RejectCallerInput ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ CallerError(CallSubject(Calls[call])) # "none"
    /\ phase' = "rejected"
    /\ caller_error' = CallerError(CallSubject(Calls[call]))
    /\ direct_result' = NoResult
    /\ UNCHANGED <<call, recovery_started, history, staging, consumer_result, publication>>
RecoverBatch ==
    /\ Scenario = "recovery"
    /\ phase = "rejected"
    /\ recovery_started = FALSE
    /\ caller_error = "missing-dependency-scope"
    /\ call = 2
    /\ history = <<Result(MissingWindowSubject)>>
    /\ staging = <<Result(MissingWindowSubject)>>
    /\ phase' = "ready"
    /\ call' = 1
    /\ recovery_started' = TRUE
    /\ direct_result' = NoResult
    /\ caller_error' = "none"
    /\ history' = <<>>
    /\ staging' = <<>>
    /\ consumer_result' = <<>>
    /\ publication' = <<>>
CommitBatch ==
    /\ phase = "ready"
    /\ call = CallLimit + 1
    /\ phase' = "committed"
    /\ publication' = staging
    /\ consumer_result' = staging
    /\ UNCHANGED <<call, recovery_started, direct_result, caller_error, history, staging>>
Terminal ==
    /\ phase \in {"committed", "rejected"}
    /\ UNCHANGED vars
Next == Prepare \/ RejectCallerInput \/ RecoverBatch \/ CommitBatch \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "committed", "rejected"}
    /\ recovery_started \in BOOLEAN
    /\ call \in 1..(CallLimit + 1)
    /\ Calls \in Seq(AllSubjects)
    /\ Len(Calls) = CallLimit
    /\ direct_result \in ResultDomain
    /\ caller_error \in CallerErrors
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ staging \in Seq(ResultDomain)
    /\ Len(staging) <= CallLimit
    /\ consumer_result \in Seq(ResultDomain)
    /\ publication \in Seq(ResultDomain)
EvidenceTypes ==
    \A s \in AllSubjects :
        /\ s.check \in Checks
        /\ s.kind \in {"AWS::Backup::RecoveryPoint", "AWS::Backup::BackupPlan"}
        /\ (s.check = "unneeded-warm-tier" => s.offer = "unmapped")
        /\ (s.check = "legal-hold-excluded-cleanup" => s.offer = "not-applicable")
        /\ s.source \in BOOLEAN
        /\ s.source_match \in BOOLEAN
        /\ s.scope \in BOOLEAN
        /\ s.window \in {0, 90}
        /\ s.tier \in TierStates
        /\ s.protection \in ProtectionStates
        /\ s.offer \in {"unmapped", "not-applicable"}
        /\ s.rate \in {0, 2, 250}
        /\ s.bytes.gib \in {0, 90}
        /\ s.bytes.remainder \in {0, GiB - 1}
        /\ s.bytes.remainder < GiB
WarmHygieneNeverClaimsSavings ==
    \A s \in AllSubjects : WarmCheck(s) =>
        /\ Classify(s) \in {"not-assessed", "not-eligible", "excluded"}
        /\ Result(s).savings = 0

(* Classifier, caller, and publication safety invariants. *)
EligibilityIsolatesCheck ==
    \A s \in AllSubjects : Classify(s) # "not-eligible" =>
        /\ EligibleKind(s)
        /\ EligibleSignal(s)
ScalarRateCannotPrice ==
    /\ Classify([WarmSubject EXCEPT !.rate = 0]) = Classify(WarmSubject)
    /\ Classify([WarmSubject EXCEPT !.rate = 250]) = Classify(WarmSubject)
    /\ Classify([ColdSubject EXCEPT !.rate = 0]) = Classify(ColdSubject)
    /\ Classify([ColdSubject EXCEPT !.rate = 250]) = Classify(ColdSubject)
RemainderBoundaries ==
    \A remainder \in {0, GiB - 1} :
        /\ ByteQuantity(90, remainder).remainder < GiB
        /\ Result([WarmSubject EXCEPT !.bytes = ByteQuantity(90, remainder)]).savings = 0
NotAssessedHasNoSavings ==
    \A s \in AllSubjects : Classify(s) = "not-assessed" => Result(s).savings = 0
UnmappedOfferNeverPrices ==
    \A s \in AllSubjects : s.offer = "unmapped" =>
        /\ Classify(s) # "priced"
        /\ Result(s).savings = 0
ExclusionNeverPrices ==
    \A s \in AllSubjects : Classify(s) = "excluded" => Result(s).savings = 0

MissingTierSubjectSafety ==
    /\ Classify(MissingTierSubject) = "not-assessed"
    /\ Result(MissingTierSubject).savings = 0
    /\ (direct_result.subject.tier = "missing-subject" => direct_result.savings = 0)
    /\ \A s \in AllSubjects : s.tier = "missing-subject" => Result(s).savings = 0
    /\ \A r \in staging : r.subject.tier = "missing-subject" => r.savings = 0
    /\ \A r \in publication : r.subject.tier = "missing-subject" => r.savings = 0
CallerErrorsAreNotClassifications ==
    /\ Classify(MissingScopeSubject) = "not-assessed"
    /\ CallerError(MissingScopeSubject) = "missing-dependency-scope"
    /\ PreparedResult(MissingScopeSubject) = NoResult
    /\ Classify(NoSourceSubject) = "not-assessed"
    /\ CallerError(NoSourceSubject) = "evidence-source-mismatch"
    /\ PreparedResult(NoSourceSubject) = NoResult
    /\ Classify(WrongSourceSubject) = "not-assessed"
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
    /\ (phase = "rejected" => staging = IF Scenario = "failure" \/ (Scenario = "recovery" /\ ~recovery_started) THEN <<Result(MissingWindowSubject)>> ELSE <<>>)
NoDirectResultCopy ==
    /\ (phase = "rejected" => direct_result = NoResult)
    /\ (phase = "committed" /\ Len(staging) > 1 => consumer_result # <<direct_result>>)
SuccessfulEmptyPublication ==
    /\ (phase = "committed" /\ Len(staging) = 0 => publication = <<>> /\ consumer_result = <<>>)
    /\ (phase # "committed" => publication = <<>> /\ consumer_result = <<>>)

MissingTierSubjectNotPriced ==
    /\ Scenario = "missing-tier-subject"
    /\ phase = "committed"
    /\ Len(history) = 2
    /\ history[1] = Result(MissingTierSubject)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[2] = Result(WarmSubject)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ Len(publication) = 2
    /\ publication[1] = Result(MissingTierSubject)
    /\ publication[2] = Result(WarmSubject)
    /\ Len(staging) = 2
    /\ \A r \in publication : r.subject.tier # "missing-subject" => r.savings = 0
    /\ consumer_result = publication
    /\ caller_error = "none"

MissingRequirementsFailClosed ==
    /\ Classify(MissingTierSubject) = "not-assessed"
    /\ Classify(MissingEvidenceSubject) = "not-assessed"
    /\ Classify(PartialEvidenceSubject) = "not-assessed"
    /\ Classify(MissingWindowSubject) = "not-assessed"
    /\ Classify(MissingScopeSubject) = "not-assessed"
    /\ Classify(NoSourceSubject) = "not-assessed"
    /\ Classify(WrongSourceSubject) = "not-assessed"
    /\ \A s \in {MissingTierSubject, MissingEvidenceSubject, PartialEvidenceSubject,
                  MissingWindowSubject, MissingScopeSubject, NoSourceSubject, WrongSourceSubject} :
        Result(s).savings = 0
EligibilityAndHoldAreSeparate ==
    /\ Classify(WarmSubject) = "not-assessed"
    /\ Classify(HoldSubject) = "excluded"
    /\ Result(HoldSubject).exclusion = "legal-hold"
    /\ Classify(UnverifiedHoldSubject) = "not-assessed"
    /\ Result(UnverifiedHoldSubject).exclusion = "none"
    /\ Classify(ActiveRetentionHoldSubject) = "not-eligible"
    /\ Result(ActiveRetentionHoldSubject).exclusion = "none"
    /\ Classify([HoldSubject EXCEPT !.protection = "retention-active"]) = "not-eligible"
    /\ Classify([HoldSubject EXCEPT !.protection = "vault-lock"]) = "not-eligible"
    /\ Classify(UnmatchedSubject) = "not-eligible"
    /\ Classify(WrongKindSubject) = "not-eligible"
HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "committed" => Len(history) = CallLimit)
    /\ (phase = "rejected" => Len(history) = call - 1)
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
    /\ \A r \in publication : r.savings = 0
    /\ \A r \in staging : r.savings = 0
    /\ (phase = "rejected" => consumer_result = <<>>)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "committed" /\ call = CallLimit + 1
    /\ Len(history) = 2 /\ history[1] = Result(WarmSubject)
    /\ history[2] = Result(HoldSubject)
    /\ history[2].classification = "excluded"
    /\ history[2].exclusion = "legal-hold"
    /\ Len(staging) = 2 /\ publication = staging
    /\ consumer_result = publication /\ caller_error = "none"
FailureWitness ==
    /\ Scenario = "failure" /\ phase = "rejected" /\ call = 2
    /\ Len(history) = 1 /\ history[1] = Result(MissingWindowSubject)
    /\ Len(staging) = 1 /\ staging[1] = Result(MissingWindowSubject)
    /\ caller_error = "missing-dependency-scope"
    /\ direct_result = NoResult /\ publication = <<>> /\ consumer_result = <<>>
EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "rejected" /\ call = 2
    /\ Len(history) = 1 /\ history[1] = NoResult
    /\ Len(staging) = 0
    /\ caller_error = "evidence-source-mismatch"
    /\ direct_result = NoResult /\ publication = <<>> /\ consumer_result = <<>>
EmptyPublicationWitness ==
    /\ Scenario = "empty-publication" /\ phase = "committed" /\ call = CallLimit + 1
    /\ Len(history) = 2     /\ history[1] = NoResult
    /\ history[2] = NoResult
    /\ direct_result = NoResult
    /\ staging = <<>> /\ publication = <<>> /\ consumer_result = <<>>
RecoveryWitness ==
    /\ Scenario = "recovery" /\ recovery_started = TRUE
    /\ phase = "committed" /\ call = CallLimit + 1
    /\ Len(history) = 2
    /\ history[1] = Result(MissingWindowSubject)
    /\ history[2] = Result(RecoveryScopeSubject)
    /\ Len(staging) = 2
    /\ publication = staging /\ consumer_result = publication
    /\ caller_error = "none"
RecoveryFailsClosed ==
    /\ Scenario = "recovery"
    /\ (phase = "rejected" =>
        /\ caller_error = "missing-dependency-scope"
        /\ publication = <<>>
        /\ consumer_result = <<>>)
    /\ (phase = "committed" => publication = staging)
RecoveryCanCompleteAfterEvidenceRestored ==
    /\ Scenario = "recovery"
    /\ (recovery_started =>
        /\ (phase = "ready" => Len(history) = call - 1)
        /\ (phase = "committed" => RecoveryWitness))
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedMissingTierSubject == ~MissingTierSubjectNotPriced
NotReachedEmptyPublication == ~EmptyPublicationWitness
NotReachedRecovery == ~RecoveryWitness

====
