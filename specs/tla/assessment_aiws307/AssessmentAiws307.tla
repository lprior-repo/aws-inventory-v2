---- MODULE AssessmentAiws307 ----
EXTENDS Naturals, FiniteSets, Sequences

\* Bounded model of the two real ws307 IDs and their consuming boundary.
\* The deployed public assessment has no authoritative rate resolver.
IDs == {"inventory", "analytics"}
Subjects == {"bucket"}
Kinds == {"s3", "other"}
Scopes == {"missing", "inventory", "analytics"}
Signals == {"missing", "invalid", "zero", "active"}
Quantities == {0, 9, 10, 11, 30}
Windows == {0, 13, 14}
Reasons == {
    "missing_scope", "scope_mismatch", "missing_window", "window_mismatch",
    "missing_observation", "invalid_quantity", "missing_rate", "missing_dependency_scope"
}
Sources == {"aws-config://s3-bucket", "s3-inventory://configured-destination"}
RuleVersions == {"1", "2"}
EvidenceReferences == {"reference-a", "reference-b"}
FreshFindingEnvelope == [context |-> "eligible", coverage |-> "fresh",
                         reason |-> "none", observed_at_ms |-> 1,
                         confidence_permille |-> 1000,
                         amount_basis |-> "gross-one-dollar"]
StaleFindingEnvelope == [context |-> "eligible", coverage |-> "stale",
                         reason |-> "stale-window", observed_at_ms |-> 2,
                         confidence_permille |-> 900,
                         amount_basis |-> "gross-one-dollar"]
FindingEnvelopes == {FreshFindingEnvelope, StaleFindingEnvelope}
FindingIdentities == [rule_version: RuleVersions, source: Sources,
                      evidence_reference: EvidenceReferences]
DefaultProvenance == {[rule_version |-> "1", source |-> "aws-config://s3-bucket",
                       evidence_reference |-> "reference-a"]}
NotEligibleReasons == {"unsupported", "protected", "active"}

Evidences == [
    kind: Kinds,
    scope: Scopes,
    deliveries: Signals,
    reads: Signals,
    retained: Quantities,
    window: Windows,
    protected: BOOLEAN
]
Classifications ==
    {[outcome |-> "not_assessed", reason |-> r] : r \in Reasons}
    \cup {[outcome |-> "not_eligible", reason |-> r] : r \in NotEligibleReasons}
Results == [
    id: IDs,
    subject: Subjects,
    period: 0..2,
    provenance: SUBSET FindingIdentities,
    evidence: Evidences,
    classification: Classifications
]

NotAssessed(reason) == [outcome |-> "not_assessed", reason |-> reason]
NotEligible(reason) == [outcome |-> "not_eligible", reason |-> reason]
Signal(id, e) == IF id = "inventory" THEN e.deliveries ELSE e.reads

Classify(id, e) ==
    IF e.kind # "s3" THEN NotEligible("unsupported")
    ELSE IF e.scope = "missing" THEN NotAssessed("missing_scope")
    ELSE IF e.scope # id THEN NotAssessed("scope_mismatch")
    ELSE IF e.window = 0 THEN NotAssessed("missing_window")
    ELSE IF e.window # 14 THEN NotAssessed("window_mismatch")
    ELSE IF e.protected THEN NotEligible("protected")
    ELSE IF Signal(id, e) = "missing" THEN NotAssessed("missing_observation")
    ELSE IF Signal(id, e) = "invalid" THEN NotAssessed("invalid_quantity")
    ELSE IF Signal(id, e) = "active" THEN NotEligible("active")
    ELSE NotAssessed("missing_rate")

Result(id, e, period, provenance) ==
    [id |-> id, subject |-> "bucket", period |-> period, provenance |-> provenance,
     evidence |-> e, classification |-> ConsumerClassification(id, "missing", e)]

ConsumerClassification(id, scope, e) ==
    IF scope = "missing" THEN NotAssessed("missing_dependency_scope")
    ELSE Classify(id, e)

