---- MODULE AssessmentAis13Charge ----
EXTENDS Naturals

CONSTANT PayloadCap

VARIABLE state
vars == <<state>>

Phases == {"catalog-offer", "catalog-rejected", "authorization-offer",
           "authorization-rejected", "child-shape-offer",
           "child-shape-rejected", "child-identity-offer",
           "child-identity-rejected", "expired-valid-offer",
           "stale-rejected", "overcap-offer", "overcap-rejected",
           "exact-offer", "success", "limit-overcap-offer",
           "limit-overcap-rejected", "limit-retry-offer",
           "limit-retry-success", "empty-offer", "edge", "repeat-offer",
           "partial-offer", "partial-completion-offer", "adverse",
           "recovery-offer", "recovered", "completion-offer", "completed"}
Receipts == {"none", "admission-reject", "child-shape-reject",
             "child-identity-reject", "stale", "payload-limit",
             "typed-commit"}
Tokens == {"old", "next-1", "next-2", "none"}
Digests == {"digest-1", "digest-2", "none"}
ChildTasks == {"child-1"}
InitialToken == "old"
FirstSuccessor == "next-1"
EmptySuccessor == "next-2"
NoToken == "none"
FirstDigest == "digest-1"
SecondDigest == "digest-2"
NoDigest == "none"

RequestType == [catalogMember: BOOLEAN,
                pageAuthorized: BOOLEAN,
                childShapeValid: BOOLEAN,
                childIdentityValid: BOOLEAN,
                leaseLive: BOOLEAN,
                chargedBytes: 0..(PayloadCap + 1),
                pageDone: BOOLEAN,
                pageRows: 0..1,
                successor: Tokens,
                continuationDigest: Digests]

MakeRequest(member, authorized, shapeValid, identityValid, live, bytes,
            done, rows, next, digest) ==
    [catalogMember |-> member,
     pageAuthorized |-> authorized,
     childShapeValid |-> shapeValid,
     childIdentityValid |-> identityValid,
     leaseLive |-> live,
     chargedBytes |-> bytes,
     pageDone |-> done,
     pageRows |-> rows,
     successor |-> next,
     continuationDigest |-> digest]

StateType == [phase: Phases,
              request: RequestType,
              receipt: Receipts,
              token: Tokens,
              acceptedPages: 0..3,
              stagedRows: 0..2,
              complete: BOOLEAN,
              publication: {"none", "published"},
              scopeOutcome: {"none", "partial", "complete"},
              digestHistory: SUBSET {FirstDigest, SecondDigest},
              downstreamQueue: SUBSET ChildTasks,
              catalogRejected: BOOLEAN,
              authorizationRejected: BOOLEAN,
              childShapeRejected: BOOLEAN,
              childIdentityRejected: BOOLEAN,
              staleRejected: BOOLEAN,
              expiredValidRejected: BOOLEAN,
              overCapRejected: BOOLEAN,
              limitOverCapRejected: BOOLEAN,
              retryAccepted: BOOLEAN,
              emptyAccepted: BOOLEAN,
              partialRejected: BOOLEAN]

QueueView(s) == <<s.token, s.acceptedPages, s.stagedRows, s.complete,
                  s.publication, s.scopeOutcome, s.digestHistory,
                  s.downstreamQueue>>
InitialQueue == <<InitialToken, 0, 0, FALSE, "none", "none", {}, {}>>

Init ==
    state =
        [phase |-> "catalog-offer",
         request |-> MakeRequest(FALSE, TRUE, TRUE, TRUE, FALSE,
                                 PayloadCap + 1, FALSE, 1,
                                 FirstSuccessor, FirstDigest),
         receipt |-> "none", token |-> InitialToken,
         acceptedPages |-> 0, stagedRows |-> 0,
         complete |-> FALSE, publication |-> "none",
         scopeOutcome |-> "none", digestHistory |-> {},
         downstreamQueue |-> {}, catalogRejected |-> FALSE,
         authorizationRejected |-> FALSE, childShapeRejected |-> FALSE,
         childIdentityRejected |-> FALSE, staleRejected |-> FALSE,
         expiredValidRejected |-> FALSE, overCapRejected |-> FALSE,
         limitOverCapRejected |-> FALSE,
         retryAccepted |-> FALSE, emptyAccepted |-> FALSE,
         partialRejected |-> FALSE]

