---- MODULE AssessmentAir16 ----
EXTENDS Naturals, TLC

CONSTANT PageLimit
ASSUME PageLimit = 2

VARIABLES phase, selected, coverage, hasAssessmentData, presentationMatchesView, actionPlanMatchesView, rejected, rejectedEvidence, rows, pages, documentStatus, published,
    failedBeforeRecovery, failureCause, recoveredFromPageLimit
vars == <<phase, selected, coverage, hasAssessmentData, presentationMatchesView, actionPlanMatchesView, rejected, rejectedEvidence, rows, pages, documentStatus, published,
    failedBeforeRecovery, failureCause, recoveredFromPageLimit>>

SelectedSections == {"none", "inventory"}
Statuses == {"no-data", "empty-selection", "empty-result", "complete", "partial", "failed"}
FailureCauses == {"none", "input", "page-limit", "publication", "stale-presentation", "stale-action-plan"}

StatusFor(assessmentHasData, selection, sectionCoverage, rowCount, hasRejectedEvidence) ==
    IF hasRejectedEvidence THEN "failed"
    ELSE IF ~assessmentHasData THEN "no-data"
    ELSE IF selection = "none" THEN "empty-selection"
    ELSE IF sectionCoverage = "unavailable" THEN "failed"
    ELSE IF sectionCoverage # "complete" THEN "partial"
    ELSE IF rowCount = 0 THEN "empty-result"
    ELSE "complete"

Init ==
    /\ phase = "new"
    /\ selected = "none"
    /\ coverage = "unknown"
    /\ hasAssessmentData = FALSE
    /\ presentationMatchesView = TRUE
    /\ actionPlanMatchesView = TRUE
    /\ rejected = FALSE
    /\ rejectedEvidence = FALSE
    /\ rows = 0
    /\ pages = 0
    /\ documentStatus = "no-data"
    /\ published = FALSE
    /\ failedBeforeRecovery = FALSE
    /\ failureCause = "none"
    /\ recoveredFromPageLimit = FALSE

