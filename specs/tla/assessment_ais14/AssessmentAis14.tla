---- MODULE AssessmentAis14 ----
EXTENDS Naturals, FiniteSets

PageCap == 2
ByteCap == 6
MaxEpoch == 1
MaxConcurrentStaging == 1

\* A descriptor is its id, its real admitted byte length and its intake batch.
\* Ownership is not a separate dimension because the pool is shared: a2 is
\* requested by the intake worker, b2 by its successor, and both draw on the
\* same two caps. Every admission below is a request for the shared pool, so
\* no per-owner copy of the counters can appear in this model.
A1 == [id |-> "a1", bytes |-> 3, round |-> 1]   \* accepted pair, batch 1
B1 == [id |-> "b1", bytes |-> 2, round |-> 1]   \* accepted pair, batch 1
A2 == [id |-> "a2", bytes |-> 2, round |-> 2]   \* repeated pair, batch 2
B2 == [id |-> "b2", bytes |-> 3, round |-> 2]   \* repeated pair, batch 2
A3 == [id |-> "a3", bytes |-> 2, round |-> 3]
B3 == [id |-> "b3", bytes |-> 3, round |-> 3]
F2 == [id |-> "f2", bytes |-> 2, round |-> 2]
OS == [id |-> "os", bytes |-> 7, round |-> 2]   \* over byte cap, spare pages
PC == [id |-> "pc", bytes |-> 1, round |-> 2]   \* over page cap, spare bytes
BX == [id |-> "bx", bytes |-> 5, round |-> 2]   \* over byte cap, spare pages

Requests == {A1, B1, A2, B2, A3, B3, F2, OS, PC, BX}
RequestIds == {r.id : r \in Requests}
RoundPages(n) == {r \in Requests : r.round = n}
RequiredPages(n) == IF n = 1 THEN {A1, B1}
                     ELSE IF n = 2 THEN {A2, B2}
                     ELSE {A3, B3}
ids(S) == {r.id : r \in S}

RECURSIVE SumBytes(_)
SumBytes(S) ==
  IF S = {}
  THEN 0
  ELSE
    LET r == CHOOSE x \in S: TRUE
    IN r.bytes + SumBytes(S \ {r})

ResultKinds == {"idle", "reserved", "staging", "staged", "published", "failed",
                "accepted", "rejected", "cancelled"}

Report(k, S, n) == [kind |-> k, ids |-> S, round |-> n]
IdleResult == Report("idle", {}, 0)

\* staging   ids with an invoked callback whose checked completion is pending
\* live      charged pages: the permit is the charge, they cannot be separated
\* staged    ids whose callback completed with exactly the admitted byte count
\* published verified pages transferred to durable snapshot publication
\* rejected  pages refused at admission, before any charge or staging
\* released  ids whose charge was returned (monotone, never reused)
\* lost      charges dropped by a restart (monotone, never resurrected)
\* result    last reported outcome, scoped to the current batch
VARIABLES live, staging, staged, written, failed, failedPartial, published, rejected,
          released, lost, received, usedPages, usedBytes, result, batch, epoch,
          earlyOversizeRefusal, acceptedBeforeRejection, publishFailed
vars == <<live, staging, staged, written, failed, failedPartial, published,
          rejected, released, lost, received, usedPages, usedBytes, result, batch, epoch,
          earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

Init ==
  /\ live = {}
  /\ staging = {}
  /\ staged = {}
  /\ written = [i \in RequestIds |-> 0]
  /\ failed = {}
  /\ failedPartial = {}
  /\ published = {}
  /\ rejected = {}
  /\ released = {}
  /\ lost = {}
  /\ received = {}
  /\ usedPages = 0
  /\ usedBytes = 0
  /\ result = IdleResult
  /\ batch = 1
  /\ epoch = 0
  /\ earlyOversizeRefusal = FALSE
  /\ acceptedBeforeRejection = FALSE
  /\ publishFailed = {}

