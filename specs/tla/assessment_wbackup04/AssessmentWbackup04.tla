---- MODULE AssessmentWbackup04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "missing-tier-subject"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbackup04"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"unneeded-warm-tier", "legal-hold-excluded-cleanup"}
TierStates == {"standard", "cold-configured", "no-cold-transition", "missing-subject", "missing", "partial"}
ProtectionStates == {"unknown", "retention-active", "legal-hold", "vault-lock", "released"}
Classifications == {"not-assessed", "excluded", "not-eligible"}
WarmTierAgeDays == 90
GiB == 1073741824
(* ByteQuantity is a bounded quotient/remainder representation of AWS byte
   evidence. The scalar `rate` below is intentionally not a resolved offer. *)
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
     scope |-> TRUE, window |-> 90,
     protection |-> "released"]
ColdSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "cold-configured", bytes |-> ByteQuantity(0, 0), rate |-> 250,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90,
     protection |-> "released"]
HoldSubject ==
    [check |-> "legal-hold-excluded-cleanup", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "cold-configured", bytes |-> ByteQuantity(0, 0), rate |-> 250,
     offer |-> "not-applicable", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90, protection |-> "legal-hold"]
MissingTierSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "missing-subject", bytes |-> ByteQuantity(90, 0), rate |-> 250,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90,
     protection |-> "released"]
MissingWindowSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 0,
     protection |-> "released"]
MissingEvidenceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "missing", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90,
     protection |-> "released"]
PartialEvidenceSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "partial", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> TRUE, window |-> 90,
     protection |-> "released"]
MissingScopeSubject ==
    [check |-> "unneeded-warm-tier", kind |-> "AWS::Backup::RecoveryPoint",
     tier |-> "standard", bytes |-> ByteQuantity(90, 0), rate |-> 2,
     offer |-> "unmapped", source |-> TRUE, source_match |-> TRUE,
     scope |-> FALSE, window |-> 90,
     protection |-> "released"]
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
AllSubjects == {WarmSubject, ColdSubject, HoldSubject, MissingTierSubject,
                MissingWindowSubject, MissingEvidenceSubject, PartialEvidenceSubject,
                MissingScopeSubject, NoSourceSubject, WrongSourceSubject,
                WrongKindSubject, UnmatchedSubject}

WarmCheck(s) == s.check = "unneeded-warm-tier"
HoldCheck(s) == s.check = "legal-hold-excluded-cleanup"
EligibleKind(s) == s.kind = "AWS::Backup::RecoveryPoint"
EligibleSignal(s) ==
    \/ /\ WarmCheck(s) /\ s.tier \in {"standard", "cold-configured", "missing-subject", "missing", "partial"}
    \/ /\ HoldCheck(s) /\ s.tier = "cold-configured"
SourceMatches(s) == s.source_match
Blocks(s) == s.protection \in {"retention-active", "legal-hold", "vault-lock"}
RequiredEvidence(s) ==
    s.source /\ SourceMatches(s) /\ s.scope
    /\ (HoldCheck(s) \/ s.window >= WarmTierAgeDays)
    /\ (~WarmCheck(s) \/ s.tier \notin {"missing-subject", "missing", "partial"})

Classify(s) ==
    IF ~EligibleKind(s) \/ ~EligibleSignal(s) THEN "not-eligible"
    ELSE IF ~RequiredEvidence(s) THEN "not-assessed"
    ELSE IF s.protection = "unknown" THEN "not-assessed"
    ELSE IF Blocks(s) THEN "excluded"
    ELSE IF WarmCheck(s) THEN
        "not-assessed"  \\ No linked AWS Backup price-offer mapping.
    ELSE IF s.protection = "released" THEN "not-eligible"
    ELSE "excluded"

ExclusionOf(s) ==
    IF s.protection = "legal-hold" THEN "legal-hold"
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
Calls ==
    CASE Scenario = "happy" -> <<WarmSubject, HoldSubject>>
      [] Scenario = "failure" -> <<MissingWindowSubject, MissingScopeSubject>>
      [] Scenario = "edge" -> <<WrongKindSubject, MissingScopeSubject>>
      [] Scenario = "missing-tier-subject" -> <<MissingTierSubject, WarmSubject>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(s) : s \in AllSubjects}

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
          /\ publication' = <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllSubjects)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication = <<>>
EvidenceTypes ==
    \A s \in AllSubjects :
        /\ s.check \in Checks
        /\ s.source_match \in BOOLEAN
        /\ s.tier \in TierStates
        /\ s.protection \in ProtectionStates
        /\ s.bytes.gib \in {0, 90}
        /\ s.bytes.remainder \in {0, GiB - 1}
        /\ s.bytes.remainder < GiB
WarmHygieneNeverClaimsSavings ==
    \A s \in AllSubjects : WarmCheck(s) =>
        /\ Classify(s) \in {"not-assessed", "not-eligible", "excluded"}
        /\ Result(s).savings = 0

MissingTierSubjectNotPriced ==
    /\ Scenario = "missing-tier-subject"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(MissingTierSubject)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[2] = Result(WarmSubject)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = public_result
    /\ publication = <<>>