SelectNoData ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "none"
    /\ coverage' = "unknown"
    /\ hasAssessmentData' = FALSE
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor(FALSE, "none", "unknown", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectComplete ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ hasAssessmentData' = TRUE
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 1
    /\ pages' \in 1..PageLimit
    /\ documentStatus' = StatusFor(TRUE, "inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectEmpty ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "none"
    /\ coverage' = "unknown"
    /\ hasAssessmentData' = TRUE
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor(TRUE, "none", "unknown", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectEmptyResult ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ hasAssessmentData' = TRUE
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor(TRUE, "inventory", "complete", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectPartial ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "partial"
    /\ hasAssessmentData' = TRUE
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor(TRUE, "inventory", "partial", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

RejectSelectedEvidence ==
    /\ phase = "selected"
    /\ selected = "inventory"
    /\ rejectedEvidence' = TRUE
    /\ documentStatus' = StatusFor(hasAssessmentData, selected, coverage, rows, TRUE)
    /\ UNCHANGED <<phase, selected, coverage, hasAssessmentData, presentationMatchesView, actionPlanMatchesView, rejected, rows, pages, published,
        failedBeforeRecovery, failureCause, recoveredFromPageLimit>>

SelectUnavailable ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "unavailable"
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = FALSE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ hasAssessmentData' = TRUE
    /\ documentStatus' = StatusFor(TRUE, "inventory", "unavailable", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectOverLimit ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ hasAssessmentData' = TRUE
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = FALSE
    /\ rows' = 1
    /\ pages' = PageLimit + 1
    /\ rejectedEvidence' = FALSE
    /\ documentStatus' = StatusFor(TRUE, "inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "none"
    /\ recoveredFromPageLimit' = FALSE

SelectOverLimitForRecovery ==
    /\ phase = "new"
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ hasAssessmentData' = TRUE
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = FALSE
    /\ rows' = 1
    /\ pages' = PageLimit + 1
    /\ rejectedEvidence' = FALSE
    /\ documentStatus' = StatusFor(TRUE, "inventory", "complete", 1, FALSE)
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
    /\ UNCHANGED <<selected, coverage, hasAssessmentData, presentationMatchesView, actionPlanMatchesView, rejectedEvidence, rows, pages>>

RejectMismatchedPresentation ==
    /\ phase = "new"
    /\ phase' = "rejected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ hasAssessmentData' = FALSE
    /\ presentationMatchesView' = FALSE
    /\ actionPlanMatchesView' = TRUE
    /\ rejected' = TRUE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 1
    /\ pages' = 0
    /\ documentStatus' = "no-data"
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "stale-presentation"
    /\ recoveredFromPageLimit' = FALSE

RejectMismatchedActionPlan ==
    /\ phase = "new"
    /\ phase' = "rejected"
    /\ selected' = "inventory"
    /\ coverage' = "complete"
    /\ hasAssessmentData' = TRUE
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = FALSE
    /\ rejected' = TRUE
    /\ rejectedEvidence' = FALSE
    /\ rows' = 1
    /\ pages' = 0
    /\ documentStatus' = StatusFor(TRUE, "inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "stale-action-plan"
    /\ recoveredFromPageLimit' = FALSE

RejectInput ==
    /\ phase = "new"
    /\ phase' = "rejected"
    /\ selected' = selected
    /\ coverage' = coverage
    /\ rejected' = TRUE
    /\ hasAssessmentData' = TRUE
    /\ rejectedEvidence' = rejectedEvidence
    /\ rows' = rows
    /\ pages' = pages
    /\ documentStatus' = StatusFor(TRUE, selected, coverage, rows, rejectedEvidence)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "input"
    /\ recoveredFromPageLimit' = FALSE
    /\ presentationMatchesView' = presentationMatchesView
    /\ actionPlanMatchesView' = actionPlanMatchesView

Render ==
    /\ phase = "selected"
    /\ presentationMatchesView
    /\ actionPlanMatchesView
    /\ pages \in 1..PageLimit
    /\ phase' = "rendered"
    /\ UNCHANGED <<selected, coverage, hasAssessmentData, presentationMatchesView, actionPlanMatchesView, rejected, rejectedEvidence, rows, pages, documentStatus, published,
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
    /\ UNCHANGED <<selected, coverage, hasAssessmentData, presentationMatchesView, actionPlanMatchesView, rejectedEvidence, rows, pages>>

PublicationReject ==
    /\ phase = "rendered"
    /\ phase' = "rejected"
    /\ rejected' = TRUE
    /\ documentStatus' = documentStatus
    /\ published' = FALSE
    /\ failedBeforeRecovery' = FALSE
    /\ failureCause' = "publication"
    /\ recoveredFromPageLimit' = FALSE
    /\ UNCHANGED <<selected, coverage, hasAssessmentData, presentationMatchesView, actionPlanMatchesView, rejectedEvidence, rows, pages>>

RecoverAfterRejection ==
    /\ phase = "rejected"
    /\ failureCause # "stale-presentation"
    /\ failureCause # "stale-action-plan"
    /\ rejected = TRUE
    /\ published = FALSE
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ coverage' = "complete"
    /\ rejected' = FALSE
    /\ rows' = 1
    /\ pages' = 1
    /\ documentStatus' = StatusFor(TRUE, "inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = TRUE
    /\ recoveredFromPageLimit' = (failureCause = "page-limit")
    /\ hasAssessmentData' = TRUE
    /\ failureCause' = failureCause
    /\ rejectedEvidence' = FALSE

RecoverAfterStaleActionPlan ==
    /\ phase = "rejected"
    /\ failureCause = "stale-action-plan"
    /\ rejected = TRUE
    /\ published = FALSE
    /\ phase' = "selected"
    /\ selected' = "inventory"
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ coverage' = "complete"
    /\ rejected' = FALSE
    /\ rows' = 1
    /\ pages' = 1
    /\ documentStatus' = StatusFor(TRUE, "inventory", "complete", 1, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = TRUE
    /\ failureCause' = failureCause
    /\ recoveredFromPageLimit' = FALSE
    /\ hasAssessmentData' = TRUE
    /\ rejectedEvidence' = FALSE

RecoverAfterStalePresentation ==
    /\ phase = "rejected"
    /\ failureCause = "stale-presentation"
    /\ rejected = TRUE
    /\ published = FALSE
    /\ phase' = "selected"
    /\ selected' = "none"
    /\ presentationMatchesView' = TRUE
    /\ actionPlanMatchesView' = TRUE
    /\ coverage' = "unknown"
    /\ rejected' = FALSE
    /\ rows' = 0
    /\ pages' = 1
    /\ documentStatus' = StatusFor(FALSE, "none", "unknown", 0, FALSE)
    /\ published' = FALSE
    /\ failedBeforeRecovery' = TRUE
    /\ failureCause' = failureCause
    /\ recoveredFromPageLimit' = FALSE
    /\ hasAssessmentData' = FALSE
    /\ rejectedEvidence' = FALSE

Publish ==
    /\ phase = "rendered"
    /\ presentationMatchesView
    /\ actionPlanMatchesView
    /\ documentStatus \in Statuses
    /\ phase' = "published"
    /\ published' = TRUE
    /\ failedBeforeRecovery' = failedBeforeRecovery
    /\ UNCHANGED <<selected, coverage, hasAssessmentData, presentationMatchesView, actionPlanMatchesView, rejected, rejectedEvidence, rows, pages, documentStatus, failureCause,
        recoveredFromPageLimit>>

TerminalStutter ==
    /\ phase \in {"published", "rejected"}
    /\ UNCHANGED vars

Next == SelectNoData \/ RejectMismatchedPresentation \/ RejectMismatchedActionPlan \/ SelectComplete \/ SelectEmpty \/ SelectEmptyResult \/ SelectPartial \/ SelectUnavailable \/ SelectOverLimit
    \/ RejectSelectedEvidence
    \/ SelectOverLimitForRecovery \/ RejectInput \/ Render \/ PageLimitReject \/ PageLimitRejectForRecovery
    \/ PublicationReject \/ RecoverAfterRejection \/ RecoverAfterStalePresentation \/ RecoverAfterStaleActionPlan \/ Publish \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"new", "selected", "rendered", "published", "rejected"}
    /\ selected \in SelectedSections
    /\ coverage \in {"unknown", "complete", "partial", "unavailable"}
    /\ hasAssessmentData \in BOOLEAN
    /\ presentationMatchesView \in BOOLEAN
    /\ actionPlanMatchesView \in BOOLEAN
    /\ rejected \in BOOLEAN
    /\ rejectedEvidence \in BOOLEAN
    /\ rows \in 0..1
    /\ pages \in 0..(PageLimit + 1)
    /\ documentStatus \in Statuses
    /\ published \in BOOLEAN
    /\ failedBeforeRecovery \in BOOLEAN
    /\ failureCause \in FailureCauses
    /\ recoveredFromPageLimit \in BOOLEAN

StatusMatchesInputs == documentStatus = StatusFor(hasAssessmentData, selected, coverage, rows, rejectedEvidence)
FailureNeverPublishes == rejected => ~published
FailureStatusReflectsUnavailableEvidence == documentStatus = "failed" => coverage = "unavailable" \/ rejectedEvidence
UnavailableSectionStatusIsFailed == coverage = "unavailable" =>
    documentStatus = "failed"
PublishedOnlyRendered == published => phase = "published"
PageCountBounded == published => pages <= PageLimit
NoStalePresentationPublished == published => presentationMatchesView
NoStaleActionPlanPublished == published => actionPlanMatchesView
NoFalseComplete == documentStatus = "complete" =>
    hasAssessmentData /\ selected = "inventory" /\ coverage = "complete" /\ rows > 0

NoDataMatchesEmptyView == documentStatus = "no-data" /\ presentationMatchesView => ~hasAssessmentData

EmptyViewNeverClaimsSelection == documentStatus = "no-data" /\ presentationMatchesView => selected = "none"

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
NoDataPublishedWitness ==
    phase = "published" /\ documentStatus = "no-data" /\ ~hasAssessmentData
    /\ selected = "none" /\ published
NotReachedNoDataPublished == ~NoDataPublishedWitness
StalePresentationRejectedNoDataWitness == phase = "rejected" /\ ~presentationMatchesView
    /\ rejected /\ ~published /\ documentStatus = "no-data"
NotReachedStalePresentationRejectedNoData == ~StalePresentationRejectedNoDataWitness
StalePresentationRecoveredWitness == phase = "selected" /\ presentationMatchesView /\ failedBeforeRecovery
    /\ failureCause = "stale-presentation" /\ selected = "none"
    /\ documentStatus = "no-data" /\ ~published
NotReachedStalePresentationRecovered == ~StalePresentationRecoveredWitness
StaleActionPlanRejectedWitness == phase = "rejected" /\ presentationMatchesView /\ ~actionPlanMatchesView
    /\ rejected /\ ~published /\ documentStatus = "complete"
NotReachedStaleActionPlanRejected == ~StaleActionPlanRejectedWitness
StaleActionPlanRecoveredWitness == phase = "selected" /\ presentationMatchesView /\ actionPlanMatchesView
    /\ failedBeforeRecovery /\ failureCause = "stale-action-plan" /\ ~published
NotReachedStaleActionPlanRecovered == ~StaleActionPlanRecoveredWitness
StaleActionPlanRecoveryWitness == phase = "published" /\ presentationMatchesView /\ actionPlanMatchesView
    /\ failedBeforeRecovery /\ failureCause = "stale-action-plan" /\ published
NotReachedStaleActionPlanRecovery == ~StaleActionPlanRecoveryWitness

StalePresentationRecoveryWitness == phase = "published" /\ presentationMatchesView /\ failedBeforeRecovery
    /\ failureCause = "stale-presentation" /\ selected = "none" /\ ~hasAssessmentData
    /\ documentStatus = "no-data" /\ published
NotReachedStalePresentationRecovery == ~StalePresentationRecoveryWitness
EmptySelectionPublishedWitness ==
    phase = "published" /\ documentStatus = "empty-selection" /\ hasAssessmentData
    /\ selected = "none" /\ published
NotReachedEmptySelectionPublished == ~EmptySelectionPublishedWitness
EmptyResultPublishedWitness ==
    phase = "published" /\ documentStatus = "empty-result" /\ hasAssessmentData
    /\ selected = "inventory" /\ coverage = "complete" /\ rows = 0 /\ published
NotReachedEmptyResultPublished == ~EmptyResultPublishedWitness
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
ExactPageLimitRenderedWitness ==
    phase = "rendered" /\ pages = PageLimit /\ documentStatus = "complete"
    /\ ~rejected /\ ~published
NotReachedExactPageLimitRendered == ~ExactPageLimitRenderedWitness
NotReachedPageLimitReject == ~PageLimitRejectWitness
====
