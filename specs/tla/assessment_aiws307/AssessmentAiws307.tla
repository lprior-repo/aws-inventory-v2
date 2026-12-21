---- MODULE AssessmentAiws307 ----
EXTENDS Naturals, FiniteSets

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
    "missing_observation", "invalid_quantity", "missing_rate"
}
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

Result(id, e) ==
    [id |-> id, subject |-> "bucket", evidence |-> e,
     classification |-> Classify(id, e)]

DefaultEvidence(id) ==
    [kind |-> "s3", scope |-> id, deliveries |-> "zero", reads |-> "zero",
     retained |-> 30, window |-> 14, protected |-> FALSE]

VARIABLES phase, check, evidence, classification, previous, published, recovered_after_conflict
vars == <<phase, check, evidence, classification, previous, published, recovered_after_conflict>>

Init ==
    /\ phase = "ready"
    /\ check = "inventory"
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
    /\ evidence' \in Evidences
    /\ classification' = Classify(check', evidence')
    /\ previous' = published
    /\ published' = {}
    /\ phase' = "assessed"
    /\ recovered_after_conflict' = recovered_after_conflict

Publish ==
    /\ phase = "assessed"
    /\ LET current == Result(check, evidence)
       IN IF \E old \in previous :
                 old.id = current.id /\ old.subject = current.subject /\ old # current
          THEN /\ phase' = "conflict"
               /\ published' = {}
          ELSE /\ phase' = "published"
               /\ published' = {current}
    /\ UNCHANGED <<check, evidence, classification, previous, recovered_after_conflict>>

Reset ==
    /\ phase = "conflict"
    /\ phase' = "ready"
    /\ previous' = {}
    /\ published' = {}
    /\ recovered_after_conflict' = (phase = "conflict")
    /\ UNCHANGED <<check, evidence, classification>>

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
    /\ evidence \in Evidences
    /\ classification \in Classifications \cup {"none"}
    /\ previous \subseteq Results
    /\ published \subseteq Results
    /\ Cardinality(previous) <= 1
    /\ recovered_after_conflict \in BOOLEAN
    /\ Cardinality(published) <= 1

NoPartialOrStalePublication ==
    /\ phase = "assessed" => published = {}
    /\ phase = "conflict" => published = {}
    /\ Cardinality(published) <= 1


InventoryWitness ==
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("inventory", DefaultEvidence("inventory"))}
    /\ classification = NotAssessed("missing_rate")

AnalyticsWitness ==
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"))}
    /\ classification = NotAssessed("missing_rate")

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
    /\ previous = {Result("inventory", DefaultEvidence("inventory"))}
    /\ published = {}
    /\ check = "inventory"
    /\ evidence = MissingScope
    /\ classification = NotAssessed("missing_scope")

AnalyticsAdverseAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("analytics", DefaultEvidence("analytics"))}
    /\ published = {}
    /\ check = "analytics"
    /\ evidence = MissingScope
    /\ classification = NotAssessed("missing_scope")

InventoryActiveAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("inventory", DefaultEvidence("inventory"))}
    /\ published = {}
    /\ check = "inventory"
    /\ evidence = ActiveSignal("inventory")
    /\ classification = NotEligible("active")

AnalyticsActiveAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("analytics", DefaultEvidence("analytics"))}
    /\ published = {}
    /\ check = "analytics"
    /\ evidence = ActiveSignal("analytics")
    /\ classification = NotEligible("active")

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

InventoryRecoveryWitness ==
    /\ phase = "published"
    /\ check = "inventory"
    /\ previous = {}
    /\ published = {Result("inventory", DefaultEvidence("inventory"))}
    /\ classification = NotAssessed("missing_rate")

AnalyticsRecoveryWitness ==
    /\ phase = "published"
    /\ check = "analytics"
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"))}
    /\ classification = NotAssessed("missing_rate")

InventoryAdverseRecoveryWitness ==
    /\ recovered_after_conflict
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("inventory", DefaultEvidence("inventory"))}
    /\ check = "inventory"
    /\ evidence = DefaultEvidence("inventory")
    /\ classification = NotAssessed("missing_rate")

AnalyticsAdverseRecoveryWitness ==
    /\ recovered_after_conflict
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"))}
    /\ check = "analytics"
    /\ evidence = DefaultEvidence("analytics")
    /\ classification = NotAssessed("missing_rate")

NotReachedInventoryRecovery == ~InventoryRecoveryWitness
NotReachedAnalyticsRecovery == ~AnalyticsRecoveryWitness
NotReachedInventoryAdverseRecovery == ~InventoryAdverseRecoveryWitness
NotReachedAnalyticsAdverseRecovery == ~AnalyticsAdverseRecoveryWitness
====
