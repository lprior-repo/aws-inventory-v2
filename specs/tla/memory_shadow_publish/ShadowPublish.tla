---- MODULE ShadowPublish ----
EXTENDS FiniteSets
CONSTANTS Recheck, VerifyBeforeCommit, MaskCommitCancel
VARIABLES phase, stop, rival, writes, store, reply
vars == <<phase, stop, rival, writes, store, reply>>
Steps == {"manifest", "replay", "verified", "projection"}
Init ==
  /\ phase = "preflight"
  /\ stop = FALSE /\ rival = FALSE
  /\ writes = {} /\ store = {} /\ reply = "none"
Preflight ==
  /\ phase = "preflight" /\ ~stop
  /\ phase' = "acquire"
  /\ UNCHANGED <<stop, rival, writes, store, reply>>
Rival ==
  /\ phase = "acquire" /\ ~rival
  /\ rival' = TRUE
  /\ UNCHANGED <<phase, stop, writes, store, reply>>
Acquire ==
  /\ phase = "acquire" /\ ~stop
  /\ phase' = "admit"
  /\ UNCHANGED <<stop, rival, writes, store, reply>>
Admit ==
  /\ phase = "admit" /\ ~stop /\ (~rival \/ ~Recheck)
  /\ phase' = "replay" /\ writes' = {"manifest"}
  /\ UNCHANGED <<stop, rival, store, reply>>
Stage(from, to, effect) ==
  /\ phase = from /\ ~stop
  /\ phase' = to /\ writes' = writes \cup {effect}
  /\ UNCHANGED <<stop, rival, store, reply>>
Replay == Stage("replay", "verify", "replay")
Verify == Stage("verify", "flush", "verified")
Flush == Stage("flush", "ready", "projection")
RequestStop ==
  /\ phase # "done" /\ ~stop
  /\ stop' = TRUE /\ UNCHANGED <<phase, rival, writes, store, reply>>
Finish(outcome, durable) ==
  /\ phase' = "done" /\ reply' = outcome
  /\ store' = durable /\ writes' = {}
  /\ UNCHANGED <<stop, rival>>
CancelBefore ==
  /\ phase \notin {"commit", "done"} /\ stop
  /\ Finish("cancelled", {})
PreparationFailure ==
  /\ phase \in {"acquire", "admit", "replay", "verify", "flush"}
  /\ ~stop
  /\ Finish("rejected", {})
RejectRival ==
  /\ phase = "admit" /\ ~stop /\ rival /\ Recheck
  /\ Finish("not-fresh", {})
Dispatch ==
  /\ ~stop
  /\ (phase = "ready" \/ (~VerifyBeforeCommit /\ phase = "verify"))
  /\ phase' = "commit"
  /\ UNCHANGED <<stop, rival, writes, store, reply>>
Settle ==
  /\ phase = "commit"
  /\ \/ Finish("success", writes)
     \/ Finish("unknown", writes)
     \/ Finish("unknown", {})
BadLateCancel ==
  /\ ~MaskCommitCancel /\ phase = "commit" /\ stop
  /\ Finish("cancelled", writes)
Next ==
  \/ Preflight \/ Rival \/ Acquire \/ Admit \/ Replay \/ Verify \/ Flush
  \/ RequestStop \/ CancelBefore \/ PreparationFailure \/ RejectRival \/ Dispatch
  \/ Settle \/ BadLateCancel
  \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"preflight", "acquire", "admit", "replay", "verify", "flush", "ready", "commit", "done"}
  /\ stop \in BOOLEAN /\ rival \in BOOLEAN
  /\ writes \in SUBSET Steps /\ store \in SUBSET Steps
  /\ reply \in {"none", "cancelled", "rejected", "not-fresh", "success", "unknown"}
SameAccountFreshness == rival => (writes = {} /\ store = {})
AllOrNone == store \in {{}, Steps}
PublishedOnlyOnCommitOutcome == store # {} => phase = "done" /\ reply \in {"success", "unknown"}
ReplyTruth == (reply = "success" => store = Steps)
              /\ (reply \in {"rejected", "not-fresh", "cancelled"} => store = {})
NoUnknownDurable == ~(reply = "unknown" /\ store = Steps)
NoLateStopSuccess == ~(reply = "success" /\ stop)
NoRejectedRival == ~(rival /\ reply = "not-fresh")
====
