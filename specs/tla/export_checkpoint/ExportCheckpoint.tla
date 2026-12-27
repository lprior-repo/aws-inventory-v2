---- MODULE ExportCheckpoint ----
EXTENDS Naturals

CONSTANT Pages, KeepTail, ReplaceFinal, AbortOnDrop
ASSUME Pages \in Nat /\ Pages > 0 /\ KeepTail \in BOOLEAN /\ ReplaceFinal \in BOOLEAN

VARIABLES mode, phase, locked, partial, len, synced, cp, cursor,
          out, outLen, outSync, temp, success, waiter, detached, terminal, detachedBeforeLink
v == <<mode, phase, locked, partial, len, synced, cp, cursor,
       out, outLen, outSync, temp, success, waiter, detached, terminal, detachedBeforeLink>>
N == Pages + 1
Phases == {"Idle", "Write", "Staged", "Synced", "Ready",
           "Publishing", "Linked", "Durable", "Unstaged", "Clean"}
Init ==
  /\ mode = "None" /\ phase = "Idle" /\ locked = FALSE
  /\ partial = FALSE /\ len = 0 /\ synced = 0 /\ cp = 0 /\ cursor = 0
  /\ out = "Absent" /\ outLen = 0 /\ outSync = FALSE /\ temp = FALSE /\ success = FALSE
  /\ waiter = FALSE /\ detached = FALSE /\ terminal = "None" /\ detachedBeforeLink = FALSE

Start(m) ==
  /\ phase = "Idle" /\ out = "Absent" /\ cp = 0
  /\ ~partial
  /\ mode' = m /\ phase' = "Write" /\ locked' = TRUE
  /\ partial' = TRUE /\ len' = 0 /\ synced' = 0 /\ cursor' = 0
  /\ temp' = (m = "Snapshot")
  /\ waiter' = TRUE /\ detached' = FALSE /\ terminal' = "None" /\ detachedBeforeLink' = FALSE
  /\ UNCHANGED <<cp,out,outLen,outSync,success>>

Resume(matched) ==
  /\ phase = "Idle" /\ out = "Absent" /\ partial /\ cp > 0
  /\ matched /\ len >= cp
  /\ mode' = "Live" /\ locked' = TRUE /\ cursor' = cp
  /\ phase' = IF cp = N THEN "Ready" ELSE "Write"
  /\ len' = IF KeepTail THEN len ELSE cp
  /\ synced' = cp
  /\ waiter' = TRUE /\ detached' = FALSE /\ terminal' = "None" /\ detachedBeforeLink' = FALSE
  /\ UNCHANGED <<partial,cp,out,outLen,outSync,temp,success>>

Append ==
  /\ phase = "Write" /\ cursor < N
  /\ len' = len + 1 /\ cursor' = cursor + 1 /\ phase' = "Staged"
  /\ UNCHANGED <<mode,locked,partial,synced,cp,out,outLen,outSync,temp,success,waiter,detached,terminal,detachedBeforeLink>>

SyncData ==
  /\ phase = "Staged"
  /\ synced' = len /\ phase' = "Synced"
  /\ UNCHANGED <<mode,locked,partial,len,cp,cursor,out,outLen,outSync,temp,success,waiter,detached,terminal,detachedBeforeLink>>

Save ==
  /\ phase = "Synced"
  /\ cp' = IF mode = "Live" THEN cursor ELSE 0
  /\ phase' = IF cursor = N THEN "Ready" ELSE "Write"
  /\ UNCHANGED <<mode,locked,partial,len,synced,cursor,out,outLen,outSync,temp,success,waiter,detached,terminal,detachedBeforeLink>>

BeginPublish ==
  /\ phase = "Ready" /\ phase' = "Publishing"
  /\ UNCHANGED <<mode,locked,partial,len,synced,cp,cursor,out,outLen,outSync,temp,success,waiter,detached,terminal,detachedBeforeLink>>

