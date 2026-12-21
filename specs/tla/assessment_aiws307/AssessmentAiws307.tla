---- MODULE AssessmentAiws307 ----
EXTENDS Naturals, FiniteSets

\* Bounded model of the two real ws307 IDs and their consuming boundary.
\* Quantities and rates are finite, so the pricing multiply cannot overflow.
IDs == {"inventory", "analytics"}
Subjects == {"bucket"}
Kinds == {"s3", "other"}
Scopes == {"missing", "inventory", "analytics"}
Signals == {"missing", "invalid", "zero", "active"}
Quantities == {0, 9, 10, 11, 30}
Windows == {0, 13, 14}
NumericRates == 0..2
Rates == {"missing"} \cup NumericRates
Reasons == {
    "missing_scope", "scope_mismatch", "missing_window", "window_mismatch",
    "missing_observation", "invalid_quantity", "missing_rate"
}
NotEligibleReasons == {"unsupported", "protected", "active"}
Savings == {0, 9, 10, 11, 18, 20, 22, 30, 60}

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
    {[outcome |-> "priced", savings |-> n] : n \in Savings}
    \cup {[outcome |-> "below", savings |-> n] : n \in Savings}
    \cup {[outcome |-> "not_assessed", reason |-> r] : r \in Reasons}
    \cup {[outcome |-> "not_eligible", reason |-> r] : r \in NotEligibleReasons}
Results == [
    id: IDs,
    subject: Subjects,
    evidence: Evidences,
    rate: Rates,
    classification: Classifications
]

NotAssessed(reason) == [outcome |-> "not_assessed", reason |-> reason]
NotEligible(reason) == [outcome |-> "not_eligible", reason |-> reason]
Signal(id, e) == IF id = "inventory" THEN e.deliveries ELSE e.reads

Classify(id, e, rate) ==
    IF e.kind # "s3" THEN NotEligible("unsupported")
    ELSE IF e.scope = "missing" THEN NotAssessed("missing_scope")
    ELSE IF e.scope # id THEN NotAssessed("scope_mismatch")
    ELSE IF e.window = 0 THEN NotAssessed("missing_window")
    ELSE IF e.window # 14 THEN NotAssessed("window_mismatch")
    ELSE IF e.protected THEN NotEligible("protected")
    ELSE IF Signal(id, e) = "missing" THEN NotAssessed("missing_observation")
    ELSE IF Signal(id, e) = "invalid" THEN NotAssessed("invalid_quantity")
    ELSE IF Signal(id, e) = "active" THEN NotEligible("active")
    ELSE IF rate = "missing" THEN NotAssessed("missing_rate")
    ELSE
        LET savings == e.retained * rate
        IN IF savings > 0 /\ savings >= 10
           THEN [outcome |-> "priced", savings |-> savings]
           ELSE [outcome |-> "below", savings |-> savings]

Result(id, e, rate) ==
    [id |-> id, subject |-> "bucket", evidence |-> e, rate |-> rate,
     classification |-> Classify(id, e, rate)]

DefaultEvidence(id) ==
    [kind |-> "s3", scope |-> id, deliveries |-> "zero", reads |-> "zero",
     retained |-> 30, window |-> 14, protected |-> FALSE]

VARIABLES phase, check, evidence, rate, classification, previous, published, recovered_after_conflict
vars == <<phase, check, evidence, rate, classification, previous, published, recovered_after_conflict>>

Init ==
    /\ phase = "ready"
    /\ check = "inventory"
    /\ evidence = DefaultEvidence("inventory")
    /\ rate = "missing"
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
    /\ rate' \in Rates
    /\ classification' = Classify(check', evidence', rate')
    /\ previous' = published
    /\ published' = {}
    /\ phase' = "assessed"
    /\ recovered_after_conflict' = recovered_after_conflict