\* Checked admission precondition: the real page length is inside the byte cap
\* and both shared caps can absorb one more page. No charge is created unless
\* this holds, so a rejection can never leave a partial charge behind.
CanAdmit(r) ==
  /\ r.bytes <= ByteCap
  /\ usedPages + 1 <= PageCap
  /\ usedBytes + r.bytes <= ByteCap

\* A request is only fresh if no charge, publication, rejection, release or
\* restart has already accounted for it.
Fresh(r) ==
  /\ r.round = batch
  /\ r.id \notin ids(live) \cup ids(published) \cup ids(rejected)
                 \cup ids(lost) \cup released \cup failed

Admit(r) ==
  /\ Fresh(r)
  /\ CanAdmit(r)
  /\ live' = live \cup {r}
  /\ usedPages' = usedPages + 1
  /\ usedBytes' = usedBytes + r.bytes
  /\ result' = Report("reserved", {r.id}, batch)
  /\ UNCHANGED <<staging, staged, written, failed, failedPartial, published,
                 rejected, released, lost, received, batch, epoch,
                 earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

BeginStage(r) ==
  /\ r \in live
  /\ Cardinality(staging) < MaxConcurrentStaging
  /\ r.id \notin staged \cup staging
  /\ r.bytes <= ByteCap
  /\ staging' = staging \cup {r.id}
  /\ written' = [written EXCEPT ![r.id] = 0]
  /\ result' = Report("staging", {r.id}, batch)
  /\ UNCHANGED <<live, staged, failed, failedPartial, published, rejected,
                 released, lost, received, usedPages, usedBytes, batch, epoch,
                 earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

WritePage(r) ==
  /\ r \in live
  /\ r.id \in staging
  /\ written[r.id] < r.bytes
  /\ written' = [written EXCEPT ![r.id] = r.bytes]
  /\ UNCHANGED <<live, staging, staged, failed, failedPartial, published, rejected,
                 released, lost, received, usedPages, usedBytes, result, batch, epoch,
                 earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

WritePartial(r) ==
  /\ r \in live
  /\ r.id \in staging
  /\ r.bytes > 1
  /\ written[r.id] = 0
  /\ written' = [written EXCEPT ![r.id] = 1]
  /\ UNCHANGED <<live, staging, staged, failed, failedPartial, published, rejected,
                 released, lost, received, usedPages, usedBytes, result, batch, epoch,
                 earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

CompleteStage(r) ==
  /\ r \in live
  /\ r.id \in staging
  /\ written[r.id] = r.bytes
  /\ staging' = staging \ {r.id}
  /\ staged' = staged \cup {r.id}
  /\ result' = Report("staged", {r.id}, batch)
  /\ UNCHANGED <<live, written, failed, failedPartial, published, rejected,
                 released, lost, received, usedPages, usedBytes, batch, epoch,
                 earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

ReceivePage(r) ==
  /\ batch = 2
  /\ r \in {A2, B2}
  /\ r \in live
  /\ r.id \in staged
  /\ r.id \notin received
  /\ received' = received \cup {r.id}
  /\ UNCHANGED <<live, staging, staged, written, failed, failedPartial,
                 published, rejected, released, lost, usedPages, usedBytes,
                 result, batch, epoch, earlyOversizeRefusal, acceptedBeforeRejection,
                 publishFailed>>

FailStage(r) ==
  /\ r \in live
  /\ r.id \in staging
  /\ usedPages >= 1
  /\ usedBytes >= r.bytes
  /\ live' = live \ {r}
  /\ staging' = staging \ {r.id}
  /\ failed' = failed \cup {r.id}
  /\ failedPartial' = IF written[r.id] > 0
                         THEN failedPartial \cup {r.id}
                         ELSE failedPartial
  /\ usedPages' = usedPages - 1
  /\ usedBytes' = usedBytes - r.bytes
  /\ result' = Report("failed", {r.id}, batch)
  /\ UNCHANGED <<staged, written, published, rejected, released, lost,
                 received, batch, epoch, earlyOversizeRefusal, acceptedBeforeRejection,
                 publishFailed>>

