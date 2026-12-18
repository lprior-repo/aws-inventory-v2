---- MODULE AssessmentAii20 ----
EXTENDS FiniteSets, Naturals, Sequences

CONSTANT Scenario

Scenarios == {"happy", "failure", "edge", "empty-page-set", "token-mismatch", "third-page-token-mismatch", "payload-variation", "first-page-failure", "partial", "duplicate-pages", "duplicate-identical-pages", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}

EvidenceInputs == {"absent", "present-empty", "pages"}
EvidenceInput ==
    CASE Scenario = "edge" -> "absent"
      [] Scenario = "empty-page-set" -> "present-empty"
      [] OTHER -> "pages"
Attempts == {"first", "replay", "recovery"}
Pages == {"page-1", "page-2", "page-3"}
StackIds == {
    "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-api/9f4a2d10-8b31-4b65-a14d-732f1e6c0a12",
    "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-database/2c781b44-65ea-4e13-8a52-9d4bf6c16307"
}
StackStatuses == {"CREATE_COMPLETE", "UPDATE_COMPLETE"}
StackRecords == [id: StackIds, status: StackStatuses]
Phases == {"collecting", "done"}
CoverageStates == {"unobserved", "partial", "complete", "failed"}
PreviousOutcomeStates == CoverageStates \cup {"none", "rejected"}
PublicationStates == {"unpublished", "published"}
TokenStates == {"absent", "matches", "mismatches"}

PagePayloads ==
    [page \in Pages |->
        CASE page = "page-1" /\ Scenario = "payload-variation" ->
                [id |-> "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-api/9f4a2d10-8b31-4b65-a14d-732f1e6c0a12", status |-> "UPDATE_COMPLETE"]
          [] page = "page-2" /\ Scenario \in {"duplicate-pages", "rejected-duplicate-recovery"} -> [id |-> "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-api/9f4a2d10-8b31-4b65-a14d-732f1e6c0a12", status |-> "UPDATE_COMPLETE"]
          [] page = "page-2" /\ Scenario \in {"duplicate-identical-pages", "rejected-identical-duplicate-recovery"} -> [id |-> "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-api/9f4a2d10-8b31-4b65-a14d-732f1e6c0a12", status |-> "CREATE_COMPLETE"]
          [] page = "page-2" -> [id |-> "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-database/2c781b44-65ea-4e13-8a52-9d4bf6c16307", status |-> "CREATE_COMPLETE"]
          [] page = "page-3" /\ Scenario = "duplicate-pages" -> [id |-> "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-database/2c781b44-65ea-4e13-8a52-9d4bf6c16307", status |-> "UPDATE_COMPLETE"]
          [] page = "page-3" -> [id |-> "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-database/2c781b44-65ea-4e13-8a52-9d4bf6c16307", status |-> "CREATE_COMPLETE"]
          [] OTHER -> [id |-> "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-api/9f4a2d10-8b31-4b65-a14d-732f1e6c0a12", status |-> "CREATE_COMPLETE"]]

StacksFromPages(pages) == [index \in 1..Len(pages) |-> PagePayloads[pages[index]]]
StackIdsFromPages(pages) == [index \in 1..Len(pages) |-> PagePayloads[pages[index]].id]
StackStatusesFromPages(pages) == [index \in 1..Len(pages) |-> PagePayloads[pages[index]].status]
PageSet(pages) == {pages[index] : index \in 1..Len(pages)}
StacksFromPageOrder(pageOrder) == StacksFromPages(pageOrder)
Stacks == StacksFromPages(<<"page-1", "page-2">>)

ExpectedCoverage(successful, failed, hasMore) ==
    IF failed # {} THEN "failed"
    ELSE IF successful = {} THEN "unobserved"
    ELSE IF hasMore THEN "partial"
    ELSE "complete"

VARIABLES phase, cursor, attempt, successfulPages, failedPages, successfulPageOrder, stacks, coverage,
    hasMore, requestState, requestIssued, acceptedPage2, acceptedPage3,
    acceptedRequestState, evidenceRejected, publication, visibleCoverage,
    visibleStacks, successfulPublicationSeen, previousVisibleCoverage,
    previousVisibleStacks
vars == <<phase, cursor, attempt, successfulPages, failedPages, successfulPageOrder, stacks, coverage,
    hasMore, requestState, requestIssued, acceptedPage2, acceptedPage3,
    acceptedRequestState, evidenceRejected, publication, visibleCoverage,
    visibleStacks, successfulPublicationSeen, previousVisibleCoverage,
    previousVisibleStacks>>