Publish ==
    /\ phase = "assessed"
    /\ LET current == Result(check, evidence, rate)
       IN IF \E old \in previous :
                 old.id = current.id /\ old.subject = current.subject /\ old # current
          THEN /\ phase' = "conflict"
               /\ published' = {}
          ELSE /\ phase' = "published"
               /\ published' = {current}
    /\ UNCHANGED <<check, evidence, rate, classification, previous, recovered_after_conflict>>

Reset ==
    /\ phase = "conflict"
    /\ phase' = "ready"
    /\ previous' = {}
    /\ published' = {}
    /\ recovered_after_conflict' = (phase = "conflict")
    /\ UNCHANGED <<check, evidence, rate, classification>>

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
    /\ rate \in Rates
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

PricedOnlyWithProvenComponent ==
    \A result \in published :
        result.classification.outcome = "priced" =>
            /\ result.evidence.kind = "s3"
            /\ result.evidence.scope = result.id
            /\ result.evidence.window = 14
            /\ ~result.evidence.protected
            /\ Signal(result.id, result.evidence) = "zero"
            /\ result.rate \in NumericRates
            /\ result.classification.savings = result.evidence.retained * result.rate
            /\ result.classification.savings >= 10

UnknownAndActiveHaveNoSavings ==
    \A result \in published :
        result.classification.outcome \in {"not_assessed", "not_eligible"}
        => "savings" \notin DOMAIN (result.classification)

InventoryWitness ==
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("inventory", DefaultEvidence("inventory"), 2)}
    /\ classification = [outcome |-> "priced", savings |-> 60]

AnalyticsWitness ==
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"), 2)}
    /\ classification = [outcome |-> "priced", savings |-> 60]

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
    /\ previous = {Result("inventory", DefaultEvidence("inventory"), 2)}
    /\ published = {}
    /\ check = "inventory"
    /\ evidence = MissingScope
    /\ classification = NotAssessed("missing_scope")

AnalyticsAdverseAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("analytics", DefaultEvidence("analytics"), 2)}
    /\ published = {}
    /\ check = "analytics"
    /\ evidence = MissingScope
    /\ classification = NotAssessed("missing_scope")

InventoryActiveAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("inventory", DefaultEvidence("inventory"), 2)}
    /\ published = {}
    /\ check = "inventory"
    /\ evidence = ActiveSignal("inventory")
    /\ classification = NotEligible("active")

AnalyticsActiveAfterSuccessWitness ==
    /\ phase = "conflict"
    /\ previous = {Result("analytics", DefaultEvidence("analytics"), 2)}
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
    /\ published = {Result("inventory", DefaultEvidence("inventory"), 2)}
    /\ classification = [outcome |-> "priced", savings |-> 60]

AnalyticsRecoveryWitness ==
    /\ phase = "published"
    /\ check = "analytics"
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"), 2)}
    /\ classification = [outcome |-> "priced", savings |-> 60]

InventoryAdverseRecoveryWitness ==
    /\ recovered_after_conflict
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("inventory", DefaultEvidence("inventory"), 2)}
    /\ check = "inventory"
    /\ evidence = DefaultEvidence("inventory")
    /\ classification = [outcome |-> "priced", savings |-> 60]

AnalyticsAdverseRecoveryWitness ==
    /\ recovered_after_conflict
    /\ phase = "published"
    /\ previous = {}
    /\ published = {Result("analytics", DefaultEvidence("analytics"), 2)}
    /\ check = "analytics"
    /\ evidence = DefaultEvidence("analytics")
    /\ classification = [outcome |-> "priced", savings |-> 60]

NotReachedInventoryRecovery == ~InventoryRecoveryWitness
NotReachedAnalyticsRecovery == ~AnalyticsRecoveryWitness
NotReachedInventoryAdverseRecovery == ~InventoryAdverseRecoveryWitness
NotReachedAnalyticsAdverseRecovery == ~AnalyticsAdverseRecoveryWitness
====