\* Rejection happens before staging: no charge, no callback invocation.
Reject(r) ==
  /\ Fresh(r)
  /\ ~CanAdmit(r)
  /\ rejected' = rejected \cup {r}
  /\ result' = Report("rejected", {r.id}, batch)
  /\ earlyOversizeRefusal' = (earlyOversizeRefusal \/
       (r = OS /\ batch = 2 /\ staged # ids(RequiredPages(2))
        /\ RequiredPages(2) \cap published = {}))
  /\ acceptedBeforeRejection' = (acceptedBeforeRejection \/
       (r = OS /\ result.kind = "accepted" /\ result.round = 2
        /\ result.ids = ids(RequiredPages(2))
        /\ RequiredPages(2) \subseteq published))
  /\ UNCHANGED <<live, staging, staged, written, failed, failedPartial,
                 published, released, lost, received, usedPages, usedBytes, batch, epoch,
                 publishFailed>>

\* Cancellation returns the charge exactly once and withdraws pending or staged work.
Release(r) ==
  /\ r \in live
  /\ r.id \notin released
  \* Explicit guards so the returned charge is never folded below zero: the
  \* page being released is itself the evidence that both counters carry it.
  /\ usedPages >= 1
  /\ usedBytes >= r.bytes
  /\ live' = live \ {r}
  /\ staging' = staging \ {r.id}
  /\ staged' = staged \ {r.id}
  /\ released' = released \cup {r.id}
  /\ usedPages' = usedPages - 1
  /\ usedBytes' = usedBytes - r.bytes
  /\ result' = Report("cancelled", {r.id}, batch)
  /\ UNCHANGED <<written, failed, failedPartial, published, rejected, lost,
                 received, batch, epoch, earlyOversizeRefusal, acceptedBeforeRejection,
                 publishFailed>>

PublishPage(r) ==
  /\ r \in RequiredPages(batch)
  /\ r \in live
  /\ r.id \in staged
  /\ live \subseteq RequiredPages(batch)
  /\ (batch = 2 => r.id \in received)
  /\ r.id \notin failed
  /\ usedPages >= 1
  /\ usedBytes >= r.bytes
  /\ written[r.id] = r.bytes
  /\ published' = published \cup {r}
  /\ live' = live \ {r}
  /\ staged' = staged \ {r.id}
  /\ usedPages' = usedPages - 1
  /\ usedBytes' = usedBytes - r.bytes
  /\ result' = IF ({p \in published: p.round = batch} \cup {r}) = RequiredPages(batch)
                  THEN Report("accepted", ids(RequiredPages(batch)), batch)
                  ELSE Report("published", {r.id}, batch)
  /\ UNCHANGED <<staging, written, failed, failedPartial, rejected, released, lost,
                 received, batch, epoch, earlyOversizeRefusal,
                 acceptedBeforeRejection, publishFailed>>

Publish ==
  \E r \in Requests: PublishPage(r)

FailPublish(r) ==
  /\ batch = 2
  /\ result.kind # "accepted"
  /\ r \in RequiredPages(2)
  /\ RequiredPages(2) \ {r} \subseteq published
  /\ r \notin published
  /\ r \in live
  /\ r.id \in staged
  /\ r.id \in received
  /\ live \subseteq RequiredPages(batch)
  /\ written[r.id] = r.bytes
  /\ usedPages >= 1
  /\ usedBytes >= r.bytes
  /\ failed' = failed \cup {r.id}
  /\ publishFailed' = publishFailed \cup {r.id}
  /\ live' = live \ {r}
  /\ staged' = staged \ {r.id}
  /\ usedPages' = usedPages - 1
  /\ usedBytes' = usedBytes - r.bytes
  /\ result' = Report("failed", {r.id}, batch)
  /\ UNCHANGED <<staging, written, failedPartial, published, rejected, released, lost,
                 received, batch, epoch, earlyOversizeRefusal,
                 acceptedBeforeRejection>>

