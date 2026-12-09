---- MODULE ExportCheckpoint ----
EXTENDS Naturals

CONSTANT Pages, KeepTail, ReplaceFinal
ASSUME Pages \in Nat /\ Pages > 0 /\ KeepTail \in BOOLEAN /\ ReplaceFinal \in BOOLEAN

(* Exact-main 7294d32: one output identity and one cooperative lock owner.
   The unit of length is a serialized header or illustrative page. The
   staged tail may stand for torn/extra bytes and is not a trusted cursor. *)
VARIABLES mode, phase, locked, partial, len, synced, cp, cursor,
          out, outLen, outSync, temp, success
v == <<mode, phase, locked, partial, len, synced, cp, cursor,
       out, outLen, outSync, temp, success>>
N == Pages + 1
Phases == {"Idle", "Write", "Staged", "Synced", "Ready",
           "Publishing", "Linked", "Durable", "Unstaged", "Clean"}
Init ==
  /\ mode = "None" /\ phase = "Idle" /\ locked = FALSE
  /\ partial = FALSE /\ len = 0 /\ synced = 0 /\ cp = 0 /\ cursor = 0
  /\ out = "Absent" /\ outLen = 0 /\ outSync = FALSE /\ temp = FALSE /\ success = FALSE

(* run:27-39,98-99; files:54-91; writer:29-44 *)
Start(m) ==
  /\ phase = "Idle" /\ out = "Absent" /\ cp = 0
  /\ ~partial
  /\ mode' = m /\ phase' = "Write" /\ locked' = TRUE
  /\ partial' = TRUE /\ len' = 0 /\ synced' = 0 /\ cursor' = 0
  /\ temp' = (m = "Snapshot")
  /\ UNCHANGED <<cp,out,outLen,outSync,success>>

(* run:83-96; checkpoint:32-72; writer:61-109. "matched" abstracts
   all identity, cursor, digest, length, hash, and budget checks. *)
Resume(matched) ==
  /\ phase = "Idle" /\ out = "Absent" /\ partial /\ cp > 0
  /\ matched /\ len >= cp
  /\ mode' = "Live" /\ locked' = TRUE /\ cursor' = cp
  /\ phase' = IF cp = N THEN "Ready" ELSE "Write"
  /\ len' = IF KeepTail THEN len ELSE cp
  /\ synced' = cp
  /\ UNCHANGED <<partial,cp,out,outLen,outSync,temp,success>>

(* run:171-174,189-223; writer:122-171. *)
Append ==
  /\ phase = "Write" /\ cursor < N
  /\ len' = len + 1 /\ cursor' = cursor + 1 /\ phase' = "Staged"
  /\ UNCHANGED <<mode,locked,partial,synced,cp,out,outLen,outSync,temp,success>>

(* run:219-228,242-263; writer:175-178 *)
SyncData ==
  /\ phase = "Staged"
  /\ synced' = len /\ phase' = "Synced"
  /\ UNCHANGED <<mode,locked,partial,len,cp,cursor,out,outLen,outSync,temp,success>>

