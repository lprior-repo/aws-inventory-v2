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
    Empty0,
    ObservationSweep0,
    ScopeSweep0,
    Bound0

Eligibility == {"eligible", "default"}
Deployments == {"deployed", "excluded", "unknown", "missing"}
Coverage == {"complete", "partial", "failed", "unobserved"}
ScopeCoverage == {"complete", "partial", "inaccessible", "unsupported", "failed", "unobserved"}
Targets == {"happy", "adverse", "edge", "recovery", "mismatch", "unbound", "mismatch-recovery", "excluded", "failed", "stale", "unknown", "default"}
Phases == {"ready", "evaluated", "recovered"}
Results == {"none", "finding", "unknown"}
Reasons == {"none", "ineligible", "deployment", "identity", "source", "scope", "field_partial", "field_failed", "field_unobserved", "stale", "present", "unbound", "sweep_mismatch", "excluded", "unknown_deployment"}

VARIABLES eligible, deployment, identity, source, scope, field, fresh, empty, observationSweep, scopeSweep, bound, rejected, recovered, mismatchRejected, phase, result, reason
vars == <<eligible, deployment, identity, source, scope, field, fresh, empty, observationSweep, scopeSweep, bound, rejected, recovered, mismatchRejected, phase, result, reason>>

Init ==
    /\ eligible = Eligible0
    /\ deployment = Deployment0
    /\ identity = Identity0
    /\ source = Source0
    /\ scope = Scope0
    /\ field = Field0
    /\ fresh = Fresh0
    /\ empty = Empty0
    /\ observationSweep = ObservationSweep0
    /\ scopeSweep = ScopeSweep0
    /\ bound = Bound0
    /\ rejected = FALSE
    /\ recovered = FALSE
    /\ mismatchRejected = FALSE
    /\ phase = "ready"
    /\ result = "none"
    /\ reason = "none"

FailureReason ==
    IF eligible # "eligible" THEN "ineligible"
    ELSE IF deployment = "excluded" THEN "excluded"
    ELSE IF deployment # "deployed" THEN "unknown_deployment"
    ELSE IF ~identity THEN "identity"
    ELSE IF ~source THEN "source"
    ELSE IF scope # "complete" THEN "scope"
    ELSE IF field = "partial" THEN "field_partial"
    ELSE IF field = "failed" THEN "field_failed"
    ELSE IF field = "unobserved" THEN "field_unobserved"
    ELSE IF ~fresh THEN "stale"
    ELSE IF ~empty THEN "present"
    ELSE IF ~bound THEN "unbound"
    ELSE IF observationSweep # scopeSweep THEN "sweep_mismatch"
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
    /\ bound
    /\ observationSweep = scopeSweep

Evaluate ==
    /\ phase = "ready"
    /\ phase' = "evaluated"
    /\ result' = IF CanFind THEN "finding" ELSE "unknown"
    /\ reason' = IF CanFind THEN "none" ELSE FailureReason
    /\ rejected' = IF CanFind THEN rejected ELSE TRUE
    /\ mismatchRejected' = IF Target = "mismatch-recovery" /\ ~CanFind /\ FailureReason = "sweep_mismatch" THEN TRUE ELSE mismatchRejected
    /\ UNCHANGED <<eligible, deployment, identity, source, scope, field, fresh, empty, observationSweep, scopeSweep, bound, recovered>>