SameConsumerGroup(left, right) ==
    left.subject = right.subject /\ left.id = right.id /\ left.period = right.period

SameFindingIdentity(left, right) ==
    left.identity = right.identity
    /\ left.envelope = right.envelope
    /\ left.evidence = right.evidence

FindingRows == [
    id: IDs,
    subject: Subjects,
    period: 0..2,
    identity: FindingIdentities,
    envelope: FindingEnvelopes,
    evidence: Evidences
]

ConsumerGroupIndexes(batch, id, subject, period) ==
    {index \in 1..Len(batch) :
        batch[index].id = id
        /\ batch[index].subject = subject
        /\ batch[index].period = period}

ConsumerGroupRows(batch, id, subject, period) ==
    {batch[index] : index \in ConsumerGroupIndexes(batch, id, subject, period)}

ConsumerGroupOutcome(batch, id, subject, period) ==
    LET indexes == ConsumerGroupIndexes(batch, id, subject, period)
        rows == ConsumerGroupRows(batch, id, subject, period)
    IN IF Cardinality(indexes) = 0 THEN [status |-> "absent"]
       ELSE IF GroupConflict(rows) THEN
           [status |-> "conflict", distinct_findings |-> Cardinality(rows)]
       ELSE LET finding == CHOOSE row \in rows : TRUE
            IN [status |-> "result",
                period |-> period,
                classification |-> ConsumerClassification(id, "missing", finding.evidence),
                duplicates |-> Cardinality(indexes) - 1]

GroupConflict(findings) ==
    \E left \in findings, right \in findings :
        left # right /\ ~SameFindingIdentity(left, right)

DefaultEvidence(id) ==
    [kind |-> "s3", scope |-> id, deliveries |-> "zero", reads |-> "zero",
     retained |-> 30, window |-> 14, protected |-> FALSE]

VARIABLES phase, check, period, provenance, evidence, classification, previous, published, recovered_after_conflict
vars == <<phase, check, period, provenance, evidence, classification, previous, published, recovered_after_conflict>>

Init ==
    /\ phase = "ready"
    /\ check = "inventory"
    /\ period = 1
    /\ provenance = {[rule_version |-> "1", source |-> "aws-config://s3-bucket",
                      evidence_reference |-> "reference-a"]}
    /\ evidence = DefaultEvidence("inventory")
    /\ classification = "none"
    /\ previous = {}
    /\ published = {}
    /\ recovered_after_conflict = FALSE

\* Assessment clears the current publication before inspecting new evidence.
\* The prior publication is retained only to detect an exact duplicate or conflict.
Assess ==
    /\ phase \in {"ready", "published"}
    /\ check' = IF phase = "published" \/ recovered_after_conflict THEN check
                 ELSE CHOOSE id \in IDs : TRUE
    /\ period' \in 0..2
    /\ evidence' \in Evidences
    /\ provenance' \in SUBSET FindingIdentities
    /\ classification' = ConsumerClassification(check', "missing", evidence')
    /\ previous' = published
    /\ published' = {}
    /\ phase' = "assessed"
    /\ recovered_after_conflict' = recovered_after_conflict

Publish ==
    /\ phase = "assessed"
    /\ LET current == Result(check, evidence, period, provenance)
       IN IF Cardinality(provenance) > 1 \/ \E old \in previous :
                 old.id = current.id /\ old.subject = current.subject
                     /\ old.period = current.period
                     /\ (old.provenance # current.provenance \/ old # current)
          THEN /\ phase' = "conflict"
               /\ published' = {}
          ELSE /\ phase' = "published"
               /\ published' = {current}
    /\ UNCHANGED <<check, period, provenance, evidence, classification, previous, recovered_after_conflict>>

Reset ==
    /\ phase = "conflict"
    /\ phase' = "ready"
    /\ previous' = {}
    /\ published' = {}
    /\ recovered_after_conflict' = (phase = "conflict")
    /\ UNCHANGED <<check, period, provenance, evidence, classification>>

\* Conflict is observable with no partial publication; reset permits a clean
\* recovery attempt without carrying the rejected or prior result forward.
ConflictStutter ==
    /\ phase = "conflict"
    /\ UNCHANGED vars

Next == Assess \/ Publish \/ Reset \/ ConflictStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "assessed", "published", "conflict"}
    /\ check \in IDs
    /\ period \in 0..2
    /\ provenance \in SUBSET FindingIdentities
    /\ evidence \in Evidences
    /\ classification \in Classifications \cup {"none"}
    /\ previous \subseteq Results
    /\ published \subseteq Results
    /\ Cardinality(previous) <= 1
    /\ Cardinality(provenance) <= 2
    /\ recovered_after_conflict \in BOOLEAN
    /\ Cardinality(published) <= 1