RejectUncatalogued ==
    /\ state.phase = "catalog-offer"
    /\ ~state.request.catalogMember /\ state.request.pageAuthorized
    /\ state' = [state EXCEPT !.phase = "catalog-rejected",
                                 !.receipt = "admission-reject",
                                 !.catalogRejected = TRUE]

OfferUnauthorized ==
    /\ state.phase = "catalog-rejected"
    /\ state' = [state EXCEPT !.phase = "authorization-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, FALSE, TRUE, TRUE, FALSE,
                                     PayloadCap + 1, FALSE, 1,
                                     FirstSuccessor, FirstDigest)]

RejectUnauthorized ==
    /\ state.phase = "authorization-offer"
    /\ state.request.catalogMember /\ ~state.request.pageAuthorized
    /\ state' = [state EXCEPT !.phase = "authorization-rejected",
                                 !.receipt = "admission-reject",
                                 !.authorizationRejected = TRUE]

OfferChildShape ==
    /\ state.phase = "authorization-rejected"
    /\ state' = [state EXCEPT !.phase = "child-shape-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, FALSE, TRUE, FALSE,
                                     PayloadCap + 1, FALSE, 1,
                                     FirstSuccessor, FirstDigest)]

RejectChildShape ==
    /\ state.phase = "child-shape-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ ~state.request.childShapeValid
    /\ state' = [state EXCEPT !.phase = "child-shape-rejected",
                                 !.receipt = "child-shape-reject",
                                 !.childShapeRejected = TRUE]

OfferChildIdentity ==
    /\ state.phase = "child-shape-rejected"
    /\ state' = [state EXCEPT !.phase = "child-identity-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, FALSE, FALSE,
                                     PayloadCap + 1, FALSE, 1,
                                     FirstSuccessor, FirstDigest)]

RejectChildIdentity ==
    /\ state.phase = "child-identity-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ ~state.request.childIdentityValid
    /\ state' = [state EXCEPT !.phase = "child-identity-rejected",
                                 !.receipt = "child-identity-reject",
                                 !.childIdentityRejected = TRUE]

OfferExpiredValidChild ==
    /\ state.phase = "child-identity-rejected"
    /\ state' = [state EXCEPT !.phase = "expired-valid-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, FALSE,
                                     PayloadCap, FALSE, 1,
                                     FirstSuccessor, FirstDigest)]

RejectExpiredValidChild ==
    /\ state.phase = "expired-valid-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ ~state.request.leaseLive
    /\ state.request.chargedBytes <= PayloadCap
    /\ state' = [state EXCEPT !.phase = "stale-rejected",
                                 !.receipt = "stale",
                                 !.staleRejected = TRUE,
                                 !.expiredValidRejected = TRUE]

OfferOverCap ==
    /\ state.phase = "stale-rejected"
    /\ state' = [state EXCEPT !.phase = "overcap-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE,
                                     PayloadCap + 1, FALSE, 1,
                                     FirstSuccessor, FirstDigest)]

RejectOverCap ==
    /\ state.phase = "overcap-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.leaseLive
    /\ state.request.chargedBytes > PayloadCap
    /\ state' = [state EXCEPT !.phase = "overcap-rejected",
                                 !.receipt = "payload-limit",
                                 !.overCapRejected = TRUE]

OfferExactCapRetry ==
    /\ state.phase = "overcap-rejected"
    /\ state' = [state EXCEPT !.phase = "exact-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE,
                                     PayloadCap, FALSE, 1,
                                     FirstSuccessor, FirstDigest)]

CommitExactCapRetry ==
    /\ state.phase = "exact-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ state.request.leaseLive
    /\ state.request.chargedBytes = PayloadCap
    /\ ~state.request.pageDone /\ state.request.pageRows = 1
    /\ state.request.successor = FirstSuccessor
    /\ state.request.continuationDigest = FirstDigest
    /\ FirstDigest \notin state.digestHistory
    /\ state.catalogRejected /\ state.authorizationRejected
    /\ state.childShapeRejected /\ state.childIdentityRejected
    /\ state.staleRejected /\ state.expiredValidRejected
    /\ state.overCapRejected
    /\ state' = [state EXCEPT !.phase = "success",
                                 !.receipt = "typed-commit",
                                 !.token = state.request.successor,
                                 !.acceptedPages = @ + 1,
                                 !.stagedRows = @ + state.request.pageRows,
                                 !.digestHistory = @ \cup
                                     {state.request.continuationDigest},
                                 !.downstreamQueue = @ \cup ChildTasks,
                                 !.retryAccepted = TRUE]

