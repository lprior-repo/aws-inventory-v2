---- MODULE AssessmentAie01 ----
EXTENDS FiniteSets

CONSTANTS
    Target,
    Eligible0,
    Deployment0,
    Identity0,
    Source0,
    Scope0,
    Field0,
    Fresh0,
    Empty0

Eligibility == {"eligible", "default"}
Deployments == {"deployed", "excluded", "unknown", "missing"}
Coverage == {"complete", "partial", "failed", "unobserved"}
ScopeCoverage == {"complete", "partial", "inaccessible", "unsupported", "failed", "unobserved"}
Targets == {"happy", "adverse", "edge", "recovery"}
Phases == {"ready", "evaluated", "recovered"}
Results == {"none", "finding", "unknown"}
Reasons == {"none", "ineligible", "deployment", "identity", "source", "scope", "field_partial", "field_failed", "field_unobserved", "stale", "present"}

VARIABLES eligible, deployment, identity, source, scope, field, fresh, empty, rejected, recovered, phase, result, reason
vars == <<eligible, deployment, identity, source, scope, field, fresh, empty, rejected, recovered, phase, result, reason>>

Init ==
    /\ eligible = Eligible0
    /\ deployment = Deployment0
    /\ identity = Identity0
    /\ source = Source0
    /\ scope = Scope0
    /\ field = Field0
    /\ fresh = Fresh0
    /\ empty = Empty0
    /\ rejected = FALSE
    /\ recovered = FALSE
    /\ phase = "ready"
    /\ result = "none"
    /\ reason = "none"

FailureReason ==
    IF eligible # "eligible" THEN "ineligible"
    ELSE IF deployment # "deployed" THEN "deployment"
    ELSE IF ~identity THEN "identity"
    ELSE IF ~source THEN "source"
    ELSE IF scope # "complete" THEN "scope"
    ELSE IF field = "partial" THEN "field_partial"
    ELSE IF field = "failed" THEN "field_failed"
    ELSE IF field = "unobserved" THEN "field_unobserved"
    ELSE IF ~fresh THEN "stale"
    ELSE IF ~empty THEN "present"
    ELSE "none"

CanFind ==
    /\ eligible = "eligible"
    /\ deployment = "deployed"
    /\ identity
    /\ source
    /\ scope = "complete"
    /\ field = "complete"
    /\ fresh
    /\ empty

Evaluate ==
    /\ phase = "ready"
    /\ phase' = "evaluated"
    /\ result' = IF CanFind THEN "finding" ELSE "unknown"
    /\ reason' = IF CanFind THEN "none" ELSE FailureReason
    /\ rejected' = IF CanFind THEN rejected ELSE TRUE
    /\ UNCHANGED <<eligible, deployment, identity, source, scope, field, fresh, empty, recovered>>

Refresh ==
    /\ Target = "recovery"
    /\ phase = "evaluated"
    /\ result = "unknown"
    /\ eligible' = "eligible"
    /\ deployment' = "deployed"
    /\ identity' = TRUE
    /\ source' = TRUE
    /\ scope' = "complete"
    /\ field' = "complete"
    /\ fresh' = TRUE
    /\ empty' = TRUE
    /\ recovered' = TRUE
    /\ phase' = "recovered"
    /\ result' = "none"
    /\ reason' = "none"
    /\ UNCHANGED rejected

Reevaluate ==
    /\ phase = "recovered"
    /\ phase' = "evaluated"
    /\ result' = IF CanFind THEN "finding" ELSE "unknown"
    /\ reason' = IF CanFind THEN "none" ELSE FailureReason
    /\ rejected' = IF CanFind THEN rejected ELSE TRUE
    /\ UNCHANGED <<eligible, deployment, identity, source, scope, field, fresh, empty, recovered>>

Terminal ==
    /\ phase = "evaluated"
    /\ (Target # "recovery" \/ recovered)
    /\ UNCHANGED vars

Next == Evaluate \/ Refresh \/ Reevaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Target \in Targets
    /\ Eligible0 \in Eligibility
    /\ Deployment0 \in Deployments
    /\ Identity0 \in BOOLEAN
    /\ Source0 \in BOOLEAN
    /\ Scope0 \in ScopeCoverage
    /\ Field0 \in Coverage
    /\ Fresh0 \in BOOLEAN
    /\ Empty0 \in BOOLEAN
    /\ eligible \in Eligibility
    /\ deployment \in Deployments
    /\ identity \in BOOLEAN
    /\ source \in BOOLEAN
    /\ scope \in ScopeCoverage
    /\ field \in Coverage
    /\ fresh \in BOOLEAN
    /\ empty \in BOOLEAN
    /\ rejected \in BOOLEAN
    /\ recovered \in BOOLEAN
    /\ phase \in Phases
    /\ result \in Results
    /\ reason \in Reasons

NoUnverifiedFinding == result = "finding" => (CanFind /\ reason = "none")
ReasonIsGrounded == result = "unknown" => reason = FailureReason
NoIncompleteFinding == result = "finding" => (eligible = "eligible" /\ deployment = "deployed" /\ identity /\ source /\ scope = "complete" /\ field = "complete" /\ fresh /\ empty)
NoSuccessWithoutFreshCompleteField == result = "finding" => (scope = "complete" /\ field = "complete" /\ fresh)
NoStaleSuccessAfterReject == result = "finding" => (~rejected \/ (recovered /\ CanFind /\ reason = "none"))
NotReachedHappy == Target # "happy" \/ (phase # "evaluated" \/ result # "finding" \/ reason # "none")
NotReachedAdverse == Target # "adverse" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "field_partial")
NotReachedEdge == Target # "edge" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "scope")
NotReachedRecovery == Target # "recovery" \/ (phase # "evaluated" \/ result # "finding" \/ ~recovered \/ reason # "none")
NoSuccessfulPartial == result = "finding" => field = "complete"
NoSuccessfulUnknownScope == result = "finding" => scope = "complete"
Safety == TypeOK /\ NoUnverifiedFinding /\ NoIncompleteFinding /\ NoStaleSuccessAfterReject /\ ReasonIsGrounded /\ NoSuccessfulPartial /\ NoSuccessfulUnknownScope
====