NoPartialOrStalePublication ==
    /\ phase = "assessed" => published = {}
    /\ phase = "conflict" => published = {}
    /\ Cardinality(published) <= 1

PeriodScopedOutcomeClassification ==
    /\ Cardinality(published) <= 1
    /\ \A result \in published :
         result.period = period
         /\ result.classification = ConsumerClassification(result.id, "missing", result.evidence)

MultipleFindingConflictHasNoPublication ==
    Cardinality(provenance) > 1 => published = {}


InventoryWitness ==
    /\ ~recovered_after_conflict
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("inventory", DefaultEvidence("inventory"), 1, DefaultProvenance)}
    /\ classification = NotAssessed("missing_dependency_scope")

AnalyticsWitness ==
    /\ ~recovered_after_conflict
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"), 1, DefaultProvenance)}
    /\ classification = NotAssessed("missing_dependency_scope")

MissingScope == [kind |-> "s3", scope |-> "missing", deliveries |-> "zero",
                 reads |-> "zero", retained |-> 30, window |-> 14, protected |-> FALSE]
ActiveSignal(id) ==
    IF id = "inventory" THEN
        [kind |-> "s3", scope |-> id, deliveries |-> "active", reads |-> "zero",
         retained |-> 30, window |-> 14, protected |-> FALSE]
    ELSE
        [kind |-> "s3", scope |-> id, deliveries |-> "zero", reads |-> "active",
         retained |-> 30, window |-> 14, protected |-> FALSE]
AdverseAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("inventory", DefaultEvidence("inventory"), 1, DefaultProvenance)}
    /\ published = {}
    /\ check = "inventory"
    /\ evidence = MissingScope
    /\ classification = NotAssessed("missing_dependency_scope")

AnalyticsAdverseAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("analytics", DefaultEvidence("analytics"), 1, DefaultProvenance)}
    /\ published = {}
    /\ check = "analytics"
    /\ evidence = MissingScope
    /\ classification = NotAssessed("missing_dependency_scope")

InventoryActiveAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("inventory", DefaultEvidence("inventory"), 1, DefaultProvenance)}
    /\ published = {}
    /\ check = "inventory"
    /\ evidence = ActiveSignal("inventory")
    /\ classification = NotAssessed("missing_dependency_scope")

AnalyticsActiveAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("analytics", DefaultEvidence("analytics"), 1, DefaultProvenance)}
    /\ published = {}
    /\ check = "analytics"
    /\ evidence = ActiveSignal("analytics")
    /\ classification = NotAssessed("missing_dependency_scope")