OfferLimitOverCap ==
    /\ state.phase = "success"
    /\ state' = [state EXCEPT !.phase = "limit-overcap-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE,
                                     PayloadCap + 1, FALSE, 1,
                                     EmptySuccessor, SecondDigest)]

RejectLimitOverCap ==
    /\ state.phase = "limit-overcap-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ state.request.leaseLive
    /\ state.request.chargedBytes > PayloadCap
    /\ state' = [state EXCEPT !.phase = "limit-overcap-rejected",
                                 !.receipt = "payload-limit",
                                 !.limitOverCapRejected = TRUE]

OfferLimitRetry ==
    /\ state.phase = "limit-overcap-rejected"
    /\ state' = [state EXCEPT !.phase = "limit-retry-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE,
                                     PayloadCap, FALSE, 1,
                                     EmptySuccessor, SecondDigest)]

CommitLimitRetry ==
    /\ state.phase = "limit-retry-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ state.request.leaseLive
    /\ state.request.chargedBytes = PayloadCap
    /\ ~state.request.pageDone /\ state.request.pageRows = 1
    /\ state.request.successor = EmptySuccessor
    /\ state.request.continuationDigest = SecondDigest
    /\ SecondDigest \notin state.digestHistory
    /\ state.token = FirstSuccessor
    /\ state.acceptedPages = 1 /\ state.stagedRows = 1
    /\ state.digestHistory = {FirstDigest}
    /\ ~state.complete /\ state.publication = "none"
    /\ state' = [state EXCEPT !.phase = "limit-retry-success",
                                 !.receipt = "typed-commit",
                                 !.token = state.request.successor,
                                 !.acceptedPages = @ + 1,
                                 !.stagedRows = @ + state.request.pageRows,
                                 !.digestHistory = @ \cup
                                     {state.request.continuationDigest}]

OfferEmptyContinuation ==
    /\ state.phase = "success"
    /\ state' = [state EXCEPT !.phase = "empty-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE, 0,
                                     FALSE, 0, EmptySuccessor, SecondDigest)]

CommitEmptyContinuation ==
    /\ state.phase = "empty-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ state.request.leaseLive
    /\ state.request.chargedBytes <= PayloadCap
    /\ ~state.request.pageDone /\ state.request.pageRows = 0
    /\ state.request.successor = EmptySuccessor
    /\ state.request.continuationDigest = SecondDigest
    /\ SecondDigest \notin state.digestHistory
    /\ state' = [state EXCEPT !.phase = "edge",
                                 !.receipt = "typed-commit",
                                 !.token = state.request.successor,
                                 !.acceptedPages = @ + 1,
                                 !.digestHistory = @ \cup
                                     {state.request.continuationDigest},
                                 !.emptyAccepted = TRUE]

OfferRepeatedContinuation ==
    /\ state.phase = "edge"
    /\ FirstDigest \in state.digestHistory
    /\ state' = [state EXCEPT !.phase = "repeat-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE, 0,
                                     FALSE, 1, FirstSuccessor, FirstDigest)]

RejectRepeatedContinuation ==
    /\ state.phase = "repeat-offer"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ state.request.leaseLive
    /\ state.request.successor = FirstSuccessor
    /\ state.request.continuationDigest \in state.digestHistory
    /\ ~state.request.pageDone /\ state.request.pageRows = 1
    /\ state' = [state EXCEPT !.phase = "partial-offer",
                                 !.receipt = "stale",
                                 !.scopeOutcome = "partial"]

OfferIncompleteScope ==
    /\ state.phase = "partial-offer"
    /\ state.scopeOutcome = "partial"
    /\ state' = [state EXCEPT !.phase = "partial-completion-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE, 0,
                                     TRUE, 1, NoToken, NoDigest)]

RejectIncompleteScope ==
    /\ state.phase = "partial-completion-offer"
    /\ state.scopeOutcome = "partial"
    /\ state.request.pageDone /\ state.request.pageRows = 1
    /\ state.request.successor = NoToken
    /\ state.request.continuationDigest = NoDigest
    /\ state' = [state EXCEPT !.phase = "adverse",
                                 !.receipt = "stale",
                                 !.partialRejected = TRUE]

OfferRecoveryPage ==
    /\ state.phase = "adverse"
    /\ state.scopeOutcome = "partial" /\ state.partialRejected
    /\ state' = [state EXCEPT !.phase = "recovery-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE,
                                     PayloadCap, TRUE, 1,
                                     NoToken, NoDigest)]