MissingRequirementsFailClosed ==
    /\ Classify(MissingTierSubject) = "not-assessed"
    /\ MissingTierSubject.tier = "missing-subject"
    /\ Classify(MissingEvidenceSubject) = "not-assessed"
    /\ MissingEvidenceSubject.tier = "missing"
    /\ Classify(PartialEvidenceSubject) = "not-assessed"
    /\ PartialEvidenceSubject.tier = "partial"
    /\ Result(MissingEvidenceSubject).savings = 0
    /\ Result(PartialEvidenceSubject).savings = 0
    /\ Classify(MissingWindowSubject) = "not-assessed"
    /\ Classify(MissingScopeSubject) = "not-assessed"
    /\ Classify(NoSourceSubject) = "not-assessed"
    /\ Classify(WrongSourceSubject) = "not-assessed"
    /\ Result(MissingTierSubject).savings = 0
    /\ Result(MissingEvidenceSubject).savings = 0
    /\ Result(PartialEvidenceSubject).savings = 0
    /\ Result(MissingWindowSubject).savings = 0
    /\ Result(MissingScopeSubject).savings = 0
    /\ Result(NoSourceSubject).savings = 0
    /\ Result(WrongSourceSubject).savings = 0
EligibilityAndHoldAreSeparate ==
    /\ Classify(WarmSubject) = "not-assessed"
    /\ Classify(HoldSubject) = "excluded"
    /\ Result(HoldSubject).exclusion = "legal-hold"
    /\ Classify(UnmatchedSubject) = "not-eligible"
    /\ Classify(WrongKindSubject) = "not-eligible"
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
    /\ publication = <<>>
    /\ public_result.savings = 0
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2 /\ history[1] = Result(WarmSubject)
    /\ history[1].classification = "not-assessed" /\ history[1].savings = 0
    /\ history[2] = Result(HoldSubject)
    /\ history[2].classification = "excluded"
    /\ history[2].exclusion = "legal-hold"
    /\ public_result = history[2] /\ consumer_result = history[2]
    /\ publication = <<>>
FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2 /\ history[1] = Result(MissingWindowSubject)
    /\ history[1].classification = "not-assessed" /\ history[1].savings = 0
    /\ history[2] = Result(MissingScopeSubject)
    /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
    /\ public_result = history[2] /\ consumer_result = history[2]
    /\ publication = <<>>
EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2 /\ history[1] = Result(WrongKindSubject)
    /\ history[1].classification = "not-eligible" /\ history[1].savings = 0
    /\ history[2] = Result(MissingScopeSubject)
    /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
    /\ public_result = history[2] /\ consumer_result = history[2]
    /\ publication = <<>>
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedMissingTierSubject == ~MissingTierSubjectNotPriced

RecoveryActions == {"reset", "complete"}
Restored(subject) ==
    IF subject = MissingTierSubject
        \/ subject = MissingEvidenceSubject
        \/ subject = PartialEvidenceSubject
        \/ subject = MissingWindowSubject
        \/ subject = MissingScopeSubject
        \/ subject = NoSourceSubject
        \/ subject = WrongSourceSubject
    THEN [WarmSubject EXCEPT !.check = subject.check]
    ELSE subject
Recover(subject, action) ==
    IF action = "complete" THEN Result(Restored(subject))
    ELSE [classification |-> "not-assessed", exclusion |-> "none", savings |-> 0,
          subject |-> subject]
RecoveryFailsClosed ==
    \A s \in {MissingTierSubject, MissingEvidenceSubject, PartialEvidenceSubject,
                MissingWindowSubject, MissingScopeSubject, NoSourceSubject, WrongSourceSubject} :
        /\ Recover(s, "reset").classification = "not-assessed"
        /\ Recover(s, "reset").savings = 0

RecoveryCanCompleteAfterEvidenceRestored ==
    /\ Recover(MissingTierSubject, "complete").classification = "not-assessed"
    /\ Recover(MissingTierSubject, "complete").savings = 0
    /\ Recover(MissingEvidenceSubject, "complete").classification = "not-assessed"
    /\ Recover(MissingEvidenceSubject, "complete").savings = 0
    /\ Recover(PartialEvidenceSubject, "complete").classification = "not-assessed"
    /\ Recover(PartialEvidenceSubject, "complete").savings = 0
    /\ Recover(MissingWindowSubject, "complete").classification = "not-assessed"
    /\ Recover(MissingScopeSubject, "complete").classification = "not-assessed"
    /\ Recover(NoSourceSubject, "complete").classification = "not-assessed"
    /\ Recover(WrongSourceSubject, "complete").classification = "not-assessed"
    /\ Recover(MissingTierSubject, "complete").subject = WarmSubject
    /\ Recover(MissingEvidenceSubject, "complete").subject = WarmSubject
    /\ Recover(PartialEvidenceSubject, "complete").subject = WarmSubject
    /\ Recover(MissingWindowSubject, "complete").subject = WarmSubject
    /\ Recover(MissingScopeSubject, "complete").subject = WarmSubject
    /\ Recover(NoSourceSubject, "complete").subject = WarmSubject
    /\ Recover(WrongSourceSubject, "complete").subject = WarmSubject
    /\ Recover(MissingTierSubject, "complete").savings = 0
    /\ Recover(MissingEvidenceSubject, "complete").savings = 0
    /\ Recover(PartialEvidenceSubject, "complete").savings = 0
    /\ Recover(MissingWindowSubject, "complete").savings = 0
    /\ Recover(MissingScopeSubject, "complete").savings = 0
    /\ Recover(NoSourceSubject, "complete").savings = 0
    /\ Recover(WrongSourceSubject, "complete").savings = 0
    /\ Recover(WarmSubject, "complete").classification = "not-assessed"
    /\ Recover(HoldSubject, "complete").classification = "excluded"
    /\ Recover(HoldSubject, "complete").exclusion = "legal-hold"
====