\* Batch boundary: only after the first pair is durably published and the pool
\* is empty does the repeated intake batch open.
CloseRound ==
  /\ batch = 1
  /\ live = {}
  /\ staged = {}
  /\ published = RequiredPages(1)
  /\ batch' = 2
  /\ result' = IdleResult
  /\ UNCHANGED <<live, staging, staged, written, failed, failedPartial,
                 published, rejected, released, lost, received, usedPages, usedBytes, epoch,
                 earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

Recover ==
  /\ batch \in {1, 2}
  /\ live = {}
  /\ staging = {}
  /\ ((OS \in rejected /\ RequiredPages(2) \subseteq published)
      \/ (epoch = 1 /\ lost \cap RequiredPages(batch) # {}))
  /\ batch' = 3
  /\ result' = IdleResult
  /\ UNCHANGED <<live, staging, staged, written, failed, failedPartial,
                 published, rejected, released, lost, received, usedPages, usedBytes, epoch,
                 earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

\* Restart: in-flight charges and pending callbacks are dropped; durable
\* publication, rejections and releases survive. The pool is rebuilt empty.
Restart ==
  /\ live /= {}
  /\ epoch < MaxEpoch
  /\ lost' = lost \cup live
  /\ live' = {}
  /\ staging' = {}
  /\ staged' = {}
  /\ usedPages' = 0
  /\ usedBytes' = 0
  /\ epoch' = epoch + 1
  /\ written' = [i \in RequestIds |-> IF i \in ids(published) THEN written[i] ELSE 0]
  /\ failed' = publishFailed
  /\ failedPartial' = {}
  /\ result' = IdleResult
  /\ UNCHANGED <<published, rejected, released, received, batch,
                 earlyOversizeRefusal, acceptedBeforeRejection, publishFailed>>

\* Explicit skip action. Its only job is to keep an exhausted state (for example
\* after a restart dropped the in-flight batch) from being reported as a
\* deadlock. It asserts nothing about progress: no liveness, eventuality or
\* fairness property is checked in this module, so a behavior that only ever
\* stutters is not claimed to satisfy anything.
Stutter == UNCHANGED vars

Next ==
  \/ Stutter
  \/ CloseRound
  \/ Recover
  \/ Restart
  \/ \E r \in Requests: Admit(r)
  \/ \E r \in Requests: BeginStage(r)
  \/ \E r \in Requests: WritePage(r)
  \/ \E r \in Requests: WritePartial(r)
  \/ \E r \in Requests: CompleteStage(r)
  \/ \E r \in Requests: ReceivePage(r)
  \/ \E r \in Requests: FailStage(r)
  \/ \E r \in Requests: Reject(r)
  \/ \E r \in Requests: Release(r)
  \/ Publish
  \/ \E r \in Requests: FailPublish(r)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ live \subseteq Requests
  /\ staging \subseteq RequestIds
  /\ staged \subseteq RequestIds
  /\ written \in [RequestIds -> 0..ByteCap]
  /\ earlyOversizeRefusal \in BOOLEAN
  /\ acceptedBeforeRejection \in BOOLEAN
  /\ publishFailed \subseteq RequestIds
  /\ failed \subseteq RequestIds
  /\ failedPartial \subseteq RequestIds
  /\ published \subseteq Requests
  /\ rejected \subseteq Requests
  /\ released \subseteq RequestIds
  /\ lost \subseteq Requests
  /\ received \subseteq {"a2", "b2"}
  /\ usedPages \in 0..PageCap
  /\ usedBytes \in 0..ByteCap
  /\ result.kind \in ResultKinds
  /\ result.ids \subseteq RequestIds
  /\ result.round \in 0..3
  /\ batch \in {1, 2, 3}
  /\ epoch \in 0..MaxEpoch

\* At most one batch is in flight, and only pages of that batch are charged.
LiveInRound ==
  live \subseteq RoundPages(batch)
ConcurrentStagingBound ==
  Cardinality(staging) <= MaxConcurrentStaging

\* The shared caps bound real page storage: the counters are exactly the charge
\* of the live set, never a declaration detached from a page.
CapacityBounds ==
  /\ usedPages = Cardinality(live)
  /\ usedBytes = SumBytes(live)
  /\ Cardinality(live) <= PageCap
  /\ SumBytes(live) <= ByteCap
  /\ usedPages <= PageCap
  /\ usedBytes <= ByteCap

\* Staging serves an owned charge and every charged or published page carries a
\* real admitted length inside the byte cap, so an oversized page can never
\* reach staging or publication.
StagingServesCharge ==
  /\ staged \subseteq ids(live)
  /\ staging \subseteq ids(live)
  /\ failed \cap ids(live) = {}
  /\ staged \cap staging = {}
  /\ staged \cap failed = {}
  /\ staging \cap failed = {}
  /\ \A r \in live: r.bytes <= ByteCap
  /\ \A r \in published: r.bytes <= ByteCap

PublicationParity ==
  /\ ids(published) \cap ids(live) = {}
  /\ ids(published) \cap ids(rejected) = {}
  /\ ids(published) \cap failed = {}
  /\ \A r \in published: r.round <= batch

PublicationCompleteness ==
  \A n \in 1..3:
    LET pages == {r \in published: r.round = n}
    IN pages \subseteq RequiredPages(n)
PublicationOrder ==
  \A r \in published:
    r.round = 2 => RequiredPages(1) \subseteq published



PublishedAfterExactStage ==
  \A r \in published: written[r.id] = r.bytes

StagingExactness ==
  /\ \A r \in Requests: r.id \in staged => written[r.id] = r.bytes

\* A rejected page is never charged, staged, published, released or dropped by
\* a restart, and no accepted report can name it.
ReceiveIsolation ==
  received \cap ids(rejected) = {}

ConsumerBeforePublication ==
  \A r \in published: r.round = 2 => r.id \in received

MilestoneHistory ==
  /\ (earlyOversizeRefusal => OS \in rejected)
  /\ (acceptedBeforeRejection =>
        RequiredPages(2) \subseteq published /\ OS \in rejected)

RejectionIsolation ==
  /\ ids(rejected) \cap ids(live) = {}
  /\ ids(rejected) \cap staging = {}
  /\ ids(rejected) \cap staged = {}
  /\ ids(rejected) \cap ids(published) = {}
  /\ ids(rejected) \cap failed = {}
  /\ ids(rejected) \cap failedPartial = {}
  /\ ids(rejected) \cap released = {}
  /\ ids(rejected) \cap ids(lost) = {}
  /\ (result.kind = "accepted" => result.ids \cap ids(rejected) = {})

ResultIsCurrent ==
  /\ (result.kind = "idle" => (result.ids = {} /\ result.round = 0))
  /\ (result.kind = "published" =>
        (result.round = batch
         /\ result.ids # {}
         /\ result.ids \subseteq ids(published)
         /\ result.ids \subseteq ids(RoundPages(batch))))
  /\ (result.kind \in {"reserved", "staging", "staged"} =>
        (result.round = batch
         /\ result.ids /= {}
         /\ result.ids \subseteq ids(live)))
  /\ (result.kind = "staging" => result.ids \subseteq staging)
  /\ (result.kind = "staged" => result.ids \subseteq staged)
  /\ (result.kind = "failed" =>
        (result.round = batch
         /\ result.ids /= {}
         /\ result.ids \subseteq failed
         /\ result.ids \cap ids(live) = {}))
  /\ (result.kind = "accepted" =>
        (result.round = batch
         /\ result.ids = ids(RequiredPages(batch))
         /\ result.ids \subseteq ids(published)
         /\ result.ids = ids({r \in published: r.round = batch})
         /\ live \cap RoundPages(batch) = {}))
  /\ (result.kind = "rejected" =>
        (result.round = batch
         /\ result.ids /= {}
         /\ result.ids \subseteq ids(rejected)))
  /\ (result.kind = "cancelled" =>
        (result.round = batch
         /\ result.ids /= {}
         /\ result.ids \subseteq released))

\* Permits are returned exactly once: a released id is never live, published or
\* lost again, and a live id was never released.
ReleaseExactlyOnce ==
  /\ ids(live) \cap released = {}
  /\ ids(published) \cap released = {}
  /\ ids(lost) \cap released = {}

\* Restart parity: a dropped charge is never resurrected and never appears as
\* durable publication; durable publication is what survives.
RestartParity ==
  /\ epoch \in 0..MaxEpoch
  /\ \A r \in lost: r.id \notin released
  /\ \A r \in lost: r.id \notin ids(published)
  /\ ids(lost) \cap ids(live) = {}
  /\ ids(lost) \cap staged = {}

OversizedRefusalIndependent ==
  OS \in rejected =>
    /\ OS \notin live
    /\ OS.id \notin (staging \cup staged)
    /\ OS \notin published
    /\ (result.kind = "accepted" => OS.id \notin result.ids)

FailedPublicationRetainsPrefix ==
  /\ publishFailed \subseteq ids(RequiredPages(2))
  /\ publishFailed \subseteq failed
  /\ \A r \in RequiredPages(2): r.id \in publishFailed =>
        /\ RequiredPages(2) \ {r} \subseteq published
        /\ r \notin published

FailedPublicationDoesNotReportSuccess ==
  publishFailed # {} =>
    /\ (result.kind # "accepted" \/ result.round # 2)
    /\ publishFailed \subseteq failed
    /\ publishFailed \cap ids(live) = {}
    /\ publishFailed \cap ids(published) = {}

AcceptanceRequiresCompletePublication ==
  result.kind = "accepted" =>
    /\ result.ids = ids(RequiredPages(batch))
    /\ result.ids = ids({r \in published: r.round = batch})

PartialPublicationIsNotAcceptance ==
  \A n \in 1..3:
    LET pages == {r \in published: r.round = n}
    IN (pages # {} /\ pages # RequiredPages(n)) =>
         (result.kind # "accepted" \/ result.round # n)

Safety ==
  /\ TypeOK
  /\ LiveInRound
  /\ ConcurrentStagingBound
  /\ CapacityBounds
  /\ StagingServesCharge
  /\ PublicationParity
  /\ PublicationCompleteness
  /\ PublicationOrder
  /\ PublishedAfterExactStage
  /\ StagingExactness
  /\ RejectionIsolation
  /\ ReceiveIsolation
  /\ ConsumerBeforePublication
  /\ MilestoneHistory
  /\ OversizedRefusalIndependent
  /\ AcceptanceRequiresCompletePublication
  /\ PartialPublicationIsNotAcceptance
  /\ FailedPublicationRetainsPrefix
  /\ FailedPublicationDoesNotReportSuccess
  /\ ResultIsCurrent
  /\ ReleaseExactlyOnce
  /\ RestartParity
  /\ failedPartial \subseteq failed

\* Success: two reservations respect capacity, and the repeated accepted pair
\* has been consumed through the publication boundary of the shared pool.
HappyWitness ==
  /\ publishFailed = {}
  /\ received = {"a2", "b2"}
  /\ live = {}
  /\ staging = {}
  /\ staged = {}
  /\ published = {A1, B1, A2, B2}
  /\ written["a1"] = A1.bytes
  /\ written["b1"] = B1.bytes
  /\ written["a2"] = A2.bytes
  /\ written["b2"] = B2.bytes
  /\ failed = {}
  /\ rejected = {OS}
  /\ earlyOversizeRefusal = TRUE
  /\ acceptedBeforeRejection = FALSE
  /\ released = {}
  /\ lost = {}
  /\ usedPages = 0
  /\ usedBytes = 0
  /\ result = Report("accepted", {"a2", "b2"}, 2)
  /\ batch = 2
  /\ epoch = 0

PublicationPrefixWitness ==
  /\ received = {"a2", "b2"}
  /\ live = {B2}
  /\ staging = {}
  /\ staged = {"b2"}
  /\ published = {A1, B1, A2}
  /\ written["a1"] = A1.bytes
  /\ written["b1"] = B1.bytes
  /\ written["a2"] = A2.bytes
  /\ written["b2"] = B2.bytes
  /\ failed = {}
  /\ failedPartial = {}
  /\ rejected = {}
  /\ released = {}
  /\ lost = {}
  /\ usedPages = 1
  /\ usedBytes = B2.bytes
  /\ result = Report("published", {"a2"}, 2)
  /\ batch = 2
  /\ epoch = 0
  /\ earlyOversizeRefusal = FALSE
  /\ acceptedBeforeRejection = FALSE

FailedSecondPublicationWitness ==
  /\ received = {"a2", "b2"}
  /\ live = {}
  /\ staging = {}
  /\ staged = {}
  /\ published = {A1, B1, A2}
  /\ written["a1"] = A1.bytes
  /\ written["b1"] = B1.bytes
  /\ written["a2"] = A2.bytes
  /\ written["b2"] = B2.bytes
  /\ failed = {"b2"}
  /\ failedPartial = {}
  /\ publishFailed = {"b2"}
  /\ rejected = {}
  /\ released = {}
  /\ lost = {}
  /\ usedPages = 0
  /\ usedBytes = 0
  /\ result = Report("failed", {"b2"}, 2)
  /\ batch = 2
  /\ epoch = 0
  /\ earlyOversizeRefusal = FALSE
  /\ acceptedBeforeRejection = FALSE

FailureWitness ==
  /\ publishFailed = {}
  /\ received = {"a2", "b2"}
  /\ live = {}
  /\ staging = {}
  /\ staged = {}
  /\ published = {A1, B1, A2, B2}
  /\ written["a1"] = A1.bytes
  /\ written["b1"] = B1.bytes
  /\ written["f2"] = 1
  /\ written["a2"] = A2.bytes
  /\ written["b2"] = B2.bytes
  /\ written["os"] = 0
  /\ failed = {"f2"}
  /\ failedPartial = {"f2"}
  /\ rejected = {OS}
  /\ earlyOversizeRefusal = FALSE
  /\ acceptedBeforeRejection = FALSE
  /\ released = {}
  /\ lost = {}
  /\ usedPages = 0
  /\ usedBytes = 0
  /\ result = Report("rejected", {"os"}, 2)
  /\ batch = 2
  /\ epoch = 0

PostSuccessRejectionWitness ==
  /\ publishFailed = {}
  /\ received = {"a2", "b2"}
  /\ live = {}
  /\ staging = {}
  /\ staged = {}
  /\ published = {A1, B1, A2, B2}
  /\ written["a1"] = A1.bytes
  /\ written["b1"] = B1.bytes
  /\ written["a2"] = A2.bytes
  /\ written["b2"] = B2.bytes
  /\ failed = {}
  /\ rejected = {OS}
  /\ earlyOversizeRefusal = FALSE
  /\ acceptedBeforeRejection = TRUE
  /\ released = {}
  /\ lost = {}
  /\ usedPages = 0
  /\ usedBytes = 0
  /\ result = Report("rejected", {"os"}, 2)
  /\ batch = 2
  /\ epoch = 0

\* Boundary: cancellation returns both permits exactly once; the final release
\* cancels a2 while its partial callback is pending after b2's permit returned.
EdgeWitness ==
  /\ publishFailed = {}
  /\ received = {}
  /\ live = {}
  /\ staging = {}
  /\ staged = {}
  /\ published = {A1, B1}
  /\ written["a1"] = A1.bytes
  /\ written["b1"] = B1.bytes
  /\ written["a2"] = 1
  /\ written["b2"] = 0
  /\ failed = {}
  /\ failedPartial = {}
  /\ rejected = {}
  /\ released = {"a2", "b2"}
  /\ lost = {}
  /\ usedPages = 0
  /\ usedBytes = 0
  /\ result = Report("cancelled", {"a2"}, 2)
  /\ batch = 2
  /\ epoch = 0

OversizedBeforeReceiveWitness ==
  /\ publishFailed = {}
  /\ received = {}
  /\ batch = 2
  /\ OS.bytes > ByteCap
  /\ OS \in rejected
  /\ earlyOversizeRefusal = TRUE
  /\ live = {A2}
  /\ staging = {"a2"}
  /\ staged = {}
  /\ published = {A1, B1}
  /\ written["a2"] = 0
  /\ written["b2"] = 0
  /\ usedPages = 1
  /\ usedBytes = A2.bytes
  /\ result = Report("rejected", {"os"}, 2)
  /\ epoch = 0

RecoveryWitness ==
  /\ publishFailed = {}
  /\ received = {}
  /\ live = {}
  /\ earlyOversizeRefusal = FALSE
  /\ acceptedBeforeRejection = FALSE
  /\ staging = {}
  /\ staged = {}
  /\ published = {A1, B1, A3, B3}
  /\ written["a1"] = A1.bytes
  /\ written["b1"] = B1.bytes
  /\ written["a2"] = 0
  /\ written["b2"] = 0
  /\ written["a3"] = A3.bytes
  /\ written["b3"] = B3.bytes
  /\ failed = {}
  /\ failedPartial = {}
  /\ rejected = {}
  /\ released = {}
  /\ lost = {A2, B2}
  /\ usedPages = 0
  /\ usedBytes = 0
  /\ result = Report("accepted", {"a3", "b3"}, 3)
  /\ batch = 3
  /\ epoch = 1

NotReachedPublicationPrefix == ~PublicationPrefixWitness
NotReachedFailedSecondPublication == ~FailedSecondPublicationWitness
NotReachedHappy == ~HappyWitness
NotReachedConcurrentReservations ==
  ~(batch = 1 /\ live = {A1, B1} /\ usedPages = PageCap
    /\ usedBytes = A1.bytes + B1.bytes /\ usedBytes <= ByteCap
    /\ published = {} /\ staging = {} /\ staged = {})
NotReachedFailure == ~FailureWitness
NotReachedPostSuccessRejection == ~PostSuccessRejectionWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
SingleLossRecovery ==
  /\ batch = 3
  /\ lost = {A2}
  /\ published = {A1, B1, A3, B3}
  /\ live = {}
  /\ usedPages = 0
  /\ usedBytes = 0
  /\ result = Report("accepted", {"a3", "b3"}, 3)
NotReachedSingleLossRecovery == ~SingleLossRecovery

NotReachedOversizedBeforeReceive == ~OversizedBeforeReceiveWitness

\* Refinement map (model -> implementation boundary):
\*  live, usedPages, usedBytes   charged pages and the shared counters of the
\*                               admission pool; the permit is the charge record
\*                               and no state exists with a page but no charge
\*  Admit                        try_reserve: checked length precondition, then
\*                               charge under one serialized counter update
\*  CompleteStage                callback success after exact admitted length
\*  FailStage                    callback failure, independent of bytes written
\*  PublishPage                    individual durable page commit after exact
\*                               successful staging completion
\*  FailPublish                    failed second page commit; earlier durable
\*                               publication remains visible
\*  Reject                        the oversized / over-capacity decision taken
\*                               before staging, with no charge created
\*  Release                      cancel/drop path returning the permit once
\*  rejected                     the rejected decision evidence (Oversized and
\*                               capacity refusals), never a negative for a
\*                               key, tag, authority, scope, edge or retirement
\*  CloseRound                   end of the first accepted pair's batch
\*  Restart                      process restart: volatile charges and pending
\*                               callbacks dropped; only exact completed pages
\*                               remain in durable publication
\*  result                       reported decision/evidence for the live batch
\*  RequiredPages                complete page set needed for a batch publication
\*
====