CommitRecoveryPage ==
    /\ state.phase = "recovery-offer"
    /\ state.scopeOutcome = "partial" /\ state.partialRejected
    /\ state.acceptedPages = 2 /\ state.stagedRows = 1
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ state.request.leaseLive
    /\ state.request.chargedBytes <= PayloadCap
    /\ state.request.pageDone /\ state.request.pageRows = 1
    /\ state.request.successor = NoToken
    /\ state.request.continuationDigest = NoDigest
    /\ state' = [state EXCEPT !.phase = "recovered",
                                 !.receipt = "typed-commit",
                                 !.token = NoToken,
                                 !.acceptedPages = @ + 1,
                                 !.stagedRows = @ + state.request.pageRows,
                                 !.complete = TRUE,
                                 !.publication = "published",
                                 !.scopeOutcome = "complete"]

OfferCompletionRetry ==
    /\ state.phase = "edge"
    /\ state.scopeOutcome = "none"
    /\ state' = [state EXCEPT !.phase = "completion-offer",
                                 !.receipt = "none",
                                 !.request = MakeRequest(
                                     TRUE, TRUE, TRUE, TRUE, TRUE, 0,
                                     TRUE, 1, NoToken, NoDigest)]

CommitCompletionRetry ==
    /\ state.phase = "completion-offer"
    /\ state.scopeOutcome = "none"
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ state.request.leaseLive
    /\ state.request.chargedBytes <= PayloadCap
    /\ state.request.pageDone /\ state.request.pageRows = 1
    /\ state.request.successor = NoToken
    /\ state.request.continuationDigest = NoDigest
    /\ state' = [state EXCEPT !.phase = "completed",
                                 !.receipt = "typed-commit",
                                 !.token = NoToken,
                                 !.acceptedPages = @ + 1,
                                 !.stagedRows = @ + state.request.pageRows,
                                 !.complete = TRUE,
                                 !.publication = "published",
                                 !.scopeOutcome = "complete"]

TerminalStutter ==
    /\ state.phase \in {"completed", "recovered", "limit-retry-success"}
    /\ UNCHANGED vars

Next ==
    \/ RejectUncatalogued
    \/ OfferUnauthorized
    \/ RejectUnauthorized
    \/ OfferChildShape
    \/ RejectChildShape
    \/ OfferChildIdentity
    \/ RejectChildIdentity
    \/ OfferExpiredValidChild
    \/ RejectExpiredValidChild
    \/ OfferOverCap
    \/ RejectOverCap
    \/ OfferExactCapRetry
    \/ CommitExactCapRetry
    \/ OfferLimitOverCap
    \/ RejectLimitOverCap
    \/ OfferLimitRetry
    \/ CommitLimitRetry
    \/ OfferEmptyContinuation
    \/ CommitEmptyContinuation
    \/ OfferRepeatedContinuation
    \/ RejectRepeatedContinuation
    \/ OfferIncompleteScope
    \/ RejectIncompleteScope
    \/ OfferRecoveryPage
    \/ CommitRecoveryPage
    \/ OfferCompletionRetry
    \/ CommitCompletionRetry
    \/ TerminalStutter

Spec == Init /\ [][Next]_vars

TypeOK == state \in StateType

ContinuationShapeValid ==
    /\ state.request.pageDone = (state.request.successor = NoToken)
    /\ state.request.pageDone =
       (state.request.continuationDigest = NoDigest)

CatalogRejectionPreservesQueue ==
    state.phase = "catalog-rejected" =>
        /\ ~state.request.catalogMember /\ state.request.pageAuthorized
        /\ state.catalogRejected /\ state.receipt = "admission-reject"
        /\ QueueView(state) = InitialQueue

AuthorizationRejectionPreservesQueue ==
    state.phase = "authorization-rejected" =>
        /\ state.request.catalogMember /\ ~state.request.pageAuthorized
        /\ state.authorizationRejected /\ state.receipt = "admission-reject"
        /\ QueueView(state) = InitialQueue

ChildShapeRejectionPreservesQueue ==
    state.phase = "child-shape-rejected" =>
        /\ ~state.request.childShapeValid /\ state.childShapeRejected
        /\ state.receipt = "child-shape-reject"
        /\ QueueView(state) = InitialQueue

ChildIdentityRejectionPreservesQueue ==
    state.phase = "child-identity-rejected" =>
        /\ state.request.childShapeValid /\ ~state.request.childIdentityValid
        /\ state.childIdentityRejected
        /\ state.receipt = "child-identity-reject"
        /\ QueueView(state) = InitialQueue