(* Live header/page checkpoint rename+dir sync; snapshots never checkpoint.
   Intermediate checkpoint temp contents aren't a resume source. *)
Save ==
  /\ phase = "Synced"
  /\ cp' = IF mode = "Live" THEN cursor ELSE 0
  /\ phase' = IF cursor = N THEN "Ready" ELSE "Write"
  /\ UNCHANGED <<mode,locked,partial,len,synced,cursor,out,outLen,outSync,temp,success>>

(* run:49-63; files:94-102. Once handed to spawn_blocking, ordinary
   caller cancellation does not free the lock or stop publication. *)
BeginPublish ==
  /\ phase = "Ready" /\ phase' = "Publishing"
  /\ UNCHANGED <<mode,locked,partial,len,synced,cp,cursor,out,outLen,outSync,temp,success>>

(* files:103-119. A preexisting destination cannot be replaced. *)
Link ==
  /\ phase = "Publishing"
  /\ out = "Absent" \/ ReplaceFinal
  /\ out' = "Artifact" /\ outLen' = len /\ phase' = "Linked"
  /\ UNCHANGED <<mode,locked,partial,len,synced,cp,cursor,outSync,temp,success>>

(* files:120-136. First dir sync makes link durable before cleanup.
   The final directory sync is needed before export reports success. *)
SyncLink ==
  /\ phase = "Linked" /\ phase' = "Durable" /\ outSync' = TRUE
  /\ UNCHANGED <<mode,locked,partial,len,synced,cp,cursor,out,outLen,temp,success>>
Unstage ==
  /\ phase = "Durable" /\ phase' = IF mode = "Live" THEN "Unstaged" ELSE "Clean"
  /\ partial' = FALSE /\ temp' = FALSE
  /\ UNCHANGED <<mode,locked,len,synced,cp,cursor,out,outLen,outSync,success>>
Clean ==
  /\ phase = "Unstaged" /\ phase' = "Clean" /\ cp' = 0
  /\ UNCHANGED <<mode,locked,partial,temp,len,synced,cursor,out,outLen,outSync,success>>
Confirm ==
  /\ phase = "Clean" /\ phase' = "Idle" /\ locked' = FALSE /\ success' = TRUE
  /\ UNCHANGED <<mode,partial,len,synced,cp,cursor,out,outLen,outSync,temp>>

(* A separate producer wins the destination before Link. *)
OtherFinal ==
  /\ phase = "Publishing" /\ out = "Absent"
  /\ out' = "External"
  /\ UNCHANGED <<mode,phase,locked,partial,len,synced,cp,cursor,outLen,outSync,temp,success>>

(* Resolve an error/cancel/stop at the indicated boundary. If stopped
   before the header checkpoint, live .partial may be orphaned. Hard
   interruption can also leave an uncited randomly named snapshot file.
   A failure after Link returns a visible output, never rolls it back.
   Checkpoint survives as last renamed completed-stage record. *)
LinkFailed ==
  /\ phase = "Publishing"
  /\ phase' = "Idle" /\ locked' = FALSE /\ cursor' = 0
  /\ partial' = IF mode = "Live" THEN partial ELSE FALSE
  /\ len' = IF mode = "Live" THEN len ELSE 0
  /\ synced' = IF mode = "Live" THEN synced ELSE 0
  /\ temp' = FALSE
  /\ UNCHANGED <<mode,cp,out,outLen,outSync,success>>

Stop(hard, persistedLen) ==
  /\ phase # "Idle"
  /\ hard \/ phase \notin {"Publishing"}
  /\ persistedLen \in synced..len
  /\ phase' = "Idle" /\ locked' = FALSE
  /\ partial' = IF mode = "Snapshot" THEN FALSE ELSE partial
  /\ len' = IF mode = "Snapshot" THEN 0 ELSE persistedLen
  /\ synced' = IF mode = "Snapshot" THEN 0 ELSE synced
  /\ cursor' = 0
  /\ temp' = IF mode = "Snapshot" THEN temp /\ (hard \/ phase = "Linked") ELSE FALSE
  /\ UNCHANGED <<mode,cp,out,outLen,outSync,success>>

Next ==
  \/ \E m \in {"Live", "Snapshot"} : Start(m)
  \/ \E matched \in BOOLEAN : Resume(matched)
  \/ Append \/ SyncData \/ Save \/ BeginPublish \/ Link \/ SyncLink \/ Unstage \/ Clean \/ Confirm \/ LinkFailed
  \/ OtherFinal
  \/ \E h \in BOOLEAN, n \in 0..(N+1) : Stop(h,n)
Spec == Init /\ [][Next]_v

TypeOK ==
  /\ mode \in {"Live", "Snapshot", "None"} /\ phase \in Phases
  /\ out \in {"Absent", "Artifact", "External"}
  /\ len \in 0..(N+1) /\ synced \in 0..(N+1) /\ outLen \in 0..(N+1)
  /\ cp \in 0..N /\ cursor \in 0..N
  /\ locked \in BOOLEAN /\ partial \in BOOLEAN /\ temp \in BOOLEAN
  /\ outSync \in BOOLEAN /\ success \in BOOLEAN
LockMatches == locked <=> phase # "Idle"
TrustedCheckpoint == (cp > 0 /\ out # "Artifact") => (partial /\ cp <= synced /\ synced <= len)
WriterTracksCursor == phase \in {"Write","Staged","Synced","Ready","Publishing"} => len = cursor
OnlyCompletePublished == out = "Artifact" => outLen = N
SuccessIsDurable == success => (out = "Artifact" /\ outSync /\ ~partial /\ ~temp /\ cp = 0)
NoOverwrite == [][out # "Absent" => UNCHANGED <<out,outLen>>]_v
=============================================================================