\* Run each negated property separately; every counterexample is a witness.
NotReachedInventory == ~InventoryWitness
NotReachedAnalytics == ~AnalyticsWitness
NotReachedAdverseAfterSuccess == ~AdverseAfterSuccessWitness
NotReachedAnalyticsAdverseAfterSuccess == ~AnalyticsAdverseAfterSuccessWitness
NotReachedInventoryRecovery == ~InventoryRecoveryWitness
NotReachedAnalyticsRecovery == ~AnalyticsRecoveryWitness
NotReachedInventoryAdverseRecovery == ~InventoryAdverseRecoveryWitness
NotReachedAnalyticsAdverseRecovery == ~AnalyticsAdverseRecoveryWitness
NotReachedInventoryActiveAfterSuccess == ~InventoryActiveAfterSuccessWitness
NotReachedAnalyticsActiveAfterSuccess == ~AnalyticsActiveAfterSuccessWitness
NotReachedInventoryDistinctProvenanceConflict == ~InventoryDistinctProvenanceConflictWitness
NotReachedInventoryAdverseRecoveryConflict == ~InventoryAdverseRecoveryConflictWitness
NotReachedInventoryGroupedConflict == ~InventoryGroupedConflictWitness
NotReachedInventoryGroupedDuplicate == ~InventoryGroupedDuplicateWitness
NotReachedInventoryGroupedAdverseRecovery == ~InventoryGroupedAdverseRecoveryWitness
NotReachedInventoryGroupedEnvelopeConflict == ~InventoryGroupedEnvelopeConflictWitness
NotReachedInventoryExactDuplicate == ~InventoryExactDuplicateWitness

InventoryRecoveryWitness ==
    /\ recovered_after_conflict
    /\ phase = "published"
    /\ period = 2
    /\ check = "inventory"
    /\ previous = {}
    /\ published = {Result("inventory", DefaultEvidence("inventory"), 2, DefaultProvenance)}
    /\ classification = NotAssessed("missing_dependency_scope")

AnalyticsRecoveryWitness ==
    /\ recovered_after_conflict
    /\ phase = "published"
    /\ period = 2
    /\ check = "analytics"
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"), 2, DefaultProvenance)}
    /\ classification = NotAssessed("missing_dependency_scope")

InventoryAdverseRecoveryWitness ==
    /\ recovered_after_conflict
    /\ phase = "published"
    /\ period = 1
    /\ previous = {}
    /\ published = {Result("inventory", DefaultEvidence("inventory"), 1, DefaultProvenance)}
    /\ check = "inventory"
    /\ evidence = DefaultEvidence("inventory")
    /\ classification = NotAssessed("missing_dependency_scope")

AnalyticsAdverseRecoveryWitness ==
    /\ recovered_after_conflict
    /\ phase = "published"
    /\ period = 1
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"), 1, DefaultProvenance)}
    /\ check = "analytics"
    /\ evidence = DefaultEvidence("analytics")
    /\ classification = NotAssessed("missing_dependency_scope")

InventoryDistinctProvenanceConflictWitness ==
    /\ ~recovered_after_conflict
    /\ phase = "conflict"
    /\ previous = {}
    /\ published = {}
    /\ check = "inventory"
    /\ period = 1
    /\ provenance = {
        [rule_version |-> "1", source |-> "aws-config://s3-bucket", evidence_reference |-> "reference-a"],
        [rule_version |-> "2", source |-> "s3-inventory://configured-destination", evidence_reference |-> "reference-b"]
    }
    /\ classification = NotAssessed("missing_dependency_scope")

InventoryAdverseRecoveryConflictWitness ==
    /\ recovered_after_conflict
    /\ phase = "conflict"
    /\ previous = {}
    /\ published = {}
    /\ check = "inventory"
    /\ period = 2
    /\ provenance = {
        [rule_version |-> "1", source |-> "aws-config://s3-bucket", evidence_reference |-> "reference-a"],
        [rule_version |-> "2", source |-> "aws-config://s3-bucket", evidence_reference |-> "reference-b"]
    }
    /\ evidence = MissingScope
    /\ classification = NotAssessed("missing_dependency_scope")

InventoryExactDuplicateWitness ==
    /\ phase = "published"
    /\ check = "inventory"
    /\ period = 1
    /\ provenance = {[rule_version |-> "1", source |-> "aws-config://s3-bucket",
                      evidence_reference |-> "reference-a"]}
    /\ previous = {Result("inventory", DefaultEvidence("inventory"), 1, provenance)}
    /\ published = {Result("inventory", DefaultEvidence("inventory"), 1, provenance)}
    /\ classification = NotAssessed("missing_dependency_scope")