ExpiredValidRejectionPreservesQueue ==
    state.phase = "stale-rejected" =>
        /\ state.request.catalogMember /\ state.request.pageAuthorized
        /\ state.request.childShapeValid /\ state.request.childIdentityValid
        /\ ~state.request.leaseLive
        /\ state.request.chargedBytes <= PayloadCap
        /\ state.staleRejected /\ state.expiredValidRejected
        /\ state.receipt = "stale" /\ QueueView(state) = InitialQueue

OverCapPreservesQueue ==
    state.phase = "overcap-rejected" =>
        /\ state.request.chargedBytes = PayloadCap + 1
        /\ state.receipt = "payload-limit" /\ state.overCapRejected
        /\ QueueView(state) = InitialQueue

RetryCommitsExactCharge ==
    state.phase = "success" =>
        /\ state.catalogRejected /\ state.authorizationRejected
        /\ state.childShapeRejected /\ state.childIdentityRejected
        /\ state.staleRejected /\ state.expiredValidRejected
        /\ state.overCapRejected /\ state.retryAccepted
        /\ state.request.catalogMember /\ state.request.pageAuthorized
        /\ state.request.childShapeValid /\ state.request.childIdentityValid
        /\ state.request.leaseLive
        /\ state.request.chargedBytes = PayloadCap
        /\ ~state.request.pageDone /\ state.request.pageRows = 1
        /\ state.request.successor = FirstSuccessor
        /\ state.request.continuationDigest = FirstDigest
        /\ state.receipt = "typed-commit" /\ state.token = FirstSuccessor
        /\ state.acceptedPages = 1 /\ state.stagedRows = 1
        /\ state.digestHistory = {FirstDigest}
        /\ state.downstreamQueue = ChildTasks
        /\ state.scopeOutcome = "none" /\ ~state.complete
        /\ state.publication = "none"

LimitRetryFollowsOverCapRejection ==
    state.phase \in {"limit-overcap-rejected", "limit-retry-offer",
                      "limit-retry-success"} =>
        state.limitOverCapRejected

LimitRejectionPreservesEvidence ==
    state.phase = "limit-overcap-rejected" =>
        /\ state.limitOverCapRejected
        /\ state.request.chargedBytes = PayloadCap + 1
        /\ state.receipt = "payload-limit"
        /\ state.token = FirstSuccessor
        /\ state.acceptedPages = 1 /\ state.stagedRows = 1
        /\ state.digestHistory = {FirstDigest}
        /\ state.downstreamQueue = ChildTasks
        /\ ~state.complete /\ state.publication = "none"
        /\ state.scopeOutcome = "none"

LimitRetryPreservesEvidence ==
    state.phase = "limit-retry-success" =>
        /\ state.limitOverCapRejected
        /\ state.request.chargedBytes = PayloadCap
        /\ state.receipt = "typed-commit"
        /\ state.token = EmptySuccessor
        /\ state.acceptedPages = 2 /\ state.stagedRows = 2
        /\ state.digestHistory = {FirstDigest, SecondDigest}
        /\ state.downstreamQueue = ChildTasks
        /\ ~state.complete /\ state.publication = "none"
        /\ state.scopeOutcome = "none"

LimitRetryPreservesScope ==
    state.phase = "limit-retry-success" =>
        /\ state.scopeOutcome = "none" /\ ~state.emptyAccepted
        /\ ~state.request.pageDone /\ state.request.pageRows = 1
        /\ state.request.successor = EmptySuccessor
        /\ state.request.continuationDigest = SecondDigest
        /\ state.receipt = "typed-commit" /\ state.token = EmptySuccessor
        /\ state.acceptedPages = 2 /\ state.stagedRows = 2
        /\ state.digestHistory = {FirstDigest, SecondDigest}
        /\ state.downstreamQueue = ChildTasks
        /\ ~state.complete /\ state.publication = "none"

EmptyContinuationPreservesScope ==
    state.phase = "edge" =>
        /\ state.scopeOutcome = "none" /\ state.emptyAccepted
        /\ ~state.request.pageDone /\ state.request.pageRows = 0
        /\ state.request.successor = EmptySuccessor
        /\ state.request.continuationDigest = SecondDigest
        /\ state.receipt = "typed-commit" /\ state.token = EmptySuccessor
        /\ state.acceptedPages = 2 /\ state.stagedRows = 1
        /\ state.digestHistory = {FirstDigest, SecondDigest}
        /\ state.downstreamQueue = ChildTasks
        /\ ~state.complete /\ state.publication = "none"

