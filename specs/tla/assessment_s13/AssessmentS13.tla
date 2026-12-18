---- MODULE AssessmentS13 ----
EXTENDS Naturals, FiniteSets

CONSTANTS NowMax, GenerationMax, LeaseDuration, HistoryMax

VARIABLES now, leaseStart, lease, generation, token, digestHistory, outcome, prefixAuthority,
          childWork, childDigestHistory, childLeaseStart, childLease, childGeneration, childToken,
          stage, stagedRows, publication, publishedRows,
          requestScope, requestGeneration, requestToken, requestObservedAt, fenceRejections,
          page, receipt, requestDigest, submittedSuccessor, nextToken, rows, admittedChildren,
          checkpointContent, checkpointManifest, restoreStatus

Root == <<leaseStart, lease, generation, token, digestHistory, outcome, prefixAuthority>>
Child == <<childWork, childDigestHistory, childLeaseStart, childLease, childGeneration, childToken>>
Queue == <<Root, Child>>
Stage == <<stage, stagedRows>>
Publication == <<publication, publishedRows>>
Request == <<requestScope, requestGeneration, requestToken, requestObservedAt>>
Reply == <<page, receipt, requestDigest, submittedSuccessor, nextToken, rows, admittedChildren>>
QueueVars == <<now, Queue, Stage, Publication, Request, Reply, fenceRejections>>
RestoreVars == <<checkpointContent, checkpointManifest, restoreStatus>>
vars == <<QueueVars, RestoreVars>>

LeaseMax == NowMax + LeaseDuration
RowsPerPage == 1
RowMax == RowsPerPage * (HistoryMax + 2)
Digests == {1, 2, 3}
EmptyToken == 1
PreseededToken == 2
FlaggedToken == 3
OrdinaryTokens == {EmptyToken, PreseededToken}
Tokens == OrdinaryTokens
RootTokens == Tokens \cup {FlaggedToken}
ChildStart == 4
MissingPartialToken == 5
ChildFencedTokens == {FlaggedToken, MissingPartialToken}
ChildContinuationTokens == Tokens \cup ChildFencedTokens
ChildTokens == ChildContinuationTokens \cup {0, ChildStart}
Scopes == {"root", "child"}
MalformedPageKinds == {"malformed-continuation", "malformed-terminal"}
AccountRejectionKinds == {"foreign-evidence", "foreign-child"}
Pages == {"none", "page", "empty", "stale", "done", "finish", "repeat",
          "partial", "limit", "child-page", "child-done", "child-finish", "child-partial", "child-repeat",
          "child-limit", "closed", "interrupted", "interrupted-freeze",
          "flagged-continuation", "flagged-repeat"} \cup MalformedPageKinds \cup AccountRejectionKinds
Receipts == {"none", "commit", "repeat", "settled", "reject"}
Outcomes == {"open", "complete", "partial"}
ChildWorks == {"none", "pending", "unavailable", "complete", "partial"}
ChildAdmissionWork == {"pending", "unavailable"}
SweepId == "sweep"
LeaseAccount == "local"
ForeignAccount == "foreign"
ChildSeed(work) == [scope |-> "child", sweep |-> SweepId, account |-> LeaseAccount,
                    token |-> ChildStart, unavailable |-> work = "unavailable"]
childAdmitted == admittedChildren # <<>>
Stages == {"open", "discarded", "frozen"}
Publications == {"none", "published", "withheld"}

HistoryUsed == Cardinality(digestHistory) + Cardinality(childDigestHistory)
ChildSettled == childWork \in {"complete", "partial"}
Drained == outcome # "open" /\ childWork # "pending"
CompleteSweep == outcome = "complete" /\ childWork \in {"none", "complete", "unavailable"}
RootRetirementEligible == outcome = "complete" /\ prefixAuthority