ExpectedRequestState ==
    IF Scenario \in {"token-mismatch", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ attempt = "first"
    THEN "mismatches" ELSE "matches"

Init ==
    /\ phase = "collecting"
    /\ cursor = 1
    /\ attempt = "first"
    /\ successfulPages = {}
    /\ failedPages = {}
    /\ successfulPageOrder = <<>>
    /\ stacks = <<>>
    /\ coverage = "unobserved"
    /\ hasMore = FALSE
    /\ requestState = "absent"
    /\ requestIssued = FALSE
    /\ acceptedPage2 = FALSE
    /\ acceptedPage3 = FALSE
    /\ acceptedRequestState = "absent"
    /\ evidenceRejected = FALSE
    /\ publication = "unpublished"
    /\ visibleCoverage = "none"
    /\ visibleStacks = <<>>
    /\ successfulPublicationSeen = FALSE
    /\ previousVisibleCoverage = "none"
    /\ previousVisibleStacks = <<>>

ReadFirstPage ==
    /\ Scenario \in {"happy", "failure", "token-mismatch", "third-page-token-mismatch", "payload-variation", "partial", "duplicate-pages", "duplicate-identical-pages", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
    /\ (attempt = "first" \/ (Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ attempt = "recovery"))
    /\ requestState = "absent"
    /\ phase = "collecting"
    /\ cursor = 1
    /\ successfulPages' = {"page-1"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1">>
    /\ stacks' = StacksFromPages(<<"page-1">>)
    /\ coverage' = "partial"
    /\ hasMore' = TRUE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ cursor' = 2
    /\ UNCHANGED <<phase, attempt, acceptedPage2, acceptedPage3,
        acceptedRequestState, evidenceRejected, publication, visibleCoverage,
        visibleStacks, successfulPublicationSeen, previousVisibleCoverage,
        previousVisibleStacks>>

IssuePage2Request ==
    /\ Scenario \in {"happy", "failure", "token-mismatch", "third-page-token-mismatch", "payload-variation", "duplicate-pages", "duplicate-identical-pages", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
    /\ phase = "collecting"
    /\ cursor = 2
    /\ hasMore
    /\ ~requestIssued
    /\ requestIssued' = TRUE
    /\ requestState' = ExpectedRequestState
    /\ UNCHANGED <<phase, cursor, attempt, successfulPages, failedPages, successfulPageOrder, stacks,
        coverage, hasMore, acceptedPage2, acceptedPage3, acceptedRequestState,
        evidenceRejected, publication, visibleCoverage, visibleStacks,
        successfulPublicationSeen, previousVisibleCoverage, previousVisibleStacks>>

ReadHappyTerminalPage ==
    /\ Scenario \in {"happy", "payload-variation"}
    /\ attempt = "first"
    /\ phase = "collecting"
    /\ cursor = 2
    /\ requestIssued
    /\ requestState = "matches"
    /\ successfulPages' = {"page-1", "page-2"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1", "page-2">>
    /\ stacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage' = "complete"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = TRUE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = requestState
    /\ cursor' = 3
    /\ phase' = "done"
    /\ publication' = "published"
    /\ visibleCoverage' = "complete"
    /\ visibleStacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ successfulPublicationSeen' = TRUE
    /\ UNCHANGED <<attempt, acceptedPage3, evidenceRejected,
        previousVisibleCoverage, previousVisibleStacks>>

ReadDuplicateSecondPage ==
    /\ Scenario \in {"duplicate-pages", "duplicate-identical-pages", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
    /\ (attempt = "first" \/ (Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ attempt = "recovery"))
    /\ phase = "collecting"
    /\ cursor = 2
    /\ requestIssued
    /\ requestState = "matches"
    /\ successfulPages' = {"page-1", "page-2"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1", "page-2">>
    /\ stacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage' = "complete"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = TRUE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = requestState
    /\ cursor' = 3
    /\ phase' = "done"
    /\ publication' = "published"
    /\ visibleCoverage' = "complete"
    /\ visibleStacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ successfulPublicationSeen' = TRUE
    /\ UNCHANGED <<attempt, evidenceRejected,
        previousVisibleCoverage, previousVisibleStacks>>

ReadSecondPageForThirdPageMismatch ==
    /\ Scenario = "third-page-token-mismatch"
    /\ attempt = "first"
    /\ phase = "collecting"
    /\ cursor = 2
    /\ requestIssued
    /\ requestState = "matches"
    /\ successfulPages' = {"page-1", "page-2"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1", "page-2">>
    /\ stacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage' = "partial"
    /\ hasMore' = TRUE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = TRUE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = requestState
    /\ cursor' = 3
    /\ UNCHANGED <<phase, attempt, evidenceRejected, publication,
        visibleCoverage, visibleStacks, successfulPublicationSeen,
        previousVisibleCoverage, previousVisibleStacks>>


ReadFailurePredecessor ==
    /\ Scenario = "failure"
    /\ attempt = "first"
    /\ phase = "collecting"
    /\ cursor = 2
    /\ requestIssued
    /\ requestState = "matches"
    /\ successfulPages' = {"page-1", "page-2"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1", "page-2">>
    /\ stacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage' = "complete"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = TRUE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = requestState
    /\ cursor' = 3
    /\ phase' = "done"
    /\ publication' = "published"
    /\ visibleCoverage' = "complete"
    /\ visibleStacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ successfulPublicationSeen' = TRUE
    /\ UNCHANGED <<attempt, acceptedPage3, evidenceRejected,
        previousVisibleCoverage, previousVisibleStacks>>

BeginReplay ==
    /\ Scenario = "failure"
    /\ attempt = "first"
    /\ phase = "done"
    /\ coverage = "complete"
    /\ publication = "published"
    /\ visibleCoverage = "complete"
    /\ visibleStacks = Stacks
    /\ successfulPublicationSeen
    /\ attempt' = "replay"
    /\ phase' = "collecting"
    /\ cursor' = 1
    /\ successfulPages' = {}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<>>
    /\ stacks' = <<>>
    /\ coverage' = "unobserved"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = FALSE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = "absent"
    /\ evidenceRejected' = FALSE
    /\ publication' = "unpublished"
    /\ visibleCoverage' = "none"
    /\ visibleStacks' = <<>>
    /\ previousVisibleCoverage' = visibleCoverage
    /\ previousVisibleStacks' = visibleStacks
    /\ UNCHANGED <<successfulPublicationSeen>>

ReadReplayFirstPage ==
    /\ Scenario = "failure"
    /\ attempt = "replay"
    /\ phase = "collecting"
    /\ cursor = 1
    /\ successfulPages' = {"page-1"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1">>
    /\ stacks' = StacksFromPages(<<"page-1">>)
    /\ coverage' = "partial"
    /\ hasMore' = TRUE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ cursor' = 2
    /\ UNCHANGED <<phase, attempt, acceptedPage2, acceptedPage3,
        acceptedRequestState, evidenceRejected, publication, visibleCoverage,
        visibleStacks, successfulPublicationSeen, previousVisibleCoverage,
        previousVisibleStacks>>

ReadFailedSecondPage ==
    /\ Scenario = "failure"
    /\ attempt = "replay"
    /\ phase = "collecting"
    /\ cursor = 2
    /\ requestIssued
    /\ requestState = "matches"
    /\ successfulPages' = {"page-1"}
    /\ failedPages' = {"page-2"}
    /\ successfulPageOrder' = <<"page-1">>
    /\ stacks' = StacksFromPages(<<"page-1">>)
    /\ coverage' = "failed"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = TRUE
    /\ acceptedRequestState' = requestState
    /\ cursor' = 4
    /\ phase' = "done"
    /\ publication' = "published"
    /\ visibleCoverage' = "failed"
    /\ visibleStacks' = StacksFromPages(<<"page-1">>)
    /\ UNCHANGED <<attempt, acceptedPage3, evidenceRejected,
        successfulPublicationSeen, previousVisibleCoverage, previousVisibleStacks>>

ReadReplaySecondPage ==
    /\ Scenario = "failure"
    /\ attempt = "replay"
    /\ phase = "collecting"
    /\ cursor = 2
    /\ requestIssued
    /\ requestState = "matches"
    /\ successfulPages' = {"page-1", "page-2"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1", "page-2">>
    /\ stacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage' = "partial"
    /\ hasMore' = TRUE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = TRUE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = requestState
    /\ cursor' = 3
    /\ UNCHANGED <<phase, attempt, evidenceRejected, publication,
        visibleCoverage, visibleStacks, successfulPublicationSeen,
        previousVisibleCoverage, previousVisibleStacks>>

IssuePage3Request ==
    /\ Scenario \in {"failure", "third-page-token-mismatch"}
    /\ (Scenario = "failure" => attempt = "replay")
    /\ (Scenario = "third-page-token-mismatch" => attempt = "first")
    /\ phase = "collecting"
    /\ cursor = 3
    /\ hasMore
    /\ ~requestIssued
    /\ requestIssued' = TRUE
    /\ requestState' = IF Scenario = "third-page-token-mismatch" THEN "mismatches" ELSE "matches"
    /\ UNCHANGED <<phase, cursor, attempt, successfulPages, failedPages, successfulPageOrder, stacks,
        coverage, hasMore, acceptedPage2, acceptedPage3, acceptedRequestState,
        evidenceRejected, publication, visibleCoverage, visibleStacks,
        successfulPublicationSeen, previousVisibleCoverage, previousVisibleStacks>>

RejectMismatchedRequest ==
    /\ \/ Scenario \in {"token-mismatch", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ cursor = 2
       \/ Scenario = "third-page-token-mismatch" /\ cursor = 3
    /\ attempt = "first"
    /\ phase = "collecting"
    /\ requestIssued
    /\ requestState = "mismatches"
    /\ phase' = "done"
    /\ cursor' = 4
    /\ evidenceRejected' = TRUE
    /\ publication' = "unpublished"
    /\ visibleCoverage' = "none"
    /\ visibleStacks' = <<>>
    /\ UNCHANGED <<attempt, successfulPages, failedPages, successfulPageOrder, stacks, coverage,
        hasMore, requestState, requestIssued, acceptedPage2, acceptedPage3,
        acceptedRequestState, successfulPublicationSeen, previousVisibleCoverage,
        previousVisibleStacks>>

ReadFailedThirdPage ==
    /\ Scenario = "failure"
    /\ attempt = "replay"
    /\ phase = "collecting"
    /\ cursor = 3
    /\ requestIssued
    /\ requestState = "matches"
    /\ successfulPages' = {"page-1", "page-2"}
    /\ failedPages' = {"page-3"}
    /\ successfulPageOrder' = <<"page-1", "page-2">>
    /\ stacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage' = "failed"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage3' = TRUE
    /\ acceptedRequestState' = requestState
    /\ cursor' = 4
    /\ phase' = "done"
    /\ publication' = "published"
    /\ visibleCoverage' = "failed"
    /\ visibleStacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ UNCHANGED <<attempt, acceptedPage2, evidenceRejected,
        successfulPublicationSeen, previousVisibleCoverage, previousVisibleStacks>>

BeginRejectedDuplicateRecovery ==
    /\ Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
    /\ attempt = "first"
    /\ phase = "done"
    /\ evidenceRejected
    /\ publication = "unpublished"
    /\ attempt' = "recovery"
    /\ phase' = "collecting"
    /\ cursor' = 1
    /\ successfulPages' = {}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<>>
    /\ stacks' = <<>>
    /\ coverage' = "unobserved"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = FALSE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = "absent"
    /\ evidenceRejected' = FALSE
    /\ publication' = "unpublished"
    /\ visibleCoverage' = "none"
    /\ visibleStacks' = <<>>
    /\ previousVisibleCoverage' = "rejected"
    /\ previousVisibleStacks' = <<>>
    /\ UNCHANGED <<successfulPublicationSeen>>

BeginRecovery ==
    /\ Scenario = "failure"
    /\ attempt = "replay"
    /\ phase = "done"
    /\ failedPages # {}
    /\ coverage = "failed"
    /\ publication = "published"
    /\ attempt' = "recovery"
    /\ phase' = "collecting"
    /\ cursor' = 1
    /\ successfulPages' = {}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<>>
    /\ stacks' = <<>>
    /\ coverage' = "unobserved"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = FALSE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = "absent"
    /\ evidenceRejected' = FALSE
    /\ publication' = "unpublished"
    /\ visibleCoverage' = "none"
    /\ visibleStacks' = <<>>
    /\ UNCHANGED <<successfulPublicationSeen, previousVisibleCoverage,
        previousVisibleStacks>>

ReadRecoveryFirstPage ==
    /\ Scenario = "failure"
    /\ attempt = "recovery"
    /\ phase = "collecting"
    /\ cursor = 1
    /\ successfulPages' = {"page-1"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1">>
    /\ stacks' = StacksFromPages(<<"page-1">>)
    /\ coverage' = "partial"
    /\ hasMore' = TRUE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ cursor' = 2
    /\ UNCHANGED <<phase, attempt, acceptedPage2, acceptedPage3,
        acceptedRequestState, evidenceRejected, publication, visibleCoverage,
        visibleStacks, successfulPublicationSeen, previousVisibleCoverage,
        previousVisibleStacks>>

ReadRecoveryTerminalPage ==
    /\ Scenario = "failure"
    /\ attempt = "recovery"
    /\ phase = "collecting"
    /\ cursor = 2
    /\ requestIssued
    /\ requestState = "matches"
    /\ successfulPages' = {"page-1", "page-2"}
    /\ failedPages' = {}
    /\ successfulPageOrder' = <<"page-1", "page-2">>
    /\ stacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage' = "complete"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ acceptedPage2' = TRUE
    /\ acceptedPage3' = FALSE
    /\ acceptedRequestState' = requestState
    /\ cursor' = 3
    /\ phase' = "done"
    /\ publication' = "published"
    /\ visibleCoverage' = "complete"
    /\ visibleStacks' = StacksFromPages(<<"page-1", "page-2">>)
    /\ UNCHANGED <<attempt, acceptedPage3, evidenceRejected,
        successfulPublicationSeen, previousVisibleCoverage, previousVisibleStacks>>

ReturnPartialEvidence ==
    /\ Scenario = "partial"
    /\ phase = "collecting"
    /\ cursor = 2
    /\ hasMore
    /\ ~requestIssued
    /\ phase' = "done"
    /\ publication' = "published"
    /\ visibleCoverage' = "partial"
    /\ visibleStacks' = StacksFromPages(<<"page-1">>)
    /\ UNCHANGED <<cursor, attempt, successfulPages, failedPages, successfulPageOrder, stacks, coverage,
        hasMore, requestState, requestIssued, acceptedPage2, acceptedPage3,
        acceptedRequestState, evidenceRejected, successfulPublicationSeen,
        previousVisibleCoverage, previousVisibleStacks>>

CompleteAbsentEvidence ==
    /\ EvidenceInput = "absent"
    /\ phase = "collecting"
    /\ cursor = 1
    /\ phase' = "done"
    /\ cursor' = 4
    /\ coverage' = "unobserved"
    /\ publication' = "published"
    /\ visibleCoverage' = "unobserved"
    /\ visibleStacks' = <<>>
    /\ UNCHANGED <<attempt, successfulPages, failedPages, successfulPageOrder, stacks, hasMore,
        requestState, requestIssued, acceptedPage2, acceptedPage3,
        acceptedRequestState, evidenceRejected, successfulPublicationSeen,
        previousVisibleCoverage, previousVisibleStacks>>

RejectEmptyPageSet ==
    /\ EvidenceInput = "present-empty"
    /\ phase = "collecting"
    /\ cursor = 1
    /\ phase' = "done"
    /\ cursor' = 4
    /\ evidenceRejected' = TRUE
    /\ publication' = "unpublished"
    /\ visibleCoverage' = "none"
    /\ visibleStacks' = <<>>
    /\ UNCHANGED <<attempt, successfulPages, failedPages, successfulPageOrder, stacks, coverage,
        hasMore, requestState, requestIssued, acceptedPage2, acceptedPage3,
        acceptedRequestState, successfulPublicationSeen, previousVisibleCoverage,
        previousVisibleStacks>>

ReadFirstPageFailure ==
    /\ Scenario = "first-page-failure"
    /\ attempt = "first"
    /\ phase = "collecting" /\ cursor = 1 /\ successfulPages = {}
    /\ failedPages' = {"page-1"}
    /\ successfulPageOrder' = <<>>
    /\ stacks' = <<>>
    /\ coverage' = "failed"
    /\ hasMore' = FALSE
    /\ requestState' = "absent"
    /\ requestIssued' = FALSE
    /\ cursor' = 4
    /\ phase' = "done"
    /\ publication' = "published"
    /\ visibleCoverage' = "failed"
    /\ visibleStacks' = <<>>
    /\ UNCHANGED <<attempt, successfulPages, acceptedPage2, acceptedPage3,
        acceptedRequestState, evidenceRejected, successfulPublicationSeen,
        previousVisibleCoverage, previousVisibleStacks>>

DoneStutter ==
    /\ phase = "done"
    /\ (Scenario # "failure" \/ attempt = "recovery")
    /\ UNCHANGED vars

Next ==
    \/ ReadFirstPage
    \/ IssuePage2Request
    \/ ReadHappyTerminalPage
    \/ ReadDuplicateSecondPage
    \/ ReadSecondPageForThirdPageMismatch
    \/ ReadFailurePredecessor
    \/ BeginReplay
    \/ ReadReplayFirstPage
    \/ ReadFailedSecondPage
    \/ ReadReplaySecondPage
    \/ IssuePage3Request
    \/ RejectMismatchedRequest
    \/ ReadFailedThirdPage
    \/ BeginRecovery
    \/ BeginRejectedDuplicateRecovery
    \/ ReadRecoveryFirstPage
    \/ ReadRecoveryTerminalPage
    \/ ReturnPartialEvidence
    \/ CompleteAbsentEvidence
    \/ RejectEmptyPageSet
    \/ ReadFirstPageFailure
    \/ DoneStutter

TlaActions == {
    "ReadFirstPage", "IssuePage2Request", "ReadHappyTerminalPage",
    "ReadDuplicateSecondPage", "ReadSecondPageForThirdPageMismatch",
    "ReadFailurePredecessor", "BeginReplay", "ReadReplayFirstPage",
    "ReadFailedSecondPage", "ReadReplaySecondPage", "IssuePage3Request",
    "RejectMismatchedRequest", "ReadFailedThirdPage", "BeginRecovery",
    "BeginRejectedDuplicateRecovery", "ReadRecoveryFirstPage",
    "ReadRecoveryTerminalPage", "ReturnPartialEvidence", "CompleteAbsentEvidence",
    "RejectEmptyPageSet", "ReadFirstPageFailure", "DoneStutter"
}

RustActionBindings == {
    <<"CloudFormationSnapshotPageSet::from_evidence", "finite_model_scenarios_match_real_parser_and_consumer_transitions">>,
    <<"CloudFormationSnapshotPageSet::from_evidence", "failure_model_replay_and_recovery_match_public_capture_transitions">>,
    <<"CloudFormationSnapshotPageSet::from_evidence", "rejected_capture_does_not_drop_byte_identical_stacks_from_a_later_capture">>,
    <<"SnapshotStackListPublication::replace_evidence/coverage/records", "publication::snapshot_publication_replaces_rejected_and_recovers_duplicate_records">>,
    <<"SnapshotPageEvidence::request_token", "finite_model_scenarios_match_real_parser_and_consumer_transitions">>,
    <<"CloudFormationSnapshotPageSet::stacks/coverage/pages", "observe_capture">>
}

RustActionBinding(action) ==
    IF action \in {"IssuePage2Request", "IssuePage3Request"}
    THEN <<"SnapshotPageEvidence::request_token", "finite_model_scenarios_match_real_parser_and_consumer_transitions">>
    ELSE IF action = "DoneStutter"
    THEN <<"CloudFormationSnapshotPageSet::stacks/coverage/pages", "observe_capture">>
    ELSE IF action \in {"BeginReplay", "ReadFailurePredecessor", "ReadReplayFirstPage",
        "ReadFailedSecondPage", "ReadReplaySecondPage", "ReadFailedThirdPage",
        "BeginRecovery", "ReadRecoveryFirstPage", "ReadRecoveryTerminalPage"}
    THEN <<"CloudFormationSnapshotPageSet::from_evidence", "failure_model_replay_and_recovery_match_public_capture_transitions">>
    ELSE IF Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
        /\ attempt = "first" /\ action \in {"ReadFirstPage", "IssuePage2Request", "RejectMismatchedRequest", "BeginRejectedDuplicateRecovery"}
    THEN <<"CloudFormationSnapshotPageSet::from_evidence", "rejected_capture_does_not_drop_byte_identical_stacks_from_a_later_capture">>
    ELSE IF Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
        /\ attempt = "recovery" /\ action \in {"ReadFirstPage", "IssuePage2Request", "ReadDuplicateSecondPage", "DoneStutter"}
    THEN <<"SnapshotStackListPublication::replace_evidence/coverage/records", "publication::snapshot_publication_replaces_rejected_and_recovers_duplicate_records">>
    ELSE IF action \in {"RejectMismatchedRequest", "BeginRejectedDuplicateRecovery"}
        /\ Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
    THEN <<"SnapshotStackListPublication::replace_evidence/coverage/records", "publication::snapshot_publication_replaces_rejected_and_recovers_duplicate_records">>
    ELSE IF action \in {"ReadDuplicateSecondPage", "RejectMismatchedRequest",
        "BeginRejectedDuplicateRecovery"}
    THEN <<"CloudFormationSnapshotPageSet::from_evidence", "rejected_capture_does_not_drop_byte_identical_stacks_from_a_later_capture">>
    ELSE <<"CloudFormationSnapshotPageSet::from_evidence", "finite_model_scenarios_match_real_parser_and_consumer_transitions">>

ActionRustMap == [action \in TlaActions |-> RustActionBinding(action)]

ActionRustMapCoversNext ==
    /\ DOMAIN(ActionRustMap) = TlaActions
    /\ \A action \in TlaActions : ActionRustMap[action] \in RustActionBindings

ProductionCoverageConsumerMatches ==
    /\ (publication = "published" /\ visibleCoverage = "complete" =>
        phase = "done" /\ successfulPages # {} /\ failedPages = {} /\ ~hasMore)
    /\ (publication = "published" /\ visibleCoverage = "partial" =>
        phase = "done" /\ successfulPages # {} /\ failedPages = {} /\ hasMore)
    /\ (publication = "published" /\ visibleCoverage = "failed" =>
        phase = "done"
            /\ (failedPages # {} \/ evidenceRejected \/ Scenario = "empty-page-set")
            /\ visibleStacks = StacksFromPages(successfulPageOrder))
    /\ (publication = "published" /\ visibleCoverage = "unobserved" =>
        phase = "done" /\ successfulPages = {} /\ failedPages = {} /\ visibleStacks = <<>>)
    /\ (publication = "unpublished" => phase # "done" \/ visibleStacks = <<>>)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ cursor \in 1..4
    /\ Scenario \in Scenarios
    /\ attempt \in Attempts
    /\ successfulPages \subseteq Pages
    /\ failedPages \subseteq Pages
    /\ successfulPageOrder \in Seq(Pages)
    /\ Len(successfulPageOrder) <= 3
    /\ PageSet(successfulPageOrder) = successfulPages
    /\ PagePayloads \in [Pages -> StackRecords]
    /\ stacks \in Seq(StackRecords)
    /\ Len(stacks) <= 3
    /\ coverage \in CoverageStates
    /\ hasMore \in BOOLEAN
    /\ requestState \in TokenStates
    /\ requestIssued \in BOOLEAN
    /\ acceptedPage2 \in BOOLEAN
    /\ acceptedPage3 \in BOOLEAN
    /\ acceptedRequestState \in TokenStates
    /\ evidenceRejected \in BOOLEAN
    /\ publication \in PublicationStates
    /\ visibleCoverage \in CoverageStates \cup {"none"}
    /\ visibleStacks \in Seq(StackRecords)
    /\ Len(visibleStacks) <= 3
    /\ successfulPublicationSeen \in BOOLEAN
    /\ previousVisibleCoverage \in PreviousOutcomeStates
    /\ previousVisibleStacks \in Seq(StackRecords)
    /\ Len(previousVisibleStacks) <= 3

PageOutcomesDisjoint == successfulPages \cap failedPages = {}

StacksMatchSuccessfulPages ==
    /\ PageSet(successfulPageOrder) = successfulPages
    /\ Len(successfulPageOrder) = Cardinality(successfulPages)
    /\ stacks = StacksFromPageOrder(successfulPageOrder)

StackIdsMatchSuccessfulPagePayloads ==
    [index \in 1..Len(stacks) |-> stacks[index].id] = StackIdsFromPages(successfulPageOrder)

StackStatusesMatchSuccessfulPagePayloads ==
    [index \in 1..Len(stacks) |-> stacks[index].status] = StackStatusesFromPages(successfulPageOrder)

EverySuccessfulPagePayloadIsReturned ==
    \A index \in 1..Len(successfulPageOrder) :
        \E stackIndex \in 1..Len(stacks) : stacks[stackIndex] = PagePayloads[successfulPageOrder[index]]

StackPayloadsMatchSuccessfulPageEvidence ==
    /\ \A index \in 1..Len(successfulPageOrder) :
        stacks[index] = PagePayloads[successfulPageOrder[index]]
    /\ \A stackIndex \in 1..Len(stacks) :
        \E pageIndex \in 1..Len(successfulPageOrder) :
            PagePayloads[successfulPageOrder[pageIndex]] = stacks[stackIndex]
CoverageMatchesPageEvidence ==
    coverage = ExpectedCoverage(successfulPages, failedPages, hasMore)

PaginationAndCoverageAgree ==
    /\ (EvidenceInput \in EvidenceInputs)
    /\ (cursor = 1 =>
        phase = "collecting" /\ successfulPages = {} /\ failedPages = {}
        /\ stacks = <<>> /\ ~hasMore /\ requestState = "absent"
        /\ coverage = "unobserved")
    /\ (cursor = 2 =>
        (phase = "collecting" \/ (Scenario = "partial" /\ phase = "done"))
        /\ successfulPages = {"page-1"}
        /\ failedPages = {} /\ stacks = StacksFromPages(<<"page-1">>)
        /\ hasMore /\ coverage = "partial"
        /\ requestState \in {"absent", ExpectedRequestState})
    /\ (cursor = 3 =>
        \/ (Scenario \in {"duplicate-pages", "duplicate-identical-pages"} /\ attempt = "first" /\ phase = "collecting"
            /\ successfulPages = {"page-1", "page-2"}
            /\ failedPages = {}
            /\ successfulPageOrder = <<"page-1", "page-2">>
            /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ hasMore /\ coverage = "partial")
        \/ (Scenario = "failure" /\ attempt = "replay" /\ phase = "collecting"
            /\ successfulPages = {"page-1", "page-2"}
            /\ failedPages = {} /\ stacks = Stacks
            /\ hasMore /\ coverage = "partial")
        \/ (Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ attempt = "recovery" /\ phase = "collecting"
            /\ successfulPages = {"page-1", "page-2"}
            /\ failedPages = {} /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ hasMore /\ coverage = "partial")
        \/ (Scenario = "third-page-token-mismatch" /\ attempt = "first" /\ phase = "collecting"
            /\ successfulPages = {"page-1", "page-2"}
            /\ failedPages = {} /\ stacks = Stacks
            /\ hasMore /\ coverage = "partial"
            /\ requestIssued <=> requestState = "mismatches")
        \/ (Scenario \in {"happy", "failure", "payload-variation", "duplicate-pages", "duplicate-identical-pages", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ phase = "done"
            /\ successfulPages = {"page-1", "page-2"}
            /\ failedPages = {} /\ successfulPageOrder = <<"page-1", "page-2">>
            /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ ~hasMore /\ coverage = "complete")
        )
    /\ (cursor = 4 =>
        \/ (EvidenceInput \in {"absent", "present-empty"} /\ phase = "done"
            /\ successfulPages = {} /\ failedPages = {} /\ stacks = <<>>
            /\ ~hasMore /\ coverage = "unobserved")
        \/ (Scenario \in {"failure", "first-page-failure"} /\ phase = "done"
            /\ ((failedPages = {"page-2"} /\ successfulPages = {"page-1"}
                 /\ stacks = StacksFromPages(<<"page-1">>))
                \/ (failedPages = {"page-3"} /\ successfulPages = {"page-1", "page-2"}
                    /\ stacks = StacksFromPages(<<"page-1", "page-2">>))
                \/ (failedPages = {"page-1"} /\ successfulPages = {} /\ stacks = <<>>))
            /\ coverage = "failed" /\ ~hasMore)
        \/ (Scenario \in {"token-mismatch", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ attempt = "first" /\ phase = "done"
            /\ successfulPages = {"page-1"} /\ failedPages = {}
            /\ stacks = StacksFromPages(<<"page-1">>)
            /\ hasMore /\ coverage = "partial"
            /\ requestIssued /\ requestState = "mismatches")
        \/ (Scenario = "third-page-token-mismatch" /\ phase = "done"
            /\ successfulPages = {"page-1", "page-2"} /\ failedPages = {}
            /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ hasMore /\ coverage = "partial"
            /\ requestIssued /\ requestState = "mismatches")
        \/ (Scenario \in {"happy", "failure", "payload-variation", "duplicate-pages", "duplicate-identical-pages", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ attempt = "first" /\ phase = "done"
            /\ successfulPages = {"page-1", "page-2"} /\ failedPages = {}
            /\ successfulPageOrder = <<"page-1", "page-2">>
            /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ ~hasMore /\ coverage = "complete")
        \/ (Scenario = "failure" /\ attempt = "recovery" /\ phase = "done"
            /\ successfulPages = {"page-1", "page-2"} /\ failedPages = {}
            /\ successfulPageOrder = <<"page-1", "page-2">>
            /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ ~hasMore /\ coverage = "complete")
        \/ (Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ attempt = "recovery" /\ phase = "done"
            /\ successfulPages = {"page-1", "page-2"}
            /\ failedPages = {}
            /\ successfulPageOrder = <<"page-1", "page-2">>
            /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ ~hasMore /\ coverage = "complete"))

AcceptedPagesFollowRequestTokens ==
    /\ (acceptedPage2 => acceptedRequestState = "matches")
    /\ (acceptedPage3 => acceptedRequestState = "matches")
    /\ (Scenario \in {"token-mismatch", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} /\ attempt = "first" /\ phase = "done" => ~acceptedPage2)
    /\ (Scenario = "third-page-token-mismatch" => ~acceptedPage3)
    /\ (Scenario = "third-page-token-mismatch" => ~("page-3" \in successfulPages))

RustSnapshotResult ==
    IF phase = "collecting" THEN <<"Pending">>
    ELSE IF evidenceRejected THEN
        IF EvidenceInput = "present-empty" THEN <<"Err", "EmptyPageSet">>
        ELSE <<"Err", "RequestTokenMismatch">>
    ELSE <<"Ok", stacks, coverage>>

RustResultMatchesEvidence ==
    /\ ((publication = "published" /\ phase = "done") =>
        RustSnapshotResult = <<"Ok", visibleStacks, visibleCoverage>>)
    /\ (phase = "collecting" => RustSnapshotResult = <<"Pending">>)
    /\ (evidenceRejected =>
          \/ (Scenario = "empty-page-set" /\ RustSnapshotResult = <<"Err", "EmptyPageSet">>)
            \/ (Scenario \in {"token-mismatch", "third-page-token-mismatch", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
              /\ RustSnapshotResult = <<"Err", "RequestTokenMismatch">>))

NoPartialPublication ==
    /\ (phase = "collecting" => publication = "unpublished")
    /\ (publication = "unpublished" => visibleStacks = <<>>)
EmptyPageSetIsNotPublished ==
    EvidenceInput = "present-empty" =>
        /\ publication = "unpublished"
        /\ visibleCoverage = "none"
        /\ visibleStacks = <<>>

EmptyPageSetReturnsError ==
    EvidenceInput = "present-empty" /\ phase = "done" =>
        /\ evidenceRejected
        /\ RustSnapshotResult = <<"Err", "EmptyPageSet">>

AbsentEvidenceIsUnobserved ==
    EvidenceInput = "absent" =>
        /\ successfulPages = {}
        /\ failedPages = {}
        /\ stacks = <<>>
        /\ coverage = "unobserved"
        /\ ~hasMore
        /\ (publication = "published" =>
            /\ visibleCoverage = "unobserved"
            /\ visibleStacks = <<>>)

PublicationMatchesCompletedRun ==
    publication = "published" => phase = "done"

RejectedEvidenceIsNotPublished ==
    evidenceRejected =>
        /\ publication = "unpublished"
        /\ visibleCoverage = "none"
        /\ visibleStacks = <<>>
        /\ (Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} => attempt = "first")
        /\ (EvidenceInput = "present-empty" =>
            RustSnapshotResult = <<"Err", "EmptyPageSet">>)
        /\ (EvidenceInput = "pages" =>
            /\ Scenario \in {"token-mismatch", "third-page-token-mismatch", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"}
            /\ requestState = "mismatches"
            /\ RustSnapshotResult = <<"Err", "RequestTokenMismatch">>
            /\ (Scenario \in {"token-mismatch", "rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} => ~("page-2" \in successfulPages))
            /\ (Scenario = "third-page-token-mismatch" => ~("page-3" \in successfulPages)))

TokenMismatchNeverSucceeds ==
    Scenario \in {"token-mismatch", "third-page-token-mismatch"} =>
        /\ (IF Scenario = "token-mismatch" THEN ~acceptedPage2
            ELSE ~acceptedPage3 /\ (phase = "done" => acceptedPage2))
        /\ publication = "unpublished"
        /\ (phase = "done" =>
            evidenceRejected /\ RustSnapshotResult = <<"Err", "RequestTokenMismatch">>)

ThirdPageTokenMismatchIsRejected ==
    Scenario = "third-page-token-mismatch" =>
        /\ (requestIssued /\ requestState = "mismatches" => ~acceptedPage3)
        /\ (~acceptedPage3 => "page-3" \notin successfulPages \cup failedPages)
        /\ (evidenceRejected =>
            phase = "done" /\ publication = "unpublished"
            /\ RustSnapshotResult = <<"Err", "RequestTokenMismatch">>)

PublishedStackPayloadsMatchPageEvidence ==
    publication = "published" =>
        /\ visibleStacks = StacksFromPages(successfulPageOrder)
        /\ [index \in 1..Len(visibleStacks) |-> visibleStacks[index].id] = StackIdsFromPages(successfulPageOrder)
        /\ [index \in 1..Len(visibleStacks) |-> visibleStacks[index].status] = StackStatusesFromPages(successfulPageOrder)

ReplayInvalidatesPriorResult ==
    attempt = "replay" /\ phase = "collecting" =>
        publication = "unpublished" /\ visibleCoverage = "none" /\ visibleStacks = <<>>

ReplayHasPublishedSuccessPredecessor ==
    attempt = "replay" =>
        successfulPublicationSeen
        /\ previousVisibleCoverage = "complete"
        /\ previousVisibleStacks = Stacks

FailedPageRetainsSuccessfulStacks ==
    failedPages # {} =>
        stacks = StacksFromPages(successfulPageOrder)
        /\ coverage = "failed"
        /\ phase = "done"
        /\ publication = "published"
        /\ visibleCoverage = "failed"
        /\ visibleStacks = stacks
        /\ ~hasMore

FailedPageRetainsFirstPageStacks ==
    failedPages = {"page-2"} =>
        /\ successfulPages = {"page-1"}
        /\ stacks = StacksFromPages(<<"page-1">>)
        /\ coverage = "failed"
        /\ visibleCoverage = "failed"
        /\ visibleStacks = StacksFromPages(<<"page-1">>)

NoFailedEvidenceIsComplete ==
    failedPages # {} => coverage = "failed" /\ visibleCoverage = "failed" /\ ~hasMore

ReplayFailureReplacesPublishedResult ==
    attempt = "replay" /\ failedPages # {} =>
        publication = "published"
        /\ visibleCoverage = "failed"
        /\ visibleStacks = stacks
        /\ visibleCoverage # previousVisibleCoverage

RecoveryInvalidatesFailurePublication ==
    attempt = "recovery" /\ phase = "collecting" =>
        publication = "unpublished" /\ visibleCoverage = "none" /\ visibleStacks = <<>>

ReachedPayloadVariation ==
    /\ Scenario = "payload-variation"
    /\ phase = "done"
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {}
    /\ successfulPageOrder = <<"page-1", "page-2">>
    /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ stacks[1] = PagePayloads["page-1"]
    /\ stacks[2] = PagePayloads["page-2"]
    /\ stacks[1].id # stacks[2].id
    /\ stacks[1].status = "UPDATE_COMPLETE"
    /\ stacks[2].status = "CREATE_COMPLETE"
    /\ coverage = "complete"
    /\ publication = "published"
    /\ visibleStacks = stacks
    /\ visibleCoverage = "complete"
    /\ ~hasMore

ReachedHappy ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {}
    /\ successfulPageOrder = <<"page-1", "page-2">>
    /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage = "complete"
    /\ publication = "published"
    /\ visibleStacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ visibleCoverage = "complete"
    /\ ~hasMore

ReachedDuplicatePages ==
    /\ Scenario = "duplicate-pages" /\ phase = "done"
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {}
    /\ successfulPageOrder = <<"page-1", "page-2">>
    /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage = "complete"
    /\ publication = "published"
    /\ visibleStacks = stacks
    /\ visibleCoverage = "complete"
    /\ ~hasMore
ReachedIdenticalDuplicatePages ==
    /\ Scenario = "duplicate-identical-pages" /\ phase = "done"
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {}
    /\ successfulPageOrder = <<"page-1", "page-2">>
    /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage = "complete"
    /\ publication = "published"
    /\ visibleStacks = stacks
    /\ visibleCoverage = "complete"
    /\ PagePayloads["page-1"] = PagePayloads["page-2"]
    /\ Len(stacks) = 2
    /\ ~hasMore

NotReachedIdenticalDuplicatePages == ~ReachedIdenticalDuplicatePages

DuplicatePageResultsMatch ==
    Scenario = "duplicate-pages" =>
        (phase = "done" =>
            /\ successfulPages = {"page-1", "page-2"}
            /\ successfulPageOrder = <<"page-1", "page-2">>
            /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ visibleStacks = stacks
            /\ coverage = "complete"
            /\ ~hasMore
            /\ PagePayloads["page-1"].id = PagePayloads["page-2"].id
            /\ PagePayloads["page-1"].status = "CREATE_COMPLETE"
            /\ PagePayloads["page-2"].status = "UPDATE_COMPLETE"
            /\ Len(stacks) = 2)
IdenticalDuplicatePageResultsMatch ==
    Scenario = "duplicate-identical-pages" =>
        (phase = "done" =>
            /\ successfulPages = {"page-1", "page-2"}
            /\ successfulPageOrder = <<"page-1", "page-2">>
            /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
            /\ visibleStacks = stacks
            /\ coverage = "complete"
            /\ ~hasMore
            /\ PagePayloads["page-1"] = PagePayloads["page-2"]
            /\ Len(stacks) = 2)


NotReachedDuplicatePages == ~ReachedDuplicatePages


ReachedPartial ==
    /\ Scenario = "partial"
    /\ phase = "done"
    /\ cursor = 2
    /\ successfulPages = {"page-1"}
    /\ failedPages = {}
    /\ stacks = StacksFromPages(<<"page-1">>)
    /\ coverage = "partial"
    /\ publication = "published"
    /\ visibleStacks = StacksFromPages(<<"page-1">>)
    /\ visibleCoverage = "partial"
    /\ hasMore
    /\ ~requestIssued

ReachedThirdPageTokenMismatch ==
    /\ Scenario = "third-page-token-mismatch"
    /\ evidenceRejected
    /\ phase = "done"
    /\ cursor = 4
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {}
    /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage = "partial"
    /\ hasMore
    /\ requestState = "mismatches"
    /\ requestIssued
    /\ acceptedPage2
    /\ ~acceptedPage3
    /\ publication = "unpublished"
    /\ visibleCoverage = "none"
    /\ visibleStacks = <<>>

ReachedFailure ==
    /\ Scenario = "failure"
    /\ attempt = "replay"
    /\ successfulPublicationSeen
    /\ previousVisibleCoverage = "complete"
    /\ previousVisibleStacks = Stacks
    /\ phase = "done"
    /\ successfulPages = {"page-1"}
    /\ failedPages = {"page-2"}
    /\ stacks = StacksFromPages(<<"page-1">>)
    /\ coverage = "failed"
    /\ publication = "published"
    /\ visibleStacks = StacksFromPages(<<"page-1">>)
    /\ visibleCoverage = "failed"
    /\ ~hasMore
    /\ acceptedPage2

ReachedFailureAfterSecondPage ==
    /\ Scenario = "failure"
    /\ attempt = "replay"
    /\ successfulPublicationSeen
    /\ previousVisibleCoverage = "complete"
    /\ previousVisibleStacks = Stacks
    /\ phase = "done"
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {"page-3"}
    /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ coverage = "failed"
    /\ publication = "published"
    /\ visibleStacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ visibleCoverage = "failed"
    /\ ~hasMore
    /\ acceptedPage2
    /\ acceptedPage3

ReachedReplayRecovery ==
    /\ Scenario = "failure"
    /\ attempt = "recovery"
    /\ successfulPublicationSeen
    /\ previousVisibleCoverage = "complete"
    /\ previousVisibleStacks = Stacks
    /\ phase = "done"
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {}
    /\ stacks = Stacks
    /\ coverage = "complete"
    /\ publication = "published"
    /\ visibleCoverage = "complete"
    /\ visibleStacks = Stacks
    /\ ~hasMore
    /\ acceptedPage2

ReachedAbsentEvidence ==
    /\ EvidenceInput = "absent"
    /\ phase = "done"
    /\ successfulPages = {}
    /\ failedPages = {}
    /\ stacks = <<>>
    /\ coverage = "unobserved"
    /\ publication = "published"
    /\ visibleStacks = <<>>
    /\ visibleCoverage = "unobserved"
    /\ RustSnapshotResult = <<"Ok", <<>>, "unobserved">>
    /\ ~hasMore

ReachedEmptyPageSetRejection ==
    /\ EvidenceInput = "present-empty"
    /\ phase = "done"
    /\ successfulPages = {}
    /\ failedPages = {}
    /\ stacks = <<>>
    /\ coverage = "unobserved"
    /\ evidenceRejected
    /\ publication = "unpublished"
    /\ visibleStacks = <<>>
    /\ visibleCoverage = "none"
    /\ RustSnapshotResult = <<"Err", "EmptyPageSet">>
    /\ ~hasMore

ReachedTokenMismatch ==
    /\ Scenario = "token-mismatch"
    /\ evidenceRejected
    /\ phase = "done"
    /\ cursor = 4
    /\ successfulPages = {"page-1"}
    /\ failedPages = {}
    /\ stacks = StacksFromPages(<<"page-1">>)
    /\ coverage = "partial"
    /\ hasMore
    /\ requestState = "mismatches"
    /\ requestIssued
    /\ ~acceptedPage2
    /\ publication = "unpublished"
    /\ visibleCoverage = "none"
    /\ visibleStacks = <<>>

ReachedFirstPageFailure ==
    /\ Scenario = "first-page-failure"
    /\ phase = "done"
    /\ successfulPages = {}
    /\ failedPages = {"page-1"}
    /\ stacks = <<>>
    /\ coverage = "failed"
    /\ publication = "published"
    /\ visibleCoverage = "failed"
    /\ visibleStacks = <<>>
    /\ ~hasMore

RejectedDuplicateRecoveryMatches ==
    Scenario \in {"rejected-identical-duplicate-recovery", "rejected-duplicate-recovery"} =>
        /\ (attempt = "recovery" =>
            previousVisibleCoverage = "rejected" /\ previousVisibleStacks = <<>>)
        /\ (attempt = "first" /\ phase = "done" =>
            evidenceRejected /\ publication = "unpublished" /\ visibleCoverage = "none"
            /\ visibleStacks = <<>> /\ requestState = "mismatches"
            /\ ~acceptedPage2 /\ ~acceptedPage3 /\ acceptedRequestState = "absent")
        /\ (attempt = "recovery" /\ phase = "collecting" /\ cursor = 2 =>
            successfulPageOrder = <<"page-1">>
            /\ ~acceptedPage2 /\ ~acceptedPage3 /\ acceptedRequestState = "absent"
            /\ (requestIssued => requestState = "matches")
            /\ (~requestIssued => requestState = "absent"))
        /\ (attempt = "recovery" /\ phase = "done" =>
            /\ successfulPageOrder = <<"page-1", "page-2">>
            /\ stacks = <<PagePayloads["page-1"], PagePayloads["page-2"]>>
            /\ Len(stacks) = 2
            /\ stacks[1].id = stacks[2].id
            /\ acceptedPage2 /\ ~acceptedPage3 /\ acceptedRequestState = "matches"
            /\ visibleStacks = stacks
            /\ coverage = "complete" /\ visibleCoverage = "complete"
            /\ (Scenario = "rejected-identical-duplicate-recovery" => stacks[1] = stacks[2])
            /\ (Scenario = "rejected-duplicate-recovery" =>
                stacks[1].status = "CREATE_COMPLETE" /\ stacks[2].status = "UPDATE_COMPLETE"))

RejectedIdenticalDuplicateRecoveryMatches ==
    Scenario = "rejected-identical-duplicate-recovery" =>
        /\ RejectedDuplicateRecoveryMatches
        /\ (attempt = "recovery" /\ phase = "done" =>
            PagePayloads["page-1"] = PagePayloads["page-2"]
            /\ stacks[1] = stacks[2]
            /\ Len(stacks) = 2)

RejectedChangedStatusDuplicateRecoveryMatches ==
    Scenario = "rejected-duplicate-recovery" =>
        /\ RejectedDuplicateRecoveryMatches
        /\ (attempt = "recovery" /\ phase = "done" =>
            PagePayloads["page-1"].id = PagePayloads["page-2"].id
            /\ PagePayloads["page-1"].status = "CREATE_COMPLETE"
            /\ PagePayloads["page-2"].status = "UPDATE_COMPLETE"
            /\ stacks[1] = PagePayloads["page-1"]
            /\ stacks[2] = PagePayloads["page-2"]
            /\ Len(stacks) = 2)

ReachedRejectedIdenticalDuplicateRecovery ==
    /\ Scenario = "rejected-identical-duplicate-recovery"
    /\ attempt = "recovery"
    /\ previousVisibleCoverage = "rejected"
    /\ previousVisibleStacks = <<>>
    /\ phase = "done"
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {}
    /\ successfulPageOrder = <<"page-1", "page-2">>
    /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ PagePayloads["page-1"] = PagePayloads["page-2"]
    /\ Len(stacks) = 2
    /\ coverage = "complete"
    /\ publication = "published"
    /\ visibleCoverage = "complete"
    /\ visibleStacks = stacks
    /\ ~hasMore

ReachedRejectedDuplicateRecovery ==
    /\ Scenario = "rejected-duplicate-recovery"
    /\ attempt = "recovery"
    /\ previousVisibleCoverage = "rejected"
    /\ previousVisibleStacks = <<>>
    /\ phase = "done"
    /\ successfulPages = {"page-1", "page-2"}
    /\ failedPages = {}
    /\ successfulPageOrder = <<"page-1", "page-2">>
    /\ stacks = StacksFromPages(<<"page-1", "page-2">>)
    /\ stacks[1].id = stacks[2].id
    /\ stacks[1].status = "CREATE_COMPLETE"
    /\ stacks[2].status = "UPDATE_COMPLETE"
    /\ Len(stacks) = 2
    /\ coverage = "complete"
    /\ publication = "published"
    /\ visibleCoverage = "complete"
    /\ visibleStacks = stacks
    /\ ~hasMore

NotReachedRejectedIdenticalDuplicateRecovery == ~ReachedRejectedIdenticalDuplicateRecovery
NotReachedRejectedDuplicateRecovery == ~ReachedRejectedDuplicateRecovery
NotReachedPartial == ~(Scenario = "partial" /\ phase = "done"
    /\ visibleCoverage = "partial" /\ publication = "published"
    /\ visibleStacks = StacksFromPages(<<"page-1">>) /\ successfulPages = {"page-1"}
    /\ failedPages = {} /\ hasMore /\ ~requestIssued)
NotReachedHappy == ~ReachedHappy
NotReachedPayloadVariation == ~ReachedPayloadVariation
NotReachedThirdPageTokenMismatch == ~ReachedThirdPageTokenMismatch
NotReachedFailure == ~ReachedFailure
NotReachedAbsentEvidence == ~ReachedAbsentEvidence
NotReachedEmptyPageSetRejection == ~ReachedEmptyPageSetRejection
NotReachedTokenMismatch == ~ReachedTokenMismatch
NotReachedFailureAfterSecondPage == ~ReachedFailureAfterSecondPage
NotReachedReplayRecovery == ~ReachedReplayRecovery
NotReachedFirstPageFailure == ~ReachedFirstPageFailure
====