RepeatedPageMarksPartial ==
    state.phase \in {"partial-offer", "partial-completion-offer", "adverse"} =>
        /\ state.scopeOutcome = "partial"
        /\ state.token = EmptySuccessor
        /\ state.acceptedPages = 2 /\ state.stagedRows = 1
        /\ state.digestHistory = {FirstDigest, SecondDigest}
        /\ state.downstreamQueue = ChildTasks
        /\ ~state.complete /\ state.publication = "none"

ReplayRejectionUsesAcceptedContinuation ==
    state.phase = "partial-offer" =>
        /\ state.request.successor = FirstSuccessor
        /\ state.request.continuationDigest = FirstDigest
        /\ state.request.continuationDigest \in state.digestHistory
        /\ ~state.request.pageDone /\ state.request.pageRows = 1
        /\ state.scopeOutcome = "partial" /\ state.receipt = "stale"
        /\ state.token = EmptySuccessor

PartialRejectionPreservesAcceptedPage ==
    state.phase = "adverse" =>
        /\ state.scopeOutcome = "partial" /\ state.partialRejected
        /\ state.request.pageDone /\ state.request.pageRows = 1
        /\ state.request.successor = NoToken
        /\ state.request.continuationDigest = NoDigest
        /\ state.receipt = "stale" /\ state.token = EmptySuccessor
        /\ state.acceptedPages = 2 /\ state.stagedRows = 1
        /\ state.digestHistory = {FirstDigest, SecondDigest}
        /\ state.downstreamQueue = ChildTasks
        /\ ~state.complete /\ state.publication = "none"

CompletionRequiresDonePage ==
    state.complete =>
        /\ state.phase \in {"completed", "recovered"}
        /\ state.request.catalogMember /\ state.request.pageAuthorized
        /\ state.request.childShapeValid /\ state.request.childIdentityValid
        /\ state.request.leaseLive /\ state.request.pageDone
        /\ state.request.pageRows = 1
        /\ state.request.successor = NoToken
        /\ state.request.continuationDigest = NoDigest
        /\ state.scopeOutcome = "complete"
        /\ state.receipt = "typed-commit"
        /\ state.token = NoToken /\ state.acceptedPages = 3
        /\ state.stagedRows = 2
        /\ state.digestHistory = {FirstDigest, SecondDigest}
        /\ state.publication = "published"
        /\ state.downstreamQueue = ChildTasks

RecoveryPreservesEvidence ==
    state.phase = "recovered" =>
        /\ state.partialRejected /\ state.retryAccepted
        /\ state.emptyAccepted /\ state.catalogRejected
        /\ state.authorizationRejected /\ state.childShapeRejected
        /\ state.childIdentityRejected /\ state.staleRejected
        /\ state.expiredValidRejected /\ state.overCapRejected
        /\ state.complete /\ state.scopeOutcome = "complete"
        /\ state.publication = "published"
        /\ state.receipt = "typed-commit"
        /\ state.acceptedPages = 3 /\ state.stagedRows = 2
        /\ state.digestHistory = {FirstDigest, SecondDigest}
        /\ state.token = NoToken /\ state.downstreamQueue = ChildTasks

DownstreamWorkPreserved ==
    state.phase \in {"success", "limit-overcap-offer",
                     "limit-overcap-rejected", "limit-retry-offer",
                     "limit-retry-success", "empty-offer", "edge",
                     "repeat-offer", "partial-offer",
                     "partial-completion-offer", "adverse",
                     "recovery-offer", "recovered", "completion-offer",
                     "completed"} => state.downstreamQueue = ChildTasks

PartialScopeNeverPublished ==
    state.scopeOutcome = "partial" =>
        /\ ~state.complete /\ state.publication = "none"

Safety ==
    /\ TypeOK
    /\ ContinuationShapeValid
    /\ CatalogRejectionPreservesQueue
    /\ AuthorizationRejectionPreservesQueue
    /\ ChildShapeRejectionPreservesQueue
    /\ ChildIdentityRejectionPreservesQueue
    /\ ExpiredValidRejectionPreservesQueue
    /\ OverCapPreservesQueue
    /\ RetryCommitsExactCharge
    /\ LimitRetryFollowsOverCapRejection
    /\ LimitRejectionPreservesEvidence
    /\ LimitRetryPreservesEvidence
    /\ LimitRetryPreservesScope
    /\ EmptyContinuationPreservesScope
    /\ RepeatedPageMarksPartial
    /\ PartialRejectionPreservesAcceptedPage
    /\ CompletionRequiresDonePage
    /\ RecoveryPreservesEvidence
    /\ DownstreamWorkPreserved
    /\ PartialScopeNeverPublished