Link ==
  /\ phase = "Publishing"
  /\ out = "Absent" \/ ReplaceFinal
  /\ out' = "Artifact" /\ outLen' = len /\ phase' = "Linked"
  /\ UNCHANGED <<mode,locked,partial,len,synced,cp,cursor,outSync,temp,success,waiter,detached,terminal,detachedBeforeLink>>

SyncLink ==
  /\ phase = "Linked" /\ phase' = "Durable" /\ outSync' = TRUE
  /\ UNCHANGED <<mode,locked,partial,len,synced,cp,cursor,out,outLen,temp,success,waiter,detached,terminal,detachedBeforeLink>>
Unstage ==
  /\ phase = "Durable" /\ phase' = IF mode = "Live" THEN "Unstaged" ELSE "Clean"
  /\ partial' = FALSE /\ temp' = FALSE
  /\ UNCHANGED <<mode,locked,len,synced,cp,cursor,out,outLen,outSync,success,waiter,detached,terminal,detachedBeforeLink>>
Clean ==
  /\ phase = "Unstaged" /\ phase' = "Clean" /\ cp' = 0
  /\ UNCHANGED <<mode,locked,partial,temp,len,synced,cursor,out,outLen,outSync,success,waiter,detached,terminal,detachedBeforeLink>>
PublicationPhases == {"Publishing", "Linked", "Durable", "Unstaged", "Clean"}

WorkerComplete ==
  /\ phase = "Clean" /\ phase' = "Idle" /\ locked' = FALSE /\ terminal' = "Complete"
  /\ UNCHANGED <<mode,partial,len,synced,cp,cursor,out,outLen,outSync,temp,success,waiter,detached,detachedBeforeLink>>
DeliverReceipt ==
  /\ terminal = "Complete" /\ waiter /\ ~success
  /\ success' = TRUE /\ waiter' = FALSE
  /\ UNCHANGED <<mode,phase,locked,partial,len,synced,cp,cursor,out,outLen,outSync,temp,detached,terminal,detachedBeforeLink>>

DropWaiter ==
  /\ waiter /\ (phase \in PublicationPhases \/ terminal = "Complete")
  /\ waiter' = FALSE /\ detached' = TRUE
  /\ detachedBeforeLink' = (phase = "Publishing")
  /\ IF AbortOnDrop /\ phase \in PublicationPhases
        THEN /\ phase' = "Idle" /\ locked' = FALSE
             /\ terminal' = "HardStop"
        ELSE UNCHANGED <<phase,locked,terminal>>
  /\ UNCHANGED <<mode,partial,len,synced,cp,cursor,out,outLen,outSync,temp,success>>

OtherFinal ==
  /\ phase = "Publishing" /\ out = "Absent"
  /\ out' = "External"
  /\ UNCHANGED <<mode,phase,locked,partial,len,synced,cp,cursor,outLen,outSync,temp,success,waiter,detached,terminal,detachedBeforeLink>>

LinkFailed ==
  /\ phase = "Publishing"
  /\ phase' = "Idle" /\ locked' = FALSE /\ cursor' = 0
  /\ partial' = IF mode = "Live" THEN partial ELSE FALSE
  /\ len' = IF mode = "Live" THEN len ELSE 0
  /\ synced' = IF mode = "Live" THEN synced ELSE 0
  /\ temp' = FALSE /\ waiter' = FALSE /\ terminal' = "LinkError"
  /\ UNCHANGED <<mode,cp,out,outLen,outSync,success,detached,detachedBeforeLink>>

WorkerIoFail ==
  /\ phase \in {"Linked", "Durable", "Unstaged", "Clean"}
  /\ phase' = "Idle" /\ locked' = FALSE /\ waiter' = FALSE
  /\ terminal' = "PublishedError"
  /\ UNCHANGED <<mode,partial,len,synced,cp,cursor,out,outLen,outSync,temp,success,detached,detachedBeforeLink>>