Refresh ==
    /\ Target \in {"recovery", "mismatch-recovery"}
    /\ phase = "evaluated"
    /\ result = "unknown"
    /\ (Target # "mismatch-recovery" \/ (mismatchRejected /\ reason = "sweep_mismatch"))
    /\ eligible' = "eligible"
    /\ deployment' = "deployed"
    /\ identity' = TRUE
    /\ source' = TRUE
    /\ scope' = "complete"
    /\ field' = "complete"
    /\ fresh' = TRUE
    /\ empty' = TRUE
    /\ observationSweep' = "recovered"
    /\ scopeSweep' = "recovered"
    /\ bound' = TRUE
    /\ recovered' = TRUE
    /\ phase' = "recovered"
    /\ result' = "none"
    /\ reason' = "none"
    /\ UNCHANGED <<rejected, mismatchRejected>>

Reevaluate ==
    /\ phase = "recovered"
    /\ phase' = "evaluated"
    /\ result' = IF CanFind THEN "finding" ELSE "unknown"
    /\ reason' = IF CanFind THEN "none" ELSE FailureReason
    /\ rejected' = IF CanFind THEN rejected ELSE TRUE
    /\ UNCHANGED <<eligible, deployment, identity, source, scope, field, fresh, empty, observationSweep, scopeSweep, bound, recovered, mismatchRejected>>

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
    /\ ObservationSweep0 \in {"sweep-a", "sweep-b", "recovered"}
    /\ ScopeSweep0 \in {"sweep-a", "sweep-b", "recovered"}
    /\ Bound0 \in BOOLEAN
    /\ eligible \in Eligibility
    /\ deployment \in Deployments
    /\ identity \in BOOLEAN
    /\ source \in BOOLEAN
    /\ scope \in ScopeCoverage
    /\ field \in Coverage
    /\ fresh \in BOOLEAN
    /\ empty \in BOOLEAN
    /\ observationSweep \in {"sweep-a", "sweep-b", "recovered"}
    /\ scopeSweep \in {"sweep-a", "sweep-b", "recovered"}
    /\ bound \in BOOLEAN
    /\ rejected \in BOOLEAN
    /\ recovered \in BOOLEAN
    /\ mismatchRejected \in BOOLEAN
    /\ phase \in Phases
    /\ result \in Results
    /\ reason \in Reasons

NoUnverifiedFinding == result = "finding" => (CanFind /\ reason = "none")
ReasonIsGrounded == result = "unknown" => reason = FailureReason
NoIncompleteFinding == result = "finding" => (eligible = "eligible" /\ deployment = "deployed" /\ identity /\ source /\ scope = "complete" /\ field = "complete" /\ fresh /\ empty /\ bound /\ observationSweep = scopeSweep)
NoSuccessWithoutFreshCompleteField == result = "finding" => (scope = "complete" /\ field = "complete" /\ fresh /\ bound /\ observationSweep = scopeSweep)
NoStaleSuccessAfterReject == result = "finding" => (~rejected \/ (recovered /\ CanFind /\ reason = "none"))
NotReachedHappy == Target # "happy" \/ (phase # "evaluated" \/ result # "finding" \/ reason # "none")
NotReachedAdverse == Target # "adverse" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "field_partial")
NotReachedEdge == Target # "edge" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "scope")
NotReachedRecovery == Target # "recovery" \/ (phase # "evaluated" \/ result # "finding" \/ ~recovered \/ reason # "none")
NotReachedMismatchRecovery == Target # "mismatch-recovery" \/ (phase # "evaluated" \/ result # "finding" \/ ~recovered \/ reason # "none")
NoSuccessfulPartial == result = "finding" => field = "complete"
NoSuccessfulUnknownScope == result = "finding" => scope = "complete"
NoSuccessfulMismatchedSweep == result = "finding" => (bound /\ observationSweep = scopeSweep)
MismatchRecoveryUsesRejectedEvidence == Target # "mismatch-recovery" \/ (recovered => mismatchRejected)
ProvenanceFailureIsDenied == (phase = "evaluated" /\ (bound = FALSE \/ observationSweep # scopeSweep)) => (result = "unknown" /\ (reason = "unbound" \/ reason = "sweep_mismatch") /\ rejected)
NotReachedMismatch == Target # "mismatch" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "sweep_mismatch")
NotReachedUnbound == Target # "unbound" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "unbound")
NotReachedExcluded == Target # "excluded" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "excluded")
NotReachedFailed == Target # "failed" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "field_failed")
NotReachedStale == Target # "stale" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "stale")
NotReachedUnknownDeployment == Target # "unknown" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "unknown_deployment")
NotReachedDefault == Target # "default" \/ (phase # "evaluated" \/ result # "unknown" \/ ~rejected \/ reason # "ineligible")
Safety == TypeOK /\ NoUnverifiedFinding /\ NoIncompleteFinding /\ NoStaleSuccessAfterReject /\ ReasonIsGrounded /\ NoSuccessfulPartial /\ NoSuccessfulUnknownScope /\ NoSuccessfulMismatchedSweep /\ ProvenanceFailureIsDenied /\ MismatchRecoveryUsesRejectedEvidence
====
