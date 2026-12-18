---- MODULE AssessmentAir16 ----
EXTENDS Naturals, TLC

CONSTANT PageLimit
ASSUME PageLimit = 2

VARIABLES phase, selected, coverage, rejected, rejectedEvidence, rows, pages, documentStatus, published,
    failedBeforeRecovery, failureCause, recoveredFromPageLimit
vars == <<phase, selected, coverage, rejected, rejectedEvidence, rows, pages, documentStatus, published,
    failedBeforeRecovery, failureCause, recoveredFromPageLimit>>

SelectedSections == {"none", "inventory"}
Statuses == {"empty-selection", "empty-result", "complete", "partial", "failed"}
FailureCauses == {"none", "input", "page-limit", "publication"}

StatusFor(selection, sectionCoverage, rowCount, hasRejectedEvidence) ==
    IF hasRejectedEvidence THEN "failed"
    ELSE IF selection = "none" THEN "empty-selection"
    ELSE IF sectionCoverage = "unavailable" THEN "failed"
    ELSE IF sectionCoverage # "complete" THEN "partial"
    ELSE IF rowCount = 0 THEN "empty-result"
    ELSE "complete"

Init ==
    /\ phase = "new"
    /\ selected = "none"
    /\ coverage = "unknown"
    /\ rejected = FALSE
    /\ rejectedEvidence = FALSE
    /\ rows = 0
    /\ pages = 0
    /\ documentStatus = "empty-selection"
    /\ published = FALSE
    /\ failedBeforeRecovery = FALSE
    /\ failureCause = "none"
    /\ recoveredFromPageLimit = FALSE