Abort(hard, persistedLen) ==
  /\ phase # "Idle"
  /\ hard \/ phase \notin PublicationPhases
  /\ persistedLen \in synced..len
  /\ phase' = "Idle" /\ locked' = FALSE
  /\ partial' = IF mode = "Snapshot" THEN FALSE ELSE partial
  /\ len' = IF mode = "Snapshot" THEN 0 ELSE persistedLen
  /\ synced' = IF mode = "Snapshot" THEN 0 ELSE synced
  /\ cursor' = 0
  /\ temp' = IF mode = "Snapshot" THEN temp /\ hard ELSE FALSE
  /\ waiter' = FALSE /\ terminal' = IF hard THEN "HardStop" ELSE "PreHandoffAbort"
  /\ UNCHANGED <<mode,cp,out,outLen,outSync,success,detached,detachedBeforeLink>>

PublishStep == Link \/ SyncLink \/ Unstage \/ Clean \/ WorkerComplete
Next ==
  \/ \E m \in {"Live", "Snapshot"} : Start(m)
  \/ \E matched \in BOOLEAN : Resume(matched)
  \/ Append \/ SyncData \/ Save \/ BeginPublish \/ PublishStep
  \/ DeliverReceipt \/ DropWaiter \/ LinkFailed \/ WorkerIoFail \/ OtherFinal
  \/ \E h \in BOOLEAN, n \in 0..(N+1) : Abort(h,n)
Spec == Init /\ [][Next]_v /\ WF_v(PublishStep) /\ WF_v(LinkFailed)

TypeOK ==
  /\ mode \in {"Live", "Snapshot", "None"} /\ phase \in Phases
  /\ out \in {"Absent", "Artifact", "External"}
  /\ len \in 0..(N+1) /\ synced \in 0..(N+1) /\ outLen \in 0..(N+1)
  /\ cp \in 0..N /\ cursor \in 0..N
  /\ locked \in BOOLEAN /\ partial \in BOOLEAN /\ temp \in BOOLEAN
  /\ outSync \in BOOLEAN /\ success \in BOOLEAN
  /\ waiter \in BOOLEAN /\ detached \in BOOLEAN /\ detachedBeforeLink \in BOOLEAN
  /\ terminal \in {"None","Complete","LinkError","PublishedError","HardStop","PreHandoffAbort"}
LockMatches == locked <=> phase # "Idle"
TrustedCheckpoint == (cp > 0 /\ out # "Artifact") => (partial /\ cp <= synced /\ synced <= len)
WriterTracksCursor == phase \in {"Write","Staged","Synced","Ready","Publishing"} => len = cursor
OnlyCompletePublished == out = "Artifact" => outLen = N
PublicationComplete ==
  terminal = "Complete" => (out = "Artifact" /\ outSync /\ ~partial /\ ~temp /\ cp = 0 /\ ~locked)
ReceiptImpliesComplete == success => (terminal = "Complete" /\ ~waiter /\ ~detached)
DetachedHasNoReceipt == detached => (~waiter /\ ~success)
WaiterDropPreservesPublication ==
  [][(phase \in PublicationPhases /\ waiter /\ detached') =>
       UNCHANGED <<phase,locked,partial,len,synced,cp,cursor,out,outLen,outSync,temp,terminal>>]_v
PublicationEndsEvenIfDetached ==
  [](phase \in PublicationPhases /\ detached => <>(phase \notin PublicationPhases))
PublishedErrorRetainsOutput == terminal = "PublishedError" => (out = "Artifact" /\ ~locked)
NoDetachedCompletion == ~(terminal = "Complete" /\ detachedBeforeLink /\ ~success)
NoWorkerErrorAfterLink == terminal # "PublishedError"
NoHardStopAfterLink == ~(terminal = "HardStop" /\ out = "Artifact")
NoOverwrite == [][out # "Absent" => UNCHANGED <<out,outLen>>]_v
=============================================================================