ReachedSuccess ==
    /\ state.phase = "success" /\ state.retryAccepted
    /\ state.catalogRejected /\ state.authorizationRejected
    /\ state.childShapeRejected /\ state.childIdentityRejected
    /\ state.staleRejected /\ state.expiredValidRejected
    /\ state.overCapRejected /\ state.request.chargedBytes = PayloadCap
    /\ state.receipt = "typed-commit" /\ state.token = FirstSuccessor
    /\ state.acceptedPages = 1 /\ state.stagedRows = 1
    /\ state.digestHistory = {FirstDigest}
    /\ state.downstreamQueue = ChildTasks
    /\ ~state.complete /\ state.publication = "none"

ReachedCatalogRejection ==
    /\ state.phase = "catalog-rejected" /\ state.catalogRejected
    /\ ~state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.receipt = "admission-reject"
    /\ QueueView(state) = InitialQueue

ReachedAuthorizationRejection ==
    /\ state.phase = "authorization-rejected"
    /\ state.catalogRejected /\ state.authorizationRejected
    /\ state.request.catalogMember /\ ~state.request.pageAuthorized
    /\ state.receipt = "admission-reject"
    /\ QueueView(state) = InitialQueue

ReachedChildShapeRejection ==
    /\ state.phase = "child-shape-rejected"
    /\ state.childShapeRejected /\ ~state.request.childShapeValid
    /\ state.receipt = "child-shape-reject"
    /\ QueueView(state) = InitialQueue

ReachedChildIdentityRejection ==
    /\ state.phase = "child-identity-rejected"
    /\ state.childIdentityRejected /\ state.request.childShapeValid
    /\ ~state.request.childIdentityValid
    /\ state.receipt = "child-identity-reject"
    /\ QueueView(state) = InitialQueue

ReachedExpiredValidRejection ==
    /\ state.phase = "stale-rejected" /\ state.expiredValidRejected
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.childShapeValid /\ state.request.childIdentityValid
    /\ ~state.request.leaseLive
    /\ state.request.chargedBytes <= PayloadCap
    /\ state.receipt = "stale" /\ QueueView(state) = InitialQueue

ReachedOverCapRejection ==
    /\ state.phase = "overcap-rejected" /\ state.overCapRejected
    /\ state.request.catalogMember /\ state.request.pageAuthorized
    /\ state.request.leaseLive
    /\ state.request.chargedBytes = PayloadCap + 1
    /\ state.receipt = "payload-limit"
    /\ QueueView(state) = InitialQueue

ReachedEdge ==
    /\ state.phase = "edge" /\ state.retryAccepted /\ state.emptyAccepted
    /\ ~state.request.pageDone /\ state.request.pageRows = 0
    /\ state.request.successor = EmptySuccessor
    /\ state.request.continuationDigest = SecondDigest
    /\ state.receipt = "typed-commit" /\ state.token = EmptySuccessor
    /\ state.acceptedPages = 2 /\ state.stagedRows = 1
    /\ state.digestHistory = {FirstDigest, SecondDigest}
    /\ state.downstreamQueue = ChildTasks
    /\ ~state.complete /\ state.publication = "none"

ReachedRepeatedPartial ==
    /\ state.phase = "partial-offer" /\ state.scopeOutcome = "partial"
    /\ state.receipt = "stale" /\ state.token = EmptySuccessor
    /\ state.acceptedPages = 2 /\ state.stagedRows = 1
    /\ state.digestHistory = {FirstDigest, SecondDigest}
    /\ state.downstreamQueue = ChildTasks
    /\ ~state.complete /\ state.publication = "none"

ReachedAdverse ==
    /\ state.phase = "adverse" /\ state.partialRejected
    /\ state.scopeOutcome = "partial" /\ state.receipt = "stale"
    /\ state.token = EmptySuccessor /\ state.acceptedPages = 2
    /\ state.stagedRows = 1 /\ state.downstreamQueue = ChildTasks
    /\ state.request.pageDone /\ state.request.pageRows = 1
    /\ state.request.successor = NoToken
    /\ state.request.continuationDigest = NoDigest
    /\ ~state.complete /\ state.publication = "none"