RootCursorValid(cursor, history, settlement, prefix, g) ==
    /\ (prefix => g > 0)
    /\ (cursor = FlaggedToken => history # {} /\ settlement # "complete")
    /\ (settlement = "open" =>
         /\ (cursor = 0 => history = {} /\ (g = 0 \/ prefix))
         /\ (cursor # 0 /\ history = {} => cursor = PreseededToken /\ ~prefix))

ChildCursorValid(cursor, history, work) ==
    /\ (cursor \in ChildFencedTokens => history # {} /\ work \in {"pending", "partial"})
    /\ ((work = "pending" \/ (work \in {"complete", "partial"} /\ cursor # 0)) =>
         IF history = {} THEN cursor = ChildStart ELSE cursor \in ChildContinuationTokens)
    /\ (work = "partial" /\ cursor = 0 => history # {})

IncomingCursorValid ==
    IF requestScope = "root"
    THEN requestToken \in RootTokens \cup {0}
    ELSE requestToken \in ChildTokens

IncomingCursorPresent == requestToken # 0
SubmittedSuccessorPresent == submittedSuccessor # 0
SubmittedDigestPresent == requestDigest # 0
PageShape(done, successor, digest) ==
    done # (successor # 0) /\ done # (digest # 0)
SubmittedShape(done) == PageShape(done, submittedSuccessor, requestDigest)

ContinuationReplies == {"page", "empty", "child-page"}
TerminalReplies == {"done", "child-done"}
ReplayReplies == {"repeat", "child-repeat"}
MalformedRejection == receipt = "reject" /\ page \in MalformedPageKinds
AccountRejection == receipt = "reject" /\ page \in AccountRejectionKinds
FlaggedRejectionKinds == {"flagged-continuation", "flagged-repeat", "done", "finish"}
FlaggedRejection == receipt = "reject" /\ page \in FlaggedRejectionKinds
FlaggedRejectionDigests(kind) ==
    CASE kind = "flagged-continuation" -> Digests \ digestHistory
      [] kind = "flagged-repeat" -> digestHistory
      [] OTHER -> {0}

ChildFenceRejectionKinds == {"child-page", "child-done", "child-finish"}
ChildFenceRejection == receipt = "reject" /\ page \in ChildFenceRejectionKinds

NoCheckpoint == [absent |-> TRUE]
CheckpointSnapshot == [now |-> now, leaseStart |-> leaseStart, lease |-> lease,
                        generation |-> generation, token |-> token,
                        digestHistory |-> digestHistory, outcome |-> outcome,
                        prefixAuthority |-> prefixAuthority,
                        childWork |-> childWork, childDigestHistory |-> childDigestHistory,
                        childLeaseStart |-> childLeaseStart, childLease |-> childLease,
                        childGeneration |-> childGeneration, childToken |-> childToken,
                        stagedRows |-> stagedRows]
CheckpointRoot(snapshot) == <<snapshot.leaseStart, snapshot.lease, snapshot.generation,
                              snapshot.token, snapshot.digestHistory, snapshot.outcome,
                              snapshot.prefixAuthority>>
CheckpointChild(snapshot) == <<snapshot.childWork, snapshot.childDigestHistory,
                               snapshot.childLeaseStart, snapshot.childLease,
                               snapshot.childGeneration, snapshot.childToken>>
AdmittedChild(work) == <<work, {}, 0, 0, 0, ChildStart>>
AdmittedChildStates == {AdmittedChild(work) : work \in ChildAdmissionWork}
CheckpointHistoryUsed(snapshot) == Cardinality(snapshot.digestHistory)
                                   + Cardinality(snapshot.childDigestHistory)
CheckpointBytes(snapshot) == 8 + CheckpointHistoryUsed(snapshot)
CheckpointFor(snapshot) == [scope |-> "scope", bindings |-> "bindings", context |-> "context",
                             bytes |-> CheckpointBytes(snapshot), queue |-> snapshot]

CheckpointSnapshotTyped(snapshot) ==
    /\ snapshot.now \in 0..NowMax
    /\ snapshot.leaseStart \in 0..NowMax
    /\ snapshot.lease \in 0..LeaseMax
    /\ snapshot.generation \in 0..GenerationMax
    /\ snapshot.token \in RootTokens \cup {0}
    /\ snapshot.digestHistory \subseteq Digests
    /\ snapshot.outcome \in Outcomes
    /\ snapshot.prefixAuthority \in BOOLEAN
    /\ snapshot.childWork \in ChildWorks
    /\ snapshot.childDigestHistory \subseteq Digests
    /\ snapshot.childLeaseStart \in 0..NowMax
    /\ snapshot.childLease \in 0..LeaseMax
    /\ snapshot.childGeneration \in 0..GenerationMax
    /\ snapshot.childToken \in ChildTokens
    /\ snapshot.stagedRows \in 0..RowMax
    /\ CheckpointHistoryUsed(snapshot) <= HistoryMax
    /\ (snapshot.lease # 0 =>
         snapshot.generation > 0 /\ snapshot.outcome = "open"
         /\ snapshot.leaseStart <= snapshot.now /\ snapshot.leaseStart < snapshot.lease)
    /\ (snapshot.lease = 0 => snapshot.leaseStart = 0)
    /\ snapshot.leaseStart <= snapshot.now
    /\ (snapshot.outcome # "open" =>
         snapshot.generation > 0 /\ snapshot.lease = 0 /\ snapshot.leaseStart = 0)
    /\ (snapshot.childWork = "none" =>
         snapshot.childDigestHistory = {} /\ snapshot.childGeneration = 0 /\ snapshot.childToken = 0)
    /\ (snapshot.childWork # "none" =>
         snapshot.generation > 0
         /\ (snapshot.outcome # "open" \/ snapshot.digestHistory # {}))
    /\ (snapshot.childWork # "pending" =>
         snapshot.childLease = 0 /\ snapshot.childLeaseStart = 0)
    /\ (snapshot.childWork = "unavailable" =>
         snapshot.childDigestHistory = {} /\ snapshot.childGeneration = 0
         /\ snapshot.childToken = ChildStart)
    /\ (snapshot.childLease = 0 => snapshot.childLeaseStart = 0)
    /\ (snapshot.childLease # 0 =>
         snapshot.childGeneration > 0
         /\ snapshot.childLeaseStart <= snapshot.now
         /\ snapshot.childLeaseStart < snapshot.childLease)
    /\ (snapshot.childWork \in {"complete", "partial"} \/ snapshot.childDigestHistory # {} =>
         snapshot.childGeneration > 0)

CheckpointCursorsValid(snapshot) ==
    /\ RootCursorValid(snapshot.token, snapshot.digestHistory, snapshot.outcome,
                       snapshot.prefixAuthority, snapshot.generation)
    /\ ChildCursorValid(snapshot.childToken, snapshot.childDigestHistory, snapshot.childWork)

CheckpointContentTyped(content) ==
    IF content = NoCheckpoint
    THEN FALSE
    ELSE /\ content.scope = "scope"
         /\ content.bindings = "bindings"
         /\ content.context = "context"
         /\ content.bytes \in 8..(8 + HistoryMax)
         /\ CheckpointSnapshotTyped(content.queue)

CheckpointMatchesManifest(content) ==
    IF content = NoCheckpoint
    THEN FALSE
    ELSE /\ checkpointManifest # NoCheckpoint
         /\ CheckpointContentTyped(content)
         /\ content.queue = checkpointManifest
         /\ content.bytes = CheckpointBytes(content.queue)

CheckpointRestorable(content) ==
    IF CheckpointMatchesManifest(content) THEN CheckpointCursorsValid(content.queue) ELSE FALSE

TamperedQueue(snapshot) == [snapshot EXCEPT !.leaseStart = 0]
TamperedAvailability(snapshot) == [snapshot EXCEPT !.childWork = "pending"]
TamperedPrefixAuthority(snapshot) == [snapshot EXCEPT !.prefixAuthority = ~@]

QueueStart(startTokens) ==
    /\ now = 0
    /\ leaseStart = 0
    /\ lease = 0
    /\ generation = 0
    /\ token \in startTokens
    /\ digestHistory = {}
    /\ outcome = "open"
    /\ prefixAuthority = FALSE
    /\ childWork = "none"
    /\ childDigestHistory = {}
    /\ childLeaseStart = 0
    /\ childLease = 0
    /\ childGeneration = 0
    /\ childToken = 0
    /\ stage = "open"
    /\ stagedRows = 0
    /\ publication = "none"
    /\ publishedRows = 0
    /\ requestScope = "root"
    /\ requestGeneration = 0
    /\ requestToken = 0
    /\ requestObservedAt = 0
    /\ fenceRejections = {}
    /\ page = "none"
    /\ receipt = "none"
    /\ requestDigest = 0
    /\ submittedSuccessor = 0
    /\ nextToken = 0
    /\ rows = 0
    /\ admittedChildren = <<>>

QueueInit(startTokens) ==
    /\ QueueStart(startTokens)
    /\ checkpointContent = NoCheckpoint
    /\ checkpointManifest = NoCheckpoint
    /\ restoreStatus = "unvalidated"

Init == QueueInit({0})

FreshQueue == QueueStart({0})

SetRequest(scope, g, t, observed) ==
    /\ requestScope' = scope
    /\ requestGeneration' = g
    /\ requestToken' = t
    /\ requestObservedAt' = observed

SetReplyCore(kind, result, digest, successor, next, count) ==
    /\ page' = kind
    /\ receipt' = result
    /\ requestDigest' = digest
    /\ submittedSuccessor' = successor
    /\ nextToken' = next
    /\ rows' = count

SetReply(kind, result, digest, successor, next, count) ==
    /\ SetReplyCore(kind, result, digest, successor, next, count)
    /\ admittedChildren' = <<>>

NoReply == SetReply("none", "none", 0, 0, 0, 0)

AdvanceClock(target) ==
    /\ now < target
    /\ target <= NowMax
    /\ now' = target
    /\ UNCHANGED <<Queue, Stage, Publication, Request, Reply, fenceRejections>>

Tick == AdvanceClock(now + 1)

Quiesce ==
    /\ now = NowMax
    /\ UNCHANGED vars

Claim ==
    /\ outcome = "open"
    /\ generation < GenerationMax
    /\ now >= lease
    /\ generation' = generation + 1
    /\ leaseStart' = now
    /\ lease' = now + LeaseDuration
    /\ prefixAuthority' = (prefixAuthority \/ token = 0)
    /\ UNCHANGED <<now, token, digestHistory, outcome, Child, Stage, Publication, Request,
                   fenceRejections>>
    /\ NoReply

ClaimChild ==
    /\ childWork = "pending"
    /\ childGeneration < GenerationMax
    /\ now >= childLease
    /\ childGeneration' = childGeneration + 1
    /\ childLeaseStart' = now
    /\ childLease' = now + LeaseDuration
    /\ UNCHANGED <<now, Root, childWork, childDigestHistory, childToken, Stage, Publication, Request,
                   fenceRejections>>
    /\ NoReply

ScopeGeneration(scope) == IF scope = "root" THEN generation ELSE childGeneration
ScopeToken(scope) == IF scope = "root" THEN token ELSE childToken
ScopeHistory(scope) == IF scope = "root" THEN digestHistory ELSE childDigestHistory
ScopeDeadline(scope) == IF scope = "root" THEN lease ELSE childLease
FenceState(scope) ==
    IF scope = "root"
    THEN outcome = "open" /\ generation > 0
    ELSE childWork = "pending" /\ childGeneration > 0
ObservationInLease(scope) == requestObservedAt < ScopeDeadline(scope)
LiveFence(scope) == FenceState(scope) /\ ObservationInLease(scope)
MatchingRequest(scope) ==
    LiveFence(scope)
    /\ Request = <<scope, ScopeGeneration(scope), ScopeToken(scope), requestObservedAt>>

RootPageOpen == MatchingRequest("root") /\ stage = "open"
ChildPageOpen == MatchingRequest("child") /\ stage = "open"
CursorBlocksProgress(scope) ==
    IF scope = "root" THEN token = FlaggedToken ELSE childToken \in ChildFencedTokens

RenewRoot(duration) ==
    /\ MatchingRequest("root")
    /\ now < lease
    /\ now + duration \in (lease + 1)..LeaseMax
    /\ lease' = now + duration
    /\ UNCHANGED <<now, leaseStart, generation, token, digestHistory, outcome, prefixAuthority,
                   Child, Stage, Publication, Request, Reply, fenceRejections>>

OfferAt(scope, offeredToken, observed) ==
    /\ FenceState(scope)
    /\ ScopeDeadline(scope) > 0
    /\ observed \in 0..now
    /\ observed <= ScopeDeadline(scope)
    /\ SetRequest(scope, ScopeGeneration(scope), offeredToken, observed)
    /\ NoReply
    /\ UNCHANGED <<now, Queue, Stage, Publication, fenceRejections>>

Offer(scope, offeredTokens) ==
    \E t \in offeredTokens, observed \in 0..now : OfferAt(scope, t, observed)

OfferCurrent(scope) == Offer(scope, {ScopeToken(scope)})
OfferStale(scope) ==
    Offer(scope, IF scope = "root" THEN (RootTokens \cup {0}) \ {token}
                 ELSE IF childToken = ChildStart THEN {0} ELSE {ChildStart})

NoChildAdmission ==
    /\ UNCHANGED Child
    /\ admittedChildren' = <<>>

AdmitChildSeed(seed) ==
    /\ childWork = "none"
    /\ admittedChildren' = <<seed>>
    /\ childWork' = IF seed.unavailable THEN "unavailable" ELSE "pending"
    /\ childDigestHistory' = {}
    /\ childLeaseStart' = 0
    /\ childLease' = 0
    /\ childGeneration' = 0
    /\ childToken' = seed.token

AdmitChild == NoChildAdmission \/ \E work \in ChildAdmissionWork : AdmitChildSeed(ChildSeed(work))

RetainedDeadline(observed, keep, currentDeadline) ==
    LET requested == observed + keep
        minimum == currentDeadline + 1
    IN IF requested > minimum THEN requested ELSE minimum

AdvanceRootContinuation(kind, keep, digest, successor, count) ==
    /\ RootPageOpen
    /\ token # FlaggedToken
    /\ HistoryUsed < HistoryMax
    /\ digest \in Digests \ digestHistory
    /\ digestHistory' = digestHistory \cup {digest}
    /\ token' = successor
    /\ leaseStart' = IF keep > 0 THEN requestObservedAt ELSE 0
    /\ lease' = IF keep > 0 THEN RetainedDeadline(requestObservedAt, keep, lease) ELSE 0
    /\ lease' <= LeaseMax
    /\ stagedRows' = stagedRows + count
    /\ SetReplyCore(kind, "commit", digest, successor, successor, count)
    /\ UNCHANGED <<now, generation, outcome, prefixAuthority, stage, Publication, Request,
                   fenceRejections>>

SubmitContinuation(kind, pageRows, keep, successorTokens) ==
    \E d \in Digests \ digestHistory, t \in successorTokens, r \in pageRows :
        AdvanceRootContinuation(kind, keep, d, t, r) /\ AdmitChild

SubmitPage == SubmitContinuation("page", 1..RowsPerPage, 0, OrdinaryTokens)
SubmitEmpty == SubmitContinuation("empty", {0}, 0, OrdinaryTokens)
HoldPage == SubmitContinuation("page", 1..RowsPerPage, 1, OrdinaryTokens)
SubmitFlaggedSuccess == SubmitContinuation("page", 1..RowsPerPage, 1, {FlaggedToken})

Settle(settlement, kind, result, digest, successor, pageRows, clearCursor) ==
    /\ RootPageOpen
    /\ (token = FlaggedToken => kind = "partial")
    /\ \E r \in pageRows :
        /\ leaseStart' = 0
        /\ lease' = 0
        /\ token' = IF clearCursor THEN 0 ELSE token
        /\ outcome' = settlement
        /\ stagedRows' = stagedRows + r
        /\ SetReplyCore(kind, result, digest, successor, 0, r)
        /\ UNCHANGED <<now, generation, digestHistory, prefixAuthority, stage, Publication,
                       Request, fenceRejections>>

SubmitDone ==
    /\ Settle("complete", "done", "commit", 0, 0, 0..RowsPerPage, TRUE)
    /\ AdmitChild
FinishRoot ==
    /\ Settle("complete", "finish", "settled", 0, 0, {0}, FALSE)
    /\ NoChildAdmission
SettlePartial ==
    /\ Settle("partial", "partial", "settled", 0, 0, {0}, FALSE)
    /\ NoChildAdmission

ChildContinue(successorTokens) ==
    /\ ChildPageOpen
    /\ ~CursorBlocksProgress("child")
    /\ HistoryUsed < HistoryMax
    /\ \E d \in Digests \ childDigestHistory, t \in successorTokens, r \in 0..RowsPerPage :
        /\ childDigestHistory' = childDigestHistory \cup {d}
        /\ childToken' = t
        /\ childLeaseStart' = 0
        /\ childLease' = 0
        /\ stagedRows' = stagedRows + r
        /\ SetReply("child-page", "commit", d, t, t, r)
        /\ UNCHANGED <<now, Root, childWork, childGeneration, stage, Publication, Request,
                       fenceRejections>>

SettleChild(settlement, kind, result, digest, successor, pageRows, clearCursor) ==
    /\ ChildPageOpen
    /\ (CursorBlocksProgress("child") => kind = "child-partial")
    /\ \E r \in pageRows :
        /\ childWork' = settlement
        /\ childLeaseStart' = 0
        /\ childLease' = 0
        /\ childToken' = IF clearCursor THEN 0 ELSE childToken
        /\ stagedRows' = stagedRows + r
        /\ SetReply(kind, result, digest, successor, 0, r)
        /\ UNCHANGED <<now, Root, childDigestHistory, childGeneration, stage, Publication, Request,
                       fenceRejections>>

ChildDone == SettleChild("complete", "child-done", "commit", 0, 0, 0..RowsPerPage, TRUE)
FinishChild == SettleChild("complete", "child-finish", "settled", 0, 0, {0}, FALSE)
ChildPartial == SettleChild("partial", "child-partial", "settled", 0, 0, {0}, FALSE)

DiscardStage ==
    /\ stage = "open"
    /\ stage' = "discarded"
    /\ stagedRows' = 0
    /\ UNCHANGED <<now, Queue, Publication, Request, fenceRejections>>

RejectLimit(kind, digests) ==
    /\ HistoryUsed = HistoryMax
    /\ DiscardStage
    /\ \E d \in Digests \ digests, r \in 0..RowsPerPage :
        SetReply(kind, "reject", d, PreseededToken, 0, r)

InterruptSubmit ==
    /\ MatchingRequest(requestScope)
    /\ ~CursorBlocksProgress(requestScope)
    /\ DiscardStage
    /\ SetReply("interrupted", "reject", 0, 0, 0, 0)

InterruptFreeze ==
    /\ Drained
    /\ DiscardStage
    /\ SetReply("interrupted-freeze", "reject", 0, 0, 0, 0)

SubmitLimit == RootPageOpen /\ token # FlaggedToken /\ RejectLimit("limit", digestHistory)
ChildLimit ==
    ChildPageOpen /\ ~CursorBlocksProgress("child") /\ RejectLimit("child-limit", childDigestHistory)

Reject(kind, successor, digest) ==
    /\ SetReply(kind, "reject", digest, successor, 0, 0)
    /\ UNCHANGED <<now, Queue, Stage, Publication, Request, fenceRejections>>

NoChargedChild == [absent |-> TRUE]

ChargedChildMatches(seed) ==
    IF seed = NoChargedChild THEN TRUE
    ELSE seed.sweep = SweepId /\ seed.account = LeaseAccount

SubmitChargedContinuation(evidenceAccount, seed, digest, successor) ==
    /\ RootPageOpen
    /\ PageShape(FALSE, successor, digest)
    /\ IF evidenceAccount # LeaseAccount THEN Reject("foreign-evidence", successor, digest)
       ELSE IF ~ChargedChildMatches(seed) THEN Reject("foreign-child", successor, digest)
       ELSE /\ AdvanceRootContinuation("page", 1, digest, successor, RowsPerPage)
            /\ IF seed = NoChargedChild THEN NoChildAdmission ELSE AdmitChildSeed(seed)

RejectPage(done, successor, digest) ==
    /\ stage # "frozen"
    /\ IF ~PageShape(done, successor, digest)
       THEN Reject(IF done THEN "malformed-terminal" ELSE "malformed-continuation",
                   successor, digest)
       ELSE IF ~MatchingRequest(requestScope)
       THEN /\ requestGeneration > 0
            /\ SetReply("stale", "reject", digest, successor, 0, 0)
            /\ UNCHANGED <<now, Queue, Stage, Publication, Request>>
            /\ fenceRejections' = fenceRejections \cup {requestScope}
       ELSE /\ stage = "open" /\ CursorBlocksProgress(requestScope)
            /\ IF requestScope = "child"
               THEN Reject(IF done THEN "child-done" ELSE "child-page", successor, digest)
               ELSE LET kind == IF done THEN "done"
                                ELSE IF digest \in digestHistory THEN "flagged-repeat"
                                ELSE "flagged-continuation"
                    IN Reject(kind, successor, digest)

ReplayPage(successor, digest) ==
    /\ requestGeneration > 0
    /\ digest \in ScopeHistory(requestScope)
    /\ IF ~PageShape(FALSE, successor, digest)
       THEN RejectPage(FALSE, successor, digest)
       ELSE IF requestScope = "root"
       THEN /\ Settle("partial", "repeat", "repeat", digest, successor, 0..RowsPerPage, TRUE)
            /\ AdmitChild
       ELSE SettleChild("partial", "child-repeat", "repeat", digest, successor, 0..RowsPerPage, TRUE)

RejectStale ==
    /\ ~MatchingRequest(requestScope)
    /\ RejectPage(TRUE, 0, 0)

RejectFlagged(kind) ==
    /\ kind \in FlaggedRejectionKinds
    /\ RootPageOpen /\ token = FlaggedToken
    /\ CASE kind = "finish" -> Reject("finish", 0, 0)
         [] kind = "done" -> RejectPage(TRUE, 0, 0)
         [] OTHER -> LET candidates == FlaggedRejectionDigests(kind)
                     IN /\ candidates # {}
                        /\ RejectPage(FALSE, PreseededToken, CHOOSE d \in candidates : TRUE)

RejectChildFence(kind) ==
    /\ kind \in ChildFenceRejectionKinds
    /\ ChildPageOpen /\ CursorBlocksProgress("child")
    /\ CASE kind = "child-finish" -> Reject("child-finish", 0, 0)
         [] kind = "child-done" -> RejectPage(TRUE, 0, 0)
         [] OTHER -> \E d \in Digests : RejectPage(FALSE, PreseededToken, d)

RejectClosed ==
    /\ MatchingRequest(requestScope)
    /\ stage = "discarded"
    /\ Reject("closed", 0, 0)

Freeze ==
    /\ Drained
    /\ stage = "open"
    /\ stage' = "frozen"
    /\ IF receipt = "reject" THEN NoReply ELSE UNCHANGED Reply
    /\ UNCHANGED <<now, Queue, stagedRows, Publication, Request, fenceRejections>>

Publish ==
    /\ stage = "frozen"
    /\ Drained
    /\ CompleteSweep
    /\ publication = "none"
    /\ publication' = "published"
    /\ publishedRows' = stagedRows
    /\ UNCHANGED <<now, Queue, Stage, Request, Reply, fenceRejections>>

RefusePartial ==
    /\ stage = "frozen"
    /\ Drained
    /\ ~CompleteSweep
    /\ publication = "none"
    /\ publication' = "withheld"
    /\ UNCHANGED <<now, Queue, Stage, publishedRows, Request, Reply, fenceRejections>>

QueueNext ==
    \/ Tick
    \/ Quiesce
    \/ Claim
    \/ ClaimChild
    \/ \E scope \in Scopes : (OfferCurrent(scope) \/ OfferStale(scope))
    \/ SubmitPage
    \/ SubmitEmpty
    \/ SubmitFlaggedSuccess
    \/ SubmitDone
    \/ FinishRoot
    \/ \E kind \in FlaggedRejectionKinds : RejectFlagged(kind)
    \/ \E d \in ScopeHistory(requestScope), successor \in {0, EmptyToken} : ReplayPage(successor, d)
    \/ SettlePartial
    \/ ChildContinue(ChildContinuationTokens)
    \/ ChildDone
    \/ FinishChild
    \/ \E kind \in ChildFenceRejectionKinds : RejectChildFence(kind)
    \/ ChildPartial
    \/ SubmitLimit
    \/ ChildLimit
    \/ InterruptSubmit
    \/ InterruptFreeze
    \/ /\ requestGeneration > 0
       /\ \E digest \in {0, 1} : RejectPage(FALSE, 0, digest)
    \/ RejectStale
    \/ RejectClosed
    \/ Freeze
    \/ Publish
    \/ RefusePartial

RestartQueue ==
    /\ checkpointContent # NoCheckpoint
    /\ restoreStatus = "unvalidated"
    /\ ~FreshQueue
    /\ now' = 0
    /\ leaseStart' = 0
    /\ lease' = 0
    /\ generation' = 0
    /\ token' = 0
    /\ digestHistory' = {}
    /\ outcome' = "open"
    /\ prefixAuthority' = FALSE
    /\ childWork' = "none"
    /\ childDigestHistory' = {}
    /\ childLeaseStart' = 0
    /\ childLease' = 0
    /\ childGeneration' = 0
    /\ childToken' = 0
    /\ stage' = "open"
    /\ stagedRows' = 0
    /\ publication' = "none"
    /\ publishedRows' = 0
    /\ requestScope' = "root"
    /\ requestGeneration' = 0
    /\ requestToken' = 0
    /\ requestObservedAt' = 0
    /\ fenceRejections' = {}
    /\ NoReply
    /\ UNCHANGED <<RestoreVars>>

ActiveCheckpointShape ==
    /\ leaseStart > 0
    /\ lease # 0
    /\ outcome = "open"
    /\ generation > 0
    /\ childWork \in {"complete", "partial", "unavailable"}
    /\ childLease = 0

TerminalAuthorityShape ==
    /\ now = 0
    /\ generation = 1
    /\ outcome = "complete"
    /\ digestHistory = {}
    /\ childWork = "none"

CaptureCheckpoint ==
    /\ checkpointContent = NoCheckpoint
    /\ stage = "open"
    /\ restoreStatus = "unvalidated"
    /\ checkpointContent' = CheckpointFor(CheckpointSnapshot)
    /\ checkpointManifest' = CheckpointSnapshot
    /\ UNCHANGED <<QueueVars, restoreStatus>>

RestoreTamper ==
    /\ restoreStatus = "unvalidated"
    /\ checkpointContent # NoCheckpoint
    /\ checkpointContent.queue.lease > 0
    /\ checkpointContent.queue.leaseStart > 0
    /\ checkpointContent' = [checkpointContent EXCEPT !.queue = TamperedQueue(checkpointContent.queue)]
    /\ UNCHANGED <<checkpointManifest, restoreStatus, QueueVars>>

RestoreAvailabilityTamper ==
    /\ restoreStatus = "unvalidated"
    /\ checkpointContent # NoCheckpoint
    /\ checkpointContent.queue.childWork = "unavailable"
    /\ checkpointContent' =
         [checkpointContent EXCEPT !.queue = TamperedAvailability(checkpointContent.queue)]
    /\ UNCHANGED <<checkpointManifest, restoreStatus, QueueVars>>

RestorePrefixAuthorityTamper ==
    /\ restoreStatus = "unvalidated"
    /\ checkpointContent # NoCheckpoint
    /\ checkpointContent.queue.outcome = "complete"
    /\ checkpointContent.queue = checkpointManifest
    /\ checkpointContent' =
         [checkpointContent EXCEPT !.queue = TamperedPrefixAuthority(checkpointContent.queue)]
    /\ UNCHANGED <<checkpointManifest, restoreStatus, QueueVars>>

RestoreAccept ==
    /\ restoreStatus = "unvalidated"
    /\ FreshQueue
    /\ CheckpointRestorable(checkpointContent)
    /\ LET snapshot == checkpointContent.queue
       IN /\ now' = snapshot.now
          /\ leaseStart' = snapshot.leaseStart
          /\ lease' = snapshot.lease
          /\ generation' = snapshot.generation
          /\ token' = snapshot.token
          /\ digestHistory' = snapshot.digestHistory
          /\ outcome' = snapshot.outcome
          /\ prefixAuthority' = snapshot.prefixAuthority
          /\ childWork' = snapshot.childWork
          /\ childDigestHistory' = snapshot.childDigestHistory
          /\ childLeaseStart' = snapshot.childLeaseStart
          /\ childLease' = snapshot.childLease
          /\ childGeneration' = snapshot.childGeneration
          /\ childToken' = snapshot.childToken
          /\ stagedRows' = snapshot.stagedRows
    /\ SetRequest("root", 0, 0, 0)
    /\ NoReply
    /\ stage' = "open"
    /\ publication' = "none"
    /\ publishedRows' = 0
    /\ restoreStatus' = "accepted"
    /\ UNCHANGED <<fenceRejections, checkpointContent, checkpointManifest>>

RestoreReject ==
    /\ restoreStatus = "unvalidated"
    /\ FreshQueue
    /\ checkpointContent # NoCheckpoint
    /\ ~CheckpointRestorable(checkpointContent)
    /\ restoreStatus' = "rejected"
    /\ UNCHANGED <<checkpointContent, checkpointManifest, QueueVars>>

RunQueue ==
    /\ (checkpointContent = NoCheckpoint \/ restoreStatus = "accepted")
    /\ QueueNext
    /\ UNCHANGED RestoreVars

Next ==
    \/ RunQueue
    \/ RestartQueue
    \/ /\ stagedRows = 0
       /\ (ActiveCheckpointShape \/ TerminalAuthorityShape)
       /\ CaptureCheckpoint
    \/ RestoreTamper
    \/ RestoreAvailabilityTamper
    \/ RestorePrefixAuthorityTamper
    \/ RestoreAccept
    \/ RestoreReject
    \/ (restoreStatus = "rejected" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars
AuthoritySpec == QueueInit({0, PreseededToken}) /\ [][Next]_vars

TypeOK ==
    /\ now \in 0..NowMax
    /\ leaseStart \in 0..NowMax
    /\ lease \in 0..LeaseMax
    /\ generation \in 0..GenerationMax
    /\ token \in RootTokens \cup {0}
    /\ digestHistory \subseteq Digests
    /\ outcome \in Outcomes
    /\ prefixAuthority \in BOOLEAN
    /\ childWork \in ChildWorks
    /\ childDigestHistory \subseteq Digests
    /\ childLeaseStart \in 0..NowMax
    /\ childLease \in 0..LeaseMax
    /\ childGeneration \in 0..GenerationMax
    /\ childToken \in ChildTokens
    /\ stage \in Stages
    /\ stagedRows \in 0..RowMax
    /\ publication \in Publications
    /\ publishedRows \in 0..RowMax
    /\ requestScope \in Scopes
    /\ requestGeneration \in 0..GenerationMax
    /\ requestToken \in RootTokens \cup ChildTokens
    /\ requestObservedAt \in 0..NowMax
    /\ admittedChildren \in ({<<>>} \cup {<<ChildSeed(work)>> : work \in ChildAdmissionWork})
    /\ fenceRejections \subseteq Scopes
    /\ page \in Pages
    /\ receipt \in Receipts
    /\ requestDigest \in Digests \cup {0}
    /\ submittedSuccessor \in RootTokens \cup ChildContinuationTokens \cup {0}
    /\ nextToken \in RootTokens \cup ChildContinuationTokens \cup {0}
    /\ rows \in 0..RowsPerPage
    /\ (checkpointContent = NoCheckpoint \/ CheckpointContentTyped(checkpointContent))
    /\ (checkpointManifest = NoCheckpoint \/ CheckpointSnapshotTyped(checkpointManifest))
    /\ restoreStatus \in {"unvalidated", "accepted", "rejected"}

QueueSafety ==
    /\ IncomingCursorValid
    /\ (lease # 0 =>
         generation > 0 /\ outcome = "open" /\ leaseStart <= now /\ leaseStart < lease)
    /\ (lease = 0 => leaseStart = 0)
    /\ HistoryUsed <= HistoryMax
    /\ (outcome # "open" => generation > 0 /\ lease = 0 /\ leaseStart = 0)
    /\ RootCursorValid(token, digestHistory, outcome, prefixAuthority, generation)
    /\ (childWork = "none" => childDigestHistory = {} /\ childGeneration = 0 /\ childToken = 0)
    /\ (childAdmitted =>
         /\ page \in {"page", "empty", "done", "repeat"}
         /\ Child \in AdmittedChildStates
         /\ admittedChildren = <<ChildSeed(childWork)>>)
    /\ (childWork = "unavailable" => Child = AdmittedChild("unavailable"))
    /\ (childWork # "none" =>
         generation > 0 /\ (outcome # "open" \/ digestHistory # {}))
    /\ ChildCursorValid(childToken, childDigestHistory, childWork)
    /\ (childLease = 0 => childLeaseStart = 0)
    /\ (childWork # "pending" => childLease = 0 /\ childLeaseStart = 0)
    /\ (childLease # 0 =>
         childGeneration > 0 /\ childLeaseStart <= now /\ childLeaseStart < childLease)
    /\ (ChildSettled \/ childDigestHistory # {} => childGeneration > 0)

ReceiptSafety ==
    /\ (IF page \in ContinuationReplies /\ receipt = "commit"
         THEN nextToken = submittedSuccessor /\ nextToken # 0
         ELSE nextToken = 0)
    /\ (page \in {"page", "empty"} =>
         receipt = "commit"
         /\ (page = "empty" <=> rows = 0)
         /\ nextToken = token /\ token # 0 /\ outcome = "open"
         /\ (lease # 0 => leaseStart = requestObservedAt /\ leaseStart < lease)
         /\ requestDigest \in digestHistory)
    /\ (page \in {"page", "empty", "done", "finish", "repeat", "partial", "limit"} =>
         requestScope = "root" /\ requestGeneration = generation)
    /\ (page \in {"page", "empty", "done", "finish", "repeat"} /\ receipt # "reject" =>
         requestToken # FlaggedToken)
    /\ (page \in {"child-page", "child-done", "child-finish", "child-partial", "child-repeat", "child-limit"} =>
         requestScope = "child" /\ requestGeneration = childGeneration)
    /\ (page = "done" /\ receipt = "commit" =>
         requestDigest = 0 /\ nextToken = 0 /\ outcome = "complete" /\ token = 0)
    /\ (page = "finish" /\ receipt = "settled" =>
         requestDigest = 0 /\ nextToken = 0 /\ rows = 0
         /\ outcome = "complete" /\ token = requestToken)
    /\ (FlaggedRejection =>
         /\ RootPageOpen /\ token = FlaggedToken
         /\ requestDigest \in FlaggedRejectionDigests(page)
         /\ rows = 0 /\ ~childAdmitted)
    /\ (page \in {"flagged-continuation", "flagged-repeat"} => FlaggedRejection)
    /\ (page \in MalformedPageKinds =>
         MalformedRejection /\ stage # "frozen" /\ rows = 0 /\ ~childAdmitted)
    /\ (page \in AccountRejectionKinds =>
         AccountRejection /\ RootPageOpen /\ rows = 0 /\ ~childAdmitted)
    /\ (page = "repeat" =>
         receipt = "repeat" /\ requestDigest \in digestHistory
         /\ nextToken = 0 /\ outcome = "partial" /\ token = 0)
    /\ (page = "partial" =>
         receipt = "settled" /\ requestDigest = 0 /\ nextToken = 0 /\ rows = 0
         /\ outcome = "partial" /\ token = requestToken)
    /\ (page = "child-partial" =>
         receipt = "settled" /\ requestDigest = 0 /\ nextToken = 0 /\ rows = 0
         /\ childWork = "partial" /\ childToken = requestToken)
    /\ (page = "child-repeat" =>
         receipt = "repeat" /\ requestDigest \in childDigestHistory
         /\ requestToken \in Tokens /\ nextToken = 0
         /\ childWork = "partial" /\ childToken = 0 /\ ~childAdmitted)
    /\ (page = "child-page" /\ receipt # "reject" =>
         receipt = "commit" /\ requestDigest \in childDigestHistory
         /\ childWork = "pending" /\ childLease = 0 /\ childLeaseStart = 0
         /\ (IF Cardinality(childDigestHistory) = 1 THEN requestToken = ChildStart
             ELSE requestToken \in Tokens)
         /\ nextToken = childToken /\ nextToken \in ChildContinuationTokens)
    /\ (page \in {"child-done", "child-finish", "child-partial"} /\ receipt # "reject" =>
         IF childDigestHistory = {} THEN requestToken = ChildStart
         ELSE requestToken \in (IF page = "child-partial" THEN ChildContinuationTokens ELSE Tokens))
    /\ (page = "child-done" /\ receipt # "reject" =>
         receipt = "commit" /\ requestDigest = 0 /\ nextToken = 0
         /\ childWork = "complete" /\ childToken = 0)
    /\ (page = "child-finish" /\ receipt # "reject" =>
         receipt = "settled" /\ requestDigest = 0 /\ nextToken = 0 /\ rows = 0
         /\ childWork = "complete" /\ childToken = requestToken)
    /\ (ChildFenceRejection =>
         /\ ChildPageOpen /\ childToken \in ChildFencedTokens
         /\ rows = 0 /\ ~childAdmitted
         /\ (page # "child-page" => requestDigest = 0 /\ nextToken = 0))
    /\ (page = "limit" => requestDigest \in Digests \ digestHistory /\ HistoryUsed = HistoryMax)
    /\ (page = "child-limit" =>
         requestDigest \in Digests \ childDigestHistory /\ HistoryUsed = HistoryMax)
    /\ (receipt = "reject" =>
         page \in ({"stale", "limit", "child-limit", "closed", "interrupted",
                    "interrupted-freeze"} \cup FlaggedRejectionKinds \cup MalformedPageKinds
                    \cup ChildFenceRejectionKinds \cup AccountRejectionKinds))
    /\ (page \in {"interrupted", "interrupted-freeze", "closed"} =>
         receipt = "reject" /\ stage = "discarded" /\ rows = 0 /\ requestDigest = 0)
    /\ (page = "stale" => ~MatchingRequest(requestScope))

OutgoingShapeSafety ==
    /\ ((page \in ContinuationReplies /\ receipt = "commit") \/ receipt = "repeat" =>
         SubmittedShape(FALSE))
    /\ (page \in TerminalReplies /\ receipt = "commit" => SubmittedShape(TRUE))
    /\ (FlaggedRejection /\ page # "finish" => SubmittedShape(page = "done"))
    /\ (ChildFenceRejection /\ page # "child-finish" => SubmittedShape(page = "child-done"))
    /\ (page \in {"limit", "child-limit"} \/ AccountRejection => SubmittedShape(FALSE))
    /\ (MalformedRejection => ~SubmittedShape(page = "malformed-terminal"))

RestoreSafety ==
    /\ ((checkpointContent = NoCheckpoint) <=> (checkpointManifest = NoCheckpoint))
    /\ (checkpointContent # NoCheckpoint =>
         CheckpointContentTyped(checkpointContent)
         /\ checkpointContent.bytes = CheckpointBytes(checkpointContent.queue))
    /\ (restoreStatus = "accepted" =>
         /\ CheckpointRestorable(checkpointContent)
         /\ LET snapshot == checkpointContent.queue
            IN /\ (snapshot.outcome = "complete" => snapshot.token # FlaggedToken)
               /\ (snapshot.childWork = "complete" => snapshot.childToken \notin ChildFencedTokens))
    /\ (restoreStatus = "rejected" =>
         /\ checkpointContent # NoCheckpoint /\ ~CheckpointRestorable(checkpointContent)
         /\ FreshQueue)

StageSafety ==
    /\ stagedRows <= RowsPerPage *
         (HistoryUsed + (IF outcome = "open" THEN 0 ELSE 1)
          + (IF ChildSettled THEN 1 ELSE 0))
    /\ (stage = "discarded" => stagedRows = 0 /\ publication = "none")
    /\ (stage = "frozen" => Drained)
    /\ (publication = "published" =>
         stage = "frozen" /\ Drained /\ CompleteSweep /\ publishedRows = stagedRows)
    /\ (publication # "published" => publishedRows = 0)
    /\ (publication = "withheld" => stage = "frozen" /\ Drained /\ ~CompleteSweep)

ChildAdmissionEffect ==
    IF childAdmitted'
    THEN /\ childWork = "none"
         /\ \E work \in ChildAdmissionWork :
                /\ admittedChildren' = <<ChildSeed(work)>>
                /\ Child' = AdmittedChild(work)
         /\ page' \in {"page", "empty", "done", "repeat"}
    ELSE UNCHANGED Child

QueueEffects ==
    /\ ((digestHistory' # digestHistory \/ outcome' # outcome) => ChildAdmissionEffect)
    /\ (childWork = "none" /\ childWork' # "none" =>
         childAdmitted' /\ (digestHistory' # digestHistory \/ outcome' # outcome))
    /\ (childWork \in {"unavailable", "complete", "partial"} => UNCHANGED Child)
    /\ (token = FlaggedToken =>
         /\ UNCHANGED <<token, digestHistory>>
         /\ (outcome' # outcome =>
              /\ page' = "partial" /\ receipt' = "settled" /\ outcome' = "partial"
              /\ ~childAdmitted' /\ UNCHANGED <<Child, Stage, Publication>>))
    /\ (childToken \in ChildFencedTokens =>
         /\ UNCHANGED <<childToken, childDigestHistory>>
         /\ (childWork' # childWork =>
              /\ page' = "child-partial" /\ receipt' = "settled" /\ childWork' = "partial"
              /\ ~childAdmitted' /\ UNCHANGED <<Root, Stage, Publication>>))
    /\ (digestHistory' # digestHistory =>
            /\ MatchingRequest("root")
            /\ requestObservedAt < lease
            /\ stage = "open" /\ stage' = "open"
            /\ outcome = "open" /\ outcome' = "open"
            /\ HistoryUsed < HistoryMax
            /\ digestHistory' = digestHistory \cup {requestDigest'}
            /\ requestDigest' \in Digests \ digestHistory
            /\ generation' = generation
            /\ token' = nextToken'
            /\ ((leaseStart' = 0 /\ lease' = 0) \/
                 (leaseStart' = requestObservedAt /\ lease' = lease + 1))
            /\ stagedRows' = stagedRows + rows'
            /\ page' \in {"page", "empty"}
            /\ receipt' = "commit")
    /\ (outcome' # outcome =>
         /\ MatchingRequest("root")
         /\ requestObservedAt < lease
         /\ outcome = "open"
         /\ stage = "open" /\ stage' = "open"
         /\ leaseStart' = 0 /\ lease' = 0
         /\ UNCHANGED <<generation, digestHistory, prefixAuthority, Request>>
         /\ stagedRows' = stagedRows + rows'
         /\ CASE page' = "done" ->
                  outcome' = "complete" /\ token' = 0 /\ receipt' = "commit"
              [] page' = "repeat" ->
                  outcome' = "partial" /\ requestDigest' \in digestHistory
                  /\ token' = 0 /\ receipt' = "repeat"
              [] OTHER ->
                  <<page', outcome'>> \in {<<"finish", "complete">>, <<"partial", "partial">>}
                  /\ requestDigest' = 0 /\ token' = token /\ receipt' = "settled")
    /\ (childDigestHistory' # childDigestHistory =>
         childAdmitted' = FALSE
         /\ MatchingRequest("child")
         /\ requestObservedAt < childLease
         /\ childWork = "pending" /\ childWork' = "pending"
         /\ HistoryUsed < HistoryMax
         /\ requestDigest' \in Digests \ childDigestHistory
         /\ childDigestHistory' = childDigestHistory \cup {requestDigest'}
         /\ childGeneration' = childGeneration
         /\ childToken' = nextToken' /\ nextToken' \in ChildContinuationTokens
         /\ childLeaseStart' = 0 /\ childLease' = 0
         /\ UNCHANGED Root
         /\ stage = "open" /\ stage' = "open"
         /\ stagedRows' = stagedRows + rows'
         /\ page' = "child-page" /\ receipt' = "commit")
    /\ (childWork = "pending" /\ childWork' # "pending" =>
         ChildSettled'
         /\ childAdmitted' = FALSE
         /\ MatchingRequest("child")
         /\ requestObservedAt < childLease
         /\ childGeneration' = childGeneration
         /\ UNCHANGED childDigestHistory
         /\ childLeaseStart' = 0 /\ childLease' = 0
         /\ UNCHANGED Root
         /\ stage = "open" /\ stage' = "open"
         /\ stagedRows' = stagedRows + rows'
         /\ CASE page' = "child-done" ->
                  childWork' = "complete" /\ receipt' = "commit" /\ childToken' = 0
              [] page' = "child-repeat" ->
                  /\ childWork' = "partial" /\ receipt' = "repeat" /\ childToken' = 0
                  /\ requestDigest' \in childDigestHistory
                  /\ childToken \in Tokens /\ nextToken' = 0 /\ UNCHANGED Request
              [] OTHER ->
                  /\ <<page', childWork'>> \in {<<"child-finish", "complete">>,
                                               <<"child-partial", "partial">>}
                  /\ receipt' = "settled" /\ childToken' = childToken)
    /\ (generation' > generation =>
         outcome = "open" /\ outcome' = "open"
         /\ now >= lease
         /\ generation' = generation + 1
         /\ leaseStart' = now
         /\ lease' = now + LeaseDuration
         /\ prefixAuthority' = (prefixAuthority \/ token = 0)
         /\ UNCHANGED <<token, digestHistory, Child>>)
    /\ (generation' <= generation => UNCHANGED prefixAuthority)
    /\ (lease' > lease /\ generation' = generation /\ digestHistory' = digestHistory =>
         /\ MatchingRequest("root") /\ now < lease
         /\ UNCHANGED <<now, leaseStart, token, outcome, prefixAuthority, Child, Stage,
                        Publication, Request, Reply, fenceRejections>>)
    /\ (childGeneration' > childGeneration =>
         childWork = "pending" /\ childWork' = "pending"
         /\ now >= childLease
         /\ childGeneration' = childGeneration + 1
         /\ childLeaseStart' = now
         /\ childLease' = now + LeaseDuration
         /\ UNCHANGED <<Root, childWork, childDigestHistory, childToken>>)
    /\ (receipt' = "reject" => UNCHANGED Queue)
    /\ (FlaggedRejection' => RootPageOpen /\ token = FlaggedToken)
    /\ (ChildFenceRejection' => ChildPageOpen /\ childToken \in ChildFencedTokens)
    /\ (AccountRejection' => RootPageOpen)
    /\ (FlaggedRejection' \/ ChildFenceRejection' \/ MalformedRejection' \/ AccountRejection' =>
         /\ UNCHANGED <<Queue, Stage, Publication, Request, fenceRejections>>
         /\ (Reply' # Reply => UNCHANGED now))
    /\ (page' = "stale" /\ receipt' = "reject" =>
         fenceRejections' = fenceRejections \cup {requestScope})
    /\ (fenceRejections' # fenceRejections =>
         fenceRejections \subseteq fenceRejections'
         /\ fenceRejections' = fenceRejections \cup {requestScope}
         /\ page' = "stale" /\ receipt' = "reject")
    /\ (stage = "discarded" => UNCHANGED <<Stage, Publication>>)
    /\ (stage' = "discarded" /\ stage # "discarded" =>
         /\ stage = "open" /\ receipt' = "reject"
         /\ CASE page' = "interrupted" -> MatchingRequest(requestScope)
                                          /\ ~CursorBlocksProgress(requestScope)
              [] page' = "interrupted-freeze" -> Drained
              [] page' = "limit" -> MatchingRequest("root") /\ token # FlaggedToken
              [] OTHER -> page' = "child-limit" /\ ChildPageOpen /\ ~CursorBlocksProgress("child")
         /\ stagedRows' = 0 /\ UNCHANGED <<Queue, Publication, Request>>)
    /\ (page' = "closed" /\ Reply' # Reply =>
         /\ stage = "discarded" /\ MatchingRequest(requestScope) /\ receipt' = "reject"
         /\ UNCHANGED <<Queue, Stage, Publication, Request>>)
    /\ (stage' = "frozen" /\ stage # "frozen" =>
         stage = "open" /\ Drained
         /\ UNCHANGED <<Queue, stagedRows, Publication>>)
    /\ (publication' = "published" /\ publication # "published" =>
         publication = "none" /\ stage = "frozen" /\ Drained /\ CompleteSweep
         /\ publishedRows' = stagedRows)
    /\ (publication' = "withheld" /\ publication # "withheld" =>
         publication = "none" /\ stage = "frozen" /\ Drained /\ ~CompleteSweep
         /\ publishedRows' = 0)

EffectsSafe ==
    /\ (((checkpointContent = NoCheckpoint \/ restoreStatus = "accepted") /\ UNCHANGED RestoreVars) =>
         QueueEffects)
    /\ ((restoreStatus = "unvalidated" /\ checkpointContent # NoCheckpoint /\ UNCHANGED RestoreVars) =>
         FreshQueue')
    /\ (restoreStatus # "accepted" /\ restoreStatus' = "accepted" =>
         /\ restoreStatus = "unvalidated" /\ FreshQueue
         /\ CheckpointRestorable(checkpointContent)
         /\ LET snapshot == checkpointContent.queue
            IN /\ now' = snapshot.now
               /\ Queue' = <<CheckpointRoot(snapshot), CheckpointChild(snapshot)>>
               /\ Stage' = <<"open", snapshot.stagedRows>>
         /\ Request' = <<"root", 0, 0, 0>>
         /\ Reply' = <<"none", "none", 0, 0, 0, 0, <<>>>>
         /\ Publication' = <<"none", 0>>
         /\ UNCHANGED <<checkpointContent, checkpointManifest, fenceRejections>>)
    /\ (restoreStatus # "rejected" /\ restoreStatus' = "rejected" =>
         restoreStatus = "unvalidated" /\ FreshQueue
         /\ UNCHANGED <<checkpointContent, checkpointManifest, QueueVars>>)
    /\ (checkpointManifest = NoCheckpoint /\ checkpointManifest' # NoCheckpoint =>
         checkpointManifest' = CheckpointSnapshot
         /\ CheckpointCursorsValid(checkpointManifest')
         /\ checkpointContent' = CheckpointFor(CheckpointSnapshot))
    /\ (checkpointManifest # NoCheckpoint => UNCHANGED checkpointManifest)
    /\ (checkpointContent' # checkpointContent => UNCHANGED <<QueueVars, restoreStatus>>)

TransitionSafety == [][EffectsSafe]_vars

NotReachedHappy == ~(
    page = "child-done"
    /\ receipt = "commit"
    /\ outcome = "complete"
    /\ childWork = "complete" /\ childDigestHistory # {}
    /\ requestScope = "child" /\ requestGeneration = childGeneration
    /\ childGeneration > 1 /\ requestToken \in Tokens
    /\ HistoryUsed = HistoryMax
    /\ fenceRejections = Scopes
    /\ stage = "frozen"
    /\ publication = "published" /\ publishedRows = stagedRows
    /\ stagedRows >= 2)

NotReachedFailure == ~(
    page = "repeat"
    /\ receipt = "repeat"
    /\ outcome = "partial"
    /\ childWork = "partial" /\ childDigestHistory = {}
    /\ HistoryUsed = HistoryMax
    /\ stage = "frozen" /\ stagedRows > rows /\ rows > 0
    /\ publication = "withheld" /\ publishedRows = 0)

NotReachedChildRepeatWithheld == ~(
    /\ outcome = "complete" /\ digestHistory = {}
    /\ childWork = "partial" /\ childDigestHistory = {1} /\ HistoryUsed = HistoryMax
    /\ childGeneration = 2 /\ childToken = 0 /\ childLease = 0 /\ childLeaseStart = 0
    /\ Request = <<"child", childGeneration, PreseededToken, 0>>
    /\ Reply = <<"child-repeat", "repeat", 1, EmptyToken, 0, RowsPerPage, <<>>>>
    /\ Stage = <<"frozen", 3 * RowsPerPage>> /\ Publication = <<"withheld", 0>>)

NotReachedUnavailableRestorePublication == ~(
    restoreStatus = "accepted"
    /\ checkpointContent # NoCheckpoint
    /\ LET snapshot == checkpointContent.queue
       IN /\ snapshot.outcome = "open"
          /\ snapshot.childWork = "unavailable"
          /\ Child = CheckpointChild(snapshot)
          /\ Request = <<"root", snapshot.generation, snapshot.token, snapshot.now>>
    /\ page = "done" /\ receipt = "commit" /\ outcome = "complete"
    /\ nextToken = 0 /\ token = 0 /\ rows = RowsPerPage /\ ~childAdmitted
    /\ stage = "frozen" /\ publication = "published"
    /\ publishedRows = RowsPerPage)

NotReachedRestore == ~(
    restoreStatus = "accepted"
    /\ checkpointContent # NoCheckpoint
    /\ checkpointContent.queue.leaseStart > 0
    /\ checkpointContent.queue.childWork \in {"complete", "partial"}
    /\ checkpointContent.queue.childLease = 0
    /\ checkpointContent.queue.digestHistory # {}
    /\ Queue = <<CheckpointRoot(checkpointContent.queue), CheckpointChild(checkpointContent.queue)>>
    /\ now = checkpointContent.queue.now
    /\ stage = "open" /\ stagedRows = 0)

DeadlineStep ==
    /\ UNCHANGED RestoreVars
    /\ CASE generation = 0 -> Claim
         [] requestGeneration = 0 -> OfferCurrent("root")
         [] digestHistory = {} -> HoldPage
         [] now < lease /\ lease # 0 -> Tick
         [] page = "page" -> OfferCurrent("root") /\ requestObservedAt' = lease
         [] requestObservedAt = lease /\ lease # 0 -> RejectStale
         [] OTHER -> SubmitEmpty

DeadlineNext ==
    IF page = "empty" THEN UNCHANGED vars
    ELSE IF page = "stale"
         THEN /\ OfferCurrent("root") /\ requestObservedAt' + 1 = lease
              /\ UNCHANGED RestoreVars
         ELSE DeadlineStep

DeadlineSpec == Init /\ [][DeadlineNext]_vars
DeadlineSafety == [][QueueEffects]_vars

NotReachedRetry == ~(
    page = "empty" /\ receipt = "commit" /\ generation = 1
    /\ "root" \in fenceRejections /\ requestObservedAt + 1 = now
    /\ now = LeaseDuration + 1 /\ stagedRows = 1
    /\ Cardinality(digestHistory) = 2 /\ lease = 0)

RenewedDeadlineBeforeCheckpoint ==
    /\ UNCHANGED RestoreVars
    /\ IF generation = 0 THEN Claim
       ELSE IF now = 0 THEN AdvanceClock(99)
       ELSE IF requestGeneration = 0 THEN OfferAt("root", token, now)
       ELSE IF now < 100 THEN
           IF lease = 100 THEN RenewRoot(200 - now) ELSE AdvanceClock(100)
       ELSE IF requestObservedAt < now THEN
           OfferAt(requestScope, requestToken, now) /\ UNCHANGED requestGeneration
       ELSE HoldPage /\ ~childAdmitted'

RenewedDeadlineAfterRestore ==
    /\ UNCHANGED RestoreVars
    /\ IF now < 201 THEN AdvanceClock(201)
       ELSE IF page = "empty" THEN UNCHANGED vars
       ELSE IF page = "stale" THEN OfferAt("root", token, 200)
       ELSE IF requestGeneration = 0 THEN OfferAt("root", token, now)
       ELSE IF requestObservedAt = now THEN RejectStale
       ELSE SubmitEmpty /\ ~childAdmitted'

RenewedDeadlineNext ==
    IF checkpointContent = NoCheckpoint
    THEN IF digestHistory = {} THEN RenewedDeadlineBeforeCheckpoint ELSE CaptureCheckpoint
    ELSE IF restoreStatus = "accepted" THEN RenewedDeadlineAfterRestore
         ELSE IF FreshQueue THEN RestoreAccept ELSE RestartQueue

RenewedDeadlineSpec ==
    /\ Init
    /\ [][RenewedDeadlineNext]_vars
    /\ WF_vars(RenewedDeadlineNext)

RenewedDeadlineCheckpointSafety ==
    checkpointManifest # NoCheckpoint =>
        /\ checkpointManifest.now = 100
        /\ checkpointManifest.generation = 1
        /\ checkpointManifest.leaseStart = 100
        /\ checkpointManifest.lease = 201
        /\ Cardinality(checkpointManifest.digestHistory) = 1

RenewedDeadlineProgress == <>(
    restoreStatus = "accepted"
    /\ page = "empty" /\ receipt = "commit" /\ generation = 1
    /\ now = 201 /\ requestObservedAt = 200 /\ fenceRejections = {"root"}
    /\ Cardinality(digestHistory) = 2 /\ lease = 0 /\ stagedRows = RowsPerPage)

NotReachedPreClaimObservation == ~(
    requestObservedAt < leaseStart
    /\ MatchingRequest("root"))

NotReachedTamper == ~(
    restoreStatus = "rejected"
    /\ checkpointContent # NoCheckpoint
    /\ checkpointManifest # NoCheckpoint
    /\ checkpointContent.queue = TamperedQueue(checkpointManifest)
    /\ checkpointContent.queue # checkpointManifest
    /\ checkpointContent.bytes = CheckpointBytes(checkpointContent.queue)
    /\ CheckpointCursorsValid(checkpointContent.queue)
    /\ FreshQueue)

InvalidCompletedCursorInit ==
    /\ QueueStart({0})
    /\ restoreStatus = "unvalidated"
    /\ LET terminal == [CheckpointSnapshot EXCEPT !.generation = 1, !.outcome = "complete"]
       IN \/ \E history \in {{}, {1}} :
                 checkpointManifest = [terminal EXCEPT !.token = FlaggedToken, !.digestHistory = history]
          \/ \E fenced \in ChildFencedTokens :
                 checkpointManifest = [terminal EXCEPT !.childWork = "complete", !.childDigestHistory = {1},
                                                       !.childGeneration = 1, !.childToken = fenced]
    /\ checkpointContent = CheckpointFor(checkpointManifest)

InvalidCompletedCursorNext ==
    \/ RestoreAccept
    \/ RestoreReject
    \/ (restoreStatus # "unvalidated" /\ UNCHANGED vars)

InvalidCompletedCursorSpec ==
    /\ InvalidCompletedCursorInit
    /\ [][InvalidCompletedCursorNext]_vars
    /\ WF_vars(InvalidCompletedCursorNext)

InvalidCompletedCursorInput == CheckpointMatchesManifest(checkpointContent)

InvalidCompletedCursorRejected == <>(restoreStatus = "rejected" /\ FreshQueue)

NotReachedAvailabilityTamper == ~(
    restoreStatus = "rejected"
    /\ checkpointContent # NoCheckpoint
    /\ checkpointManifest # NoCheckpoint
    /\ checkpointManifest.childWork = "unavailable"
    /\ checkpointContent.queue = TamperedAvailability(checkpointManifest)
    /\ checkpointContent.bytes = CheckpointBytes(checkpointContent.queue)
    /\ CheckpointCursorsValid(checkpointContent.queue)
    /\ FreshQueue)

InterruptNext ==
    /\ UNCHANGED RestoreVars
    /\ IF page = "closed" THEN UNCHANGED vars
       ELSE IF page = "interrupted" THEN RejectClosed
       ELSE IF generation = 0 \/ lease = 0 THEN Claim
       ELSE IF requestGeneration # generation THEN OfferCurrent("root")
       ELSE IF digestHistory = {} THEN SubmitPage
       ELSE stagedRows > 0 /\ InterruptSubmit

InterruptSpec == Init /\ [][InterruptNext]_vars

NotReachedInterruptedPrefix == ~(
    generation = 2 /\ token = PreseededToken /\ digestHistory = {1}
    /\ Request = <<"root", generation, token, 0>> /\ MatchingRequest("root")
    /\ outcome = "open" /\ Child = AdmittedChild("pending")
    /\ HistoryUsed < HistoryMax
    /\ page = "closed" /\ receipt = "reject" /\ nextToken = 0 /\ ~childAdmitted
    /\ Stage = <<"discarded", 0>> /\ Publication = <<"none", 0>>)

RestoredTerminalAuthority ==
    /\ restoreStatus = "accepted"
    /\ TerminalAuthorityShape
    /\ checkpointContent.queue = CheckpointSnapshot
    /\ Stage = <<"frozen", 0>> /\ Publication = <<"published", 0>>

NotReachedFreshPrefixAuthority == ~(RestoredTerminalAuthority /\ RootRetirementEligible)
NotReachedPreseededPrefixAuthority == ~(RestoredTerminalAuthority /\ ~RootRetirementEligible)

NotReachedPrefixAuthorityTamper == ~(
    restoreStatus = "rejected"
    /\ checkpointContent # NoCheckpoint /\ checkpointManifest # NoCheckpoint
    /\ checkpointManifest.outcome = "complete"
    /\ checkpointContent.queue = TamperedPrefixAuthority(checkpointManifest)
    /\ checkpointContent.bytes = CheckpointBytes(checkpointManifest)
    /\ CheckpointCursorsValid(checkpointContent.queue)
    /\ FreshQueue)

NewTerminalChild == childAdmitted /\ Child \in AdmittedChildStates

NotReachedTerminalDoneChild == ~(
    NewTerminalChild
    /\ page = "done"
    /\ receipt = "commit"
    /\ outcome = "complete")

NotReachedTerminalRepeatChild == ~(
    NewTerminalChild
    /\ page = "repeat"
    /\ receipt = "repeat"
    /\ outcome = "partial"
    /\ requestDigest \in digestHistory)
NotReachedTerminalPartialChild == ~(
    page = "partial"
    /\ receipt = "settled"
    /\ outcome = "partial"
    /\ prefixAuthority /\ ~RootRetirementEligible
    /\ rows = 0
    /\ childWork = "none" /\ ~childAdmitted
    /\ digestHistory = {1}
    /\ requestToken = 2 /\ token = 2
    /\ stage = "frozen" /\ stagedRows = RowsPerPage
    /\ publication = "withheld" /\ publishedRows = 0)

NotReachedOutgoingContinuation == ~(
    page = "page" /\ receipt = "commit"
    /\ requestScope = "root" /\ requestGeneration = generation
    /\ requestToken = 0 /\ ~IncomingCursorPresent
    /\ SubmittedSuccessorPresent /\ SubmittedDigestPresent
    /\ nextToken = PreseededToken /\ requestDigest = 1
    /\ token = nextToken /\ digestHistory = {requestDigest}
    /\ generation = 1 /\ outcome = "open" /\ lease = 0
    /\ requestObservedAt = 0 /\ rows = RowsPerPage
    /\ stagedRows = RowsPerPage /\ stage = "open" /\ publication = "none")

NotReachedOutgoingMismatchAccepted == ~(
    ((page \in ContinuationReplies /\ receipt = "commit") \/ page \in ReplayReplies)
    /\ SubmittedSuccessorPresent # SubmittedDigestPresent)

NotReachedContinuationChild == ~(
    generation = 1
    /\ page = "page" /\ receipt = "commit" /\ outcome = "open"
    /\ Request = <<"root", generation, 0, 0>>
    /\ nextToken = 2 /\ token = 2
    /\ requestDigest = 1 /\ digestHistory = {1}
    /\ lease = 0
    /\ stage = "open" /\ rows = RowsPerPage /\ stagedRows = rows
    /\ publication = "none"
    /\ childAdmitted /\ Child = AdmittedChild("pending"))

NotReachedFlaggedSuccess == ~(
    /\ Reply = <<"page", "commit", 1, FlaggedToken, FlaggedToken, RowsPerPage, <<ChildSeed("pending")>>>>
    /\ Request = <<"root", 1, 0, 0>> /\ requestObservedAt < lease
    /\ generation = 1 /\ digestHistory = {1} /\ token = FlaggedToken /\ outcome = "open"
    /\ Child = AdmittedChild("pending")
    /\ Stage = <<"open", RowsPerPage>> /\ Publication = <<"none", 0>>)

FlaggedFullHistoryPrefix ==
    /\ token = FlaggedToken /\ HistoryUsed = HistoryMax /\ childWork = "none"
    /\ Stage = <<"open", RowsPerPage>> /\ Publication = <<"none", 0>>

FlaggedFullHistoryRejection ==
    /\ FlaggedFullHistoryPrefix /\ FlaggedRejection /\ RootPageOpen
    /\ rows = 0 /\ ~childAdmitted /\ SubmittedShape(FALSE)

MalformedAfterFlaggedPrefix ==
    /\ FlaggedFullHistoryPrefix /\ MalformedRejection /\ page = "malformed-continuation"
    /\ ~SubmittedSuccessorPresent /\ ~SubmittedDigestPresent
    /\ outcome = "open" /\ requestScope = "root" /\ requestGeneration = generation
    /\ ObservationInLease("root") /\ rows = 0 /\ ~childAdmitted /\ fenceRejections = {}

NotReachedMalformedBeforeStale == ~(
    MalformedAfterFlaggedPrefix /\ requestToken = PreseededToken /\ ~MatchingRequest("root"))

NotReachedMalformedBeforeFlagged == ~(
    MalformedAfterFlaggedPrefix /\ RootPageOpen)

NotReachedFlaggedContinuationRejectedUnchanged == ~(
    FlaggedFullHistoryRejection /\ page = "flagged-continuation"
    /\ requestDigest \in Digests \ digestHistory)

NotReachedFlaggedRepeatRejectedUnchanged == ~(
    FlaggedFullHistoryRejection /\ page = "flagged-repeat"
    /\ requestDigest \in digestHistory)

NotReachedFlaggedDoneRejectedUnchanged == ~(
    page = "done" /\ receipt = "reject"
    /\ requestScope = "root" /\ requestGeneration = generation
    /\ requestToken = FlaggedToken /\ requestObservedAt < lease
    /\ requestDigest = 0 /\ nextToken = 0 /\ rows = 0
    /\ token = FlaggedToken /\ outcome = "open" /\ lease # 0
    /\ digestHistory # {} /\ stage = "open" /\ stagedRows = RowsPerPage
    /\ publication = "none")

NotReachedFlaggedFinishRejectedUnchanged == ~(
    page = "finish" /\ receipt = "reject"
    /\ requestScope = "root" /\ requestGeneration = generation
    /\ requestToken = FlaggedToken /\ requestObservedAt < lease
    /\ requestDigest = 0 /\ nextToken = 0 /\ rows = 0
    /\ token = FlaggedToken /\ outcome = "open" /\ lease # 0
    /\ digestHistory # {} /\ stage = "open" /\ stagedRows = RowsPerPage
    /\ publication = "none")

NotReachedFlaggedRecovery == ~(
    page = "partial" /\ receipt = "settled"
    /\ requestScope = "root" /\ requestGeneration = generation
    /\ requestToken = FlaggedToken /\ token = FlaggedToken
    /\ outcome = "partial" /\ lease = 0 /\ leaseStart = 0
    /\ digestHistory # {} /\ stage = "open"
    /\ stagedRows = RowsPerPage /\ publication = "none")

NotReachedFlaggedPublicationWithheld == ~(
    page = "partial" /\ receipt = "settled"
    /\ requestScope = "root" /\ requestGeneration = generation
    /\ requestToken = FlaggedToken /\ token = FlaggedToken
    /\ outcome = "partial" /\ lease = 0 /\ leaseStart = 0
    /\ digestHistory # {} /\ stage = "frozen"
    /\ stagedRows = RowsPerPage
    /\ publication = "withheld" /\ publishedRows = 0)

FlaggedRecoveryComplete ==
    /\ page = "partial" /\ receipt = "settled"
    /\ requestScope = "root" /\ requestGeneration = generation
    /\ requestToken = FlaggedToken /\ token = FlaggedToken
    /\ outcome = "partial" /\ lease = 0 /\ leaseStart = 0
    /\ digestHistory # {} /\ childWork = "none" /\ stage = "frozen"
    /\ stagedRows = RowsPerPage
    /\ publication = "withheld" /\ publishedRows = 0

NotReachedFlaggedRecoveryComplete == ~FlaggedRecoveryComplete

FlaggedRecoveryNext ==
    /\ UNCHANGED RestoreVars
    /\ IF generation = 0
         THEN Claim
       ELSE IF requestGeneration = 0
         THEN OfferCurrent("root")
       ELSE IF page = "none" /\ token = 0 /\ outcome = "open"
         THEN SubmitFlaggedSuccess /\ ~childAdmitted'
       ELSE IF page = "page" /\ receipt = "commit" /\ token = FlaggedToken
         THEN OfferAt("root", PreseededToken, now)
       ELSE IF page = "none" /\ token = FlaggedToken
         THEN RejectPage(FALSE, 0, 0)
       ELSE IF page = "malformed-continuation"
         THEN IF requestToken = FlaggedToken
              THEN RejectFlagged("flagged-continuation")
              ELSE OfferCurrent("root")
       ELSE IF FlaggedRejection /\ page = "flagged-continuation"
         THEN RejectFlagged("flagged-repeat")
       ELSE IF FlaggedRejection /\ page = "flagged-repeat"
         THEN RejectFlagged("done")
       ELSE IF FlaggedRejection /\ page = "done"
         THEN RejectFlagged("finish")
       ELSE IF FlaggedRejection /\ page = "finish"
         THEN SettlePartial
       ELSE IF page = "partial" /\ receipt = "settled" /\ outcome = "partial"
                 /\ stage = "open"
         THEN Freeze
       ELSE IF page = "partial" /\ receipt = "settled" /\ outcome = "partial"
                 /\ stage = "frozen" /\ publication = "none"
         THEN RefusePartial
       ELSE /\ FlaggedRecoveryComplete
            /\ UNCHANGED vars

FlaggedRecoverySpec == Init /\ [][FlaggedRecoveryNext]_vars
FlaggedRecoveryLiveSpec == FlaggedRecoverySpec /\ WF_vars(FlaggedRecoveryNext)
FlaggedRecoveryProgress == <>FlaggedRecoveryComplete

TerminalRootAdmitsChild ==
    IF generation = 0 THEN Claim
    ELSE IF requestGeneration = 0 THEN OfferCurrent("root")
    ELSE SubmitDone /\ admittedChildren' = <<ChildSeed("pending")>> /\ rows' = RowsPerPage

ChildCursorRecoveryComplete ==
    /\ outcome = "complete" /\ childWork = "partial"
    /\ childToken \in ChildFencedTokens /\ childDigestHistory # {} /\ HistoryUsed = HistoryMax
    /\ childLease = 0 /\ childLeaseStart = 0
    /\ Request = <<"child", childGeneration, childToken, 0>>
    /\ Reply = <<"child-partial", "settled", 0, 0, 0, 0, <<>>>>
    /\ Stage = <<"frozen", 2 * RowsPerPage>> /\ Publication = <<"withheld", 0>>

ChildCursorRecoveryNext ==
    /\ UNCHANGED RestoreVars
    /\ IF outcome = "open" THEN TerminalRootAdmitsChild
       ELSE IF childWork = "pending" THEN
           IF childLease = 0 THEN ClaimChild
           ELSE IF ~MatchingRequest("child") THEN OfferCurrent("child")
           ELSE IF childDigestHistory = {} THEN
               ChildContinue(ChildFencedTokens) /\ requestDigest' = 1 /\ rows' = RowsPerPage
           ELSE CASE page = "none" -> RejectChildFence("child-page") /\ requestDigest' \notin childDigestHistory
                  [] page = "child-page" /\ requestDigest \notin childDigestHistory ->
                       RejectChildFence("child-page") /\ requestDigest' \in childDigestHistory
                  [] page = "child-page" /\ requestDigest \in childDigestHistory -> RejectChildFence("child-done")
                  [] page = "child-done" -> RejectChildFence("child-finish")
                  [] page = "child-finish" -> ChildPartial
                  [] OTHER -> FALSE
       ELSE IF stage = "open" THEN Freeze
       ELSE IF publication = "none" THEN RefusePartial
       ELSE /\ ChildCursorRecoveryComplete /\ UNCHANGED vars

ChildCursorRecoverySpec == Init /\ [][ChildCursorRecoveryNext]_vars
ChildCursorRecoveryLiveSpec == ChildCursorRecoverySpec /\ WF_vars(ChildCursorRecoveryNext)
ChildCursorRecoveryProgress == <>ChildCursorRecoveryComplete
NotReachedFlaggedChildRecovery == ~(ChildCursorRecoveryComplete /\ childToken = FlaggedToken)
NotReachedMissingPartialChildRecovery == ~(ChildCursorRecoveryComplete /\ childToken = MissingPartialToken)

ChargedAccountRejectionSafety ==
    AccountRejection =>
        /\ now = 0
        /\ Root = <<0, LeaseDuration + 1, 1, PreseededToken, {1}, "open", TRUE>>
        /\ Child = <<"none", {}, 0, 0, 0, 0>>
        /\ Request = <<"root", 1, PreseededToken, 0>> /\ fenceRejections = {}
        /\ Reply = <<page, "reject", 2, EmptyToken, 0, 0, <<>>>>
        /\ Stage = <<"open", RowsPerPage>> /\ Publication = <<"none", 0>>

ChargedAccountRecovered ==
    /\ now = 0
    /\ Root = <<0, LeaseDuration + 2, 1, EmptyToken, {1, 2}, "open", TRUE>>
    /\ Child = AdmittedChild("pending")
    /\ Request = <<"root", 1, PreseededToken, 0>> /\ fenceRejections = {}
    /\ Reply = <<"page", "commit", 2, EmptyToken, EmptyToken, RowsPerPage, <<ChildSeed("pending")>>>>
    /\ Stage = <<"open", 2 * RowsPerPage>> /\ Publication = <<"none", 0>>

ChargedAccountOrderEffect ==
    digestHistory = {1} =>
        CASE page = "none" -> page' = "foreign-evidence" /\ AccountRejection'
          [] page = "foreign-evidence" -> page' = "foreign-child" /\ AccountRejection'
          [] page = "foreign-child" -> ChargedAccountRecovered'
          [] OTHER -> TRUE

ChargedAccountOrder == [][ChargedAccountOrderEffect]_vars

ChargedAccountNext ==
    /\ UNCHANGED RestoreVars
    /\ LET localChild == ChildSeed("pending")
           foreignChild == [localChild EXCEPT !.account = ForeignAccount]
       IN IF generation = 0 THEN Claim
          ELSE IF requestGeneration = 0 THEN OfferCurrent("root")
          ELSE IF digestHistory = {} THEN
              SubmitChargedContinuation(LeaseAccount, NoChargedChild, 1, PreseededToken)
          ELSE IF digestHistory = {1} THEN
              CASE page = "page" -> OfferCurrent("root")
                [] page = "none" -> SubmitChargedContinuation(ForeignAccount, localChild, 2, EmptyToken)
                [] page = "foreign-evidence" ->
                     SubmitChargedContinuation(LeaseAccount, foreignChild, 2, EmptyToken)
                [] page = "foreign-child" ->
                     SubmitChargedContinuation(LeaseAccount, localChild, 2, EmptyToken)
          ELSE ChargedAccountRecovered /\ UNCHANGED vars

ChargedAccountSpec == Init /\ [][ChargedAccountNext]_vars
NotReachedSameAccountRecovery == ~ChargedAccountRecovered

MalformedChildReplayReply == <<"malformed-continuation", "reject", 1, 0, 0, 0, <<>>>>

ChildHistoryReplayNext ==
    /\ UNCHANGED RestoreVars
    /\ IF outcome = "open" THEN TerminalRootAdmitsChild
       ELSE IF childWork = "pending" THEN
           IF childLease = 0 THEN ClaimChild
           ELSE IF ~MatchingRequest("child") THEN OfferCurrent("child")
           ELSE CASE childDigestHistory = {} ->
                       ChildContinue({EmptyToken}) /\ requestDigest' = 1 /\ rows' = RowsPerPage
                  [] childDigestHistory = {1} ->
                       /\ HistoryUsed + 1 = HistoryMax /\ requestToken = EmptyToken
                       /\ ChildContinue({PreseededToken}) /\ requestDigest' = 2 /\ rows' = RowsPerPage
                  [] OTHER ->
                       IF Reply = MalformedChildReplayReply
                       THEN ReplayPage(EmptyToken, 1) /\ rows' = RowsPerPage
                       ELSE ReplayPage(0, 1)
       ELSE IF stage = "open" THEN Freeze
       ELSE IF publication = "none" THEN RefusePartial
       ELSE UNCHANGED vars

ChildHistoryReplaySpec == Init /\ [][ChildHistoryReplayNext]_vars

NotReachedChildHistoryReplay == ~(
    /\ outcome = "complete" /\ digestHistory = {}
    /\ childWork = "partial" /\ childDigestHistory = {1, 2} /\ HistoryUsed = HistoryMax
    /\ childGeneration = 3 /\ childToken = 0 /\ childLease = 0 /\ childLeaseStart = 0
    /\ Request = <<"child", childGeneration, PreseededToken, 0>>
    /\ Reply = <<"child-repeat", "repeat", 1, EmptyToken, 0, RowsPerPage, <<>>>>
    /\ Stage = <<"frozen", 4 * RowsPerPage>> /\ Publication = <<"withheld", 0>>)

NotReachedEdge == ~(
    generation = 1
    /\ page = "empty"
    /\ receipt = "commit"
    /\ outcome = "open"
    /\ Request = <<"root", generation, 0, 0>>
    /\ nextToken = EmptyToken /\ token = EmptyToken
    /\ digestHistory = {1}
    /\ lease = 0
    /\ stage = "open" /\ stagedRows = 0
    /\ publication = "none"
    /\ childWork = "none" /\ ~childAdmitted)

====