InventoryGroupedConflictWitness ==
    LET first == [id |-> "inventory", subject |-> "bucket", period |-> 1,
                  identity |-> CHOOSE item \in FindingIdentities :
                      item.rule_version = "1" /\ item.source = "aws-config://s3-bucket"
                          /\ item.evidence_reference = "reference-a",
                  envelope |-> FreshFindingEnvelope,
                  evidence |-> DefaultEvidence("inventory")]
        second == [id |-> "inventory", subject |-> "bucket", period |-> 1,
                   identity |-> CHOOSE item \in FindingIdentities :
                       item.rule_version = "2" /\ item.source = "aws-config://s3-bucket"
                           /\ item.evidence_reference = "reference-b",
                   envelope |-> FreshFindingEnvelope,
                   evidence |-> DefaultEvidence("inventory")]
    IN ConsumerGroupOutcome(<<first, second>>, "inventory", "bucket", 1).status = "conflict"

InventoryGroupedDuplicateWitness ==
    LET finding == [id |-> "inventory", subject |-> "bucket", period |-> 1,
                    identity |-> CHOOSE item \in FindingIdentities :
                        item.rule_version = "1" /\ item.source = "aws-config://s3-bucket"
                            /\ item.evidence_reference = "reference-a",
                    envelope |-> FreshFindingEnvelope,
                    evidence |-> DefaultEvidence("inventory")]
        outcome == ConsumerGroupOutcome(<<finding, finding>>, "inventory", "bucket", 1)
    IN outcome.status = "result"
       /\ outcome.period = 1
       /\ outcome.duplicates = 1
       /\ outcome.classification = NotAssessed("missing_dependency_scope")
       /\ Cardinality(ConsumerGroupRows(<<finding, finding>>, "inventory", "bucket", 1)) = 1

InventoryGroupedEnvelopeConflictWitness ==
    LET identity == CHOOSE item \in FindingIdentities :
            item.rule_version = "1" /\ item.source = "aws-config://s3-bucket"
                /\ item.evidence_reference = "reference-a"
        first == [id |-> "inventory", subject |-> "bucket", period |-> 1,
                  identity |-> identity, envelope |-> FreshFindingEnvelope,
                  evidence |-> DefaultEvidence("inventory")]
        second == [id |-> "inventory", subject |-> "bucket", period |-> 1,
                   identity |-> identity, envelope |-> StaleFindingEnvelope,
                   evidence |-> DefaultEvidence("inventory")]
        outcome == ConsumerGroupOutcome(<<first, second>>, "inventory", "bucket", 1)
    IN outcome.status = "conflict" /\ outcome.distinct_findings = 2

InventoryGroupedAdverseRecoveryWitness ==
    LET first == [id |-> "inventory", subject |-> "bucket", period |-> 1,
                  identity |-> CHOOSE item \in FindingIdentities :
                      item.rule_version = "1" /\ item.source = "aws-config://s3-bucket"
                          /\ item.evidence_reference = "reference-a",
                  envelope |-> FreshFindingEnvelope,
                  evidence |-> MissingScope]
        second == [id |-> "inventory", subject |-> "bucket", period |-> 1,
                   identity |-> CHOOSE item \in FindingIdentities :
                       item.rule_version = "2" /\ item.source = "aws-config://s3-bucket"
                           /\ item.evidence_reference = "reference-b",
                   envelope |-> FreshFindingEnvelope,
                   evidence |-> MissingScope]
        outcome == ConsumerGroupOutcome(<<first, second>>, "inventory", "bucket", 1)
    IN recovered_after_conflict
       /\ phase = "conflict"
       /\ previous = {}
       /\ published = {}
       /\ check = "inventory"
       /\ period = 1
       /\ evidence = MissingScope
       /\ classification = NotAssessed("missing_dependency_scope")
       /\ outcome.status = "conflict"
       /\ outcome.distinct_findings = 2
       /\ outcome.period = 1
       /\ outcome.classification = NotAssessed("missing_dependency_scope")

====