ReachedCompletionOffer ==
    /\ state.phase = "completion-offer" /\ state.request.pageDone
    /\ state.request.pageRows = 1 /\ state.request.successor = NoToken
    /\ state.request.continuationDigest = NoDigest
    /\ state.scopeOutcome = "none" /\ state.token = EmptySuccessor
    /\ state.acceptedPages = 2 /\ state.stagedRows = 1
    /\ state.downstreamQueue = ChildTasks /\ state.receipt = "none"
    /\ ~state.complete /\ state.publication = "none"

ReachedCompletion ==
    /\ state.phase = "completed" /\ ~state.partialRejected
    /\ state.scopeOutcome = "complete" /\ state.complete
    /\ state.receipt = "typed-commit" /\ state.token = NoToken
    /\ state.acceptedPages = 3 /\ state.stagedRows = 2
    /\ state.digestHistory = {FirstDigest, SecondDigest}
    /\ state.downstreamQueue = ChildTasks
    /\ state.publication = "published"

ReachedRecovery ==
    /\ state.phase = "recovered" /\ state.partialRejected
    /\ state.scopeOutcome = "complete" /\ state.complete
    /\ state.receipt = "typed-commit" /\ state.token = NoToken
    /\ state.acceptedPages = 3 /\ state.stagedRows = 2
    /\ state.digestHistory = {FirstDigest, SecondDigest}
    /\ state.downstreamQueue = ChildTasks
    /\ state.publication = "published"

ReachedLimitRejection ==
    /\ state.phase = "limit-overcap-rejected"
    /\ state.limitOverCapRejected
    /\ state.request.chargedBytes = PayloadCap + 1
    /\ state.receipt = "payload-limit" /\ state.token = FirstSuccessor
    /\ state.acceptedPages = 1 /\ state.stagedRows = 1
    /\ state.digestHistory = {FirstDigest}
    /\ state.downstreamQueue = ChildTasks
    /\ ~state.complete /\ state.publication = "none"

ReachedLimitRetry ==
ReachedLimitRetry ==
    /\ state.phase = "limit-retry-success"
    /\ state.limitOverCapRejected
    /\ state.request.chargedBytes = PayloadCap
    /\ state.receipt = "typed-commit" /\ state.token = EmptySuccessor
    /\ state.acceptedPages = 2 /\ state.stagedRows = 2
    /\ state.digestHistory = {FirstDigest, SecondDigest}
    /\ state.downstreamQueue = ChildTasks
    /\ ~state.complete /\ state.publication = "none"

ReachedCompletionEvidence ==
    \/ /\ state.phase = "completion-offer"
       /\ state.token = EmptySuccessor
       /\ state.acceptedPages = 2 /\ state.stagedRows = 1
       /\ state.digestHistory = {FirstDigest, SecondDigest}
       /\ state.downstreamQueue = ChildTasks
       /\ ~state.complete /\ state.publication = "none"
    \/ /\ state.phase = "completed"
       /\ state.request.pageDone /\ state.request.pageRows = 1
       /\ state.request.successor = NoToken
       /\ state.request.continuationDigest = NoDigest
       /\ state.token = NoToken
       /\ state.acceptedPages = 3 /\ state.stagedRows = 2
       /\ state.digestHistory = {FirstDigest, SecondDigest}
       /\ state.downstreamQueue = ChildTasks
       /\ state.complete /\ state.publication = "published"

NotReachedSuccess == ~ReachedSuccess
NotReachedCatalogRejection == ~ReachedCatalogRejection
NotReachedEdge == ~ReachedEdge
NotReachedRepeatedPartial == ~ReachedRepeatedPartial
NotReachedAdverse == ~ReachedAdverse
NotReachedCompletion == ~ReachedCompletion
NotReachedCompletionEvidence == ~ReachedCompletionEvidence
NotReachedRecovery == ~ReachedRecovery
NotReachedLimitRejection == ~ReachedLimitRejection
NotReachedLimitRetry == ~ReachedLimitRetry
NotReachedOverCapRejection == ~ReachedOverCapRejection
NotReachedAuthorizationRejection == ~ReachedAuthorizationRejection
NotReachedChildShapeRejection == ~ReachedChildShapeRejection
NotReachedChildIdentityRejection == ~ReachedChildIdentityRejection
NotReachedExpiredValidRejection == ~ReachedExpiredValidRejection

====