SelectComplete ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 1
    /\ pages' = 1
    /\ documentStatus' = StatusFor("inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectEmpty ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "none"
    /\ coverage' = "unknown"
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor("none", "unknown", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectEmptyResult ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor("inventory", "complete", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectPartial ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "partial"
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor("inventory", "partial", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

RejectSelectedEvidence ==
    /\ phase = "selected"
    /\ selected = "inventory"
    /\ rejectedEvidence' = TRUE
    /\ documentStatus' = StatusFor(selected, coverage, rows, TRUE)
    /\ UNCHANGED <<phase, selected, coverage, rejected, rows, pages, published,
        failedBeforeRecovery, failureCause, recoveredFromPageLimit>>

SelectUnavailable ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "unavailable"
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor("inventory", "unavailable", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectOverLimit ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ rejected' = FALSE
    /\ rows' = 1
    /\ pages' = PageLimit + 1
    /\ rejectedEvidence' = FALSE
    /\ documentStatus' = StatusFor("inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectOverLimitForRecovery ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ rejected' = FALSE
    /\ rows' = 1
    /\ pages' = PageLimit + 1
    /\ rejectedEvidence' = FALSE
    /\ documentStatus' = StatusFor("inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

PageLimitRejectForRecovery ==
    /\ phase = "selected"
    /\ pages = PageLimit + 1
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ rejected' = TRUE
    /\ documentStatus' = documentStatus
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "page-limit"
    /\ recoveredFromPageLimit' = FALSE
    /\ UNCHANGED <<selected, coverage, rejectedEvidence, rows, pages>>

RejectInput ==
    /\ phase = "new"
    /\ phase' = "rejected"
    /\ selected' = selected
    /\ coverage' = coverage
    /\ rejected' = TRUE
    /\ rejectedEvidence' = rejectedEvidence
    /\ rows' = rows
    /\ pages' = pages
    /\ documentStatus' = documentStatus
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "input"
    /\ recoveredFromPageLimit' = FALSE

Render ==
    /\ phase = "selected"
    /\ pages \in 1..PageLimit
    /\ phase' = "rendered"
    /\ UNCHANGED <<selected, coverage, rejected, rejectedEvidence, rows, pages, documentStatus, published,
        failedBeforeRecovery, failureCause, recoveredFromPageLimit>>

PageLimitReject ==
    /\ phase = "selected"
    /\ pages = PageLimit + 1
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ rejected' = TRUE
    /\ documentStatus' = documentStatus
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "page-limit"
    /\ recoveredFromPageLimit' = FALSE
    /\ UNCHANGED <<selected, coverage, rejectedEvidence, rows, pages>>

PublicationReject ==
    /\ phase = "rendered"
    /\ phase' = "rejected"
    /\ rejected' = TRUE
    /\ documentStatus' = documentStatus
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "publication"
    /\ recoveredFromPageLimit' = FALSE
    /\ UNCHANGED <<selected, coverage, rejectedEvidence, rows, pages>>

RecoverAfterRejection ==
    /\ phase = "rejected"
    /\ rejected = TRUE
    /\ published = FALSE
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ rejected' = FALSE
    /\ rows' = 1
    /\ pages' = 1
    /\ documentStatus' = StatusFor("inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = TRUE
    /\ recoveredFromPageLimit' = (failureCause = "page-limit")
    /\ failureCause' = "none"
    /\ rejectedEvidence' = FALSE

Publish ==
    /\ phase = "rendered"
    /\ documentStatus \in Statuses
    /\ phase' = "published"
    /\ published' = TRUE
    /\ failedBeforeRecovery' = failedBeforeRecovery
    /\ UNCHANGED <<selected, coverage, rejected, rejectedEvidence, rows, pages, documentStatus, failureCause,
        recoveredFromPageLimit>>

TerminalStutter ==
    /\ phase \in {"published", "rejected"}
    /\ UNCHANGED vars

Next == SelectComplete \/ SelectEmpty \/ SelectEmptyResult \/ SelectPartial \/ SelectUnavailable \/ SelectOverLimit
    \/ RejectSelectedEvidence
    \/ SelectOverLimitForRecovery \/ RejectInput \/ Render \/ PageLimitReject \/ PageLimitRejectForRecovery
    \/ PublicationReject \/ RecoverAfterRejection \/ Publish \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"new", "selected", "rendered", "published", "rejected"}
    /\ selected \in SelectedSections
    /\ coverage \in {"unknown", "complete", "partial", "unavailable"}
    /\ rejected \in BOOLEAN
    /\ rejectedEvidence \in BOOLEAN
    /\ rows \in 0..1
    /\ pages \in 0..(PageLimit + 1)
    /\ documentStatus \in Statuses
    /\ published \in BOOLEAN
    /\ failedBeforeRecovery \in BOOLEAN
    /\ failureCause \in FailureCauses
    /\ recoveredFromPageLimit \in BOOLEAN

StatusMatchesInputs == documentStatus = StatusFor(selected, coverage, rows, rejectedEvidence)
FailureNeverPublishes == rejected => ~published
FailureStatusReflectsUnavailableEvidence == documentStatus = "failed" => coverage = "unavailable" \/ rejectedEvidence
UnavailableSectionStatusIsFailed == coverage = "unavailable" =>
    documentStatus = "failed"
PublishedOnlyRendered == published => phase = "published"
PageCountBounded == published => pages <= PageLimit
NoFalseComplete == documentStatus = "complete" =>
    selected = "inventory" /\ coverage = "complete" /\ rows > 0

ValidRecoveryAfterFailure ==
    phase = "published" /\ published /\ selected = "inventory"
    /\ coverage = "complete" /\ documentStatus = "complete" /\ ~rejected
ValidFailureRecovery == ValidRecoveryAfterFailure /\ failedBeforeRecovery
ValidPageLimitRecovery == ValidFailureRecovery /\ recoveredFromPageLimit
RejectedEvidenceStatusWitness ==
    phase = "selected" /\ selected = "inventory" /\ coverage = "complete"
    /\ rejectedEvidence /\ documentStatus = "failed" /\ ~rejected /\ ~published
ValidPartialStatus ==
    phase = "published" /\ selected = "inventory" /\ coverage = "partial"
    /\ documentStatus = "partial" /\ published /\ ~rejected
UnavailableSelectionPublishedFailed ==
    phase = "published" /\ selected = "inventory" /\ coverage = "unavailable"
    /\ documentStatus = "failed" /\ published /\ ~rejected

ValidAdverse ==
    (phase = "published" /\ documentStatus = "partial" /\ published)
    \/ (phase = "published" /\ documentStatus = "failed" /\ published /\ rejectedEvidence)
    \/ (phase = "rejected" /\ ~published)
ValidBoundary ==
    (phase = "published" /\ documentStatus = "empty-selection" /\ published)
    \/ (phase = "published" /\ documentStatus = "empty-result" /\ published)
PageLimitRejectWitness ==
    phase = "rejected" /\ rejected /\ pages = PageLimit + 1
    /\ documentStatus = "complete" /\ ~published

NotReachedRejectedEvidenceStatus == ~RejectedEvidenceStatusWitness
NotReachedPartialStatus == ~ValidPartialStatus
NotReachedUnavailableStatus == ~UnavailableSelectionPublishedFailed
NotReachedComplete == ~ValidRecoveryAfterFailure
NotReachedFailureRecovery == ~ValidFailureRecovery
NotReachedPageLimitRecovery == ~ValidPageLimitRecovery
NotReachedAdverse == ~ValidAdverse
NotReachedBoundary == ~ValidBoundary
NotReachedPageLimitReject == ~PageLimitRejectWitness
====
