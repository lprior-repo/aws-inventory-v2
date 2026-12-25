---- MODULE InvestigationFieldSession ----
EXTENDS Naturals, Sequences
CONSTANTS MaxGen, ReuseLabels, IgnoreGeneration
VARIABLES latest, active, phase, session, fields, labelSource, out, visible, retried
vars == <<latest, active, phase, session, fields, labelSource, out, visible, retried>>

None == "none"
Urls == {"A", "B"}
Req == [gen : 0..MaxGen, url : Urls \cup {None}]
EmptyReq == [gen |-> 0, url |-> None]
Event == [request : Req, labels : Urls \cup {None}]
EmptyEvent == [request |-> EmptyReq, labels |-> None]

Init == /\ latest = EmptyReq /\ active = EmptyReq /\ phase = "Idle"
        /\ session = None /\ fields = "Absent" /\ labelSource = None
        /\ out = <<>> /\ visible = EmptyEvent /\ retried = FALSE

(* investigate.rs:383-430, 536-543; worker.rs:59-67 *)
Request == /\ latest.gen < MaxGen
           /\ \E url \in Urls : latest' = [gen |-> latest.gen + 1, url |-> url]
           /\ visible' = EmptyEvent
           /\ UNCHANGED <<active, phase, session, fields, labelSource, out, retried>>

(* investigate.rs:161-184 (reload) bumps the generation and clears the panel;
   investigate.rs:200 discards events that no longer apply_to the generation.
   Clear resets the in-flight session to a clean slate at a fresh generation so
   a stale completion queued before the clear cannot replace the cleared state:
   VisibleIsCurrent holds via visible' = EmptyEvent, and Poll's generation match
   drops any event whose request generation is older than the cleared latest. *)
Clear == /\ latest.gen < MaxGen
         /\ latest' = [gen |-> latest.gen + 1, url |-> None]
         /\ visible' = EmptyEvent
         /\ active' = latest'
         /\ phase' = "Idle"
         /\ session' = None
         /\ fields' = "Absent"
         /\ labelSource' = None
         /\ out' = <<>>
         /\ retried' = FALSE

(* Latest watch value may supersede work at open/detail/field-await.
   Once all futures return, a completed event can still be queued. *)
TakeLatest == /\ latest.gen > active.gen /\ phase # "Publish"
              /\ (phase # "Labels" \/ fields = "Pending")
              /\ active' = latest
              /\ IF session = latest.url
                    THEN /\ phase' = "Detail" /\ session' = session
                         /\ fields' = IF fields = "Retry" THEN "Pending" ELSE fields
                         /\ retried' = (retried \/ fields = "Retry")
                         /\ labelSource' = labelSource
                    ELSE /\ phase' = "Open" /\ session' = None
                         /\ fields' = IF ReuseLabels /\ fields = "Ready" THEN fields ELSE "Absent"
                         /\ labelSource' = IF fields' = "Ready" THEN labelSource ELSE None
                         /\ retried' = retried
              /\ UNCHANGED <<latest, out, visible>>

(* worker.rs:198-231, 116-133 *)
OpenSuccess == /\ phase = "Open" /\ phase' = "Detail" /\ session' = active.url
               /\ fields' = IF fields = "Ready" THEN fields ELSE "Pending"
               /\ UNCHANGED <<latest, active, labelSource, out, visible, retried>>

(* A successful detail future waits for pending labels before outcome publication. *)
ReadDetail == /\ phase = "Detail" /\ phase' = "Labels"
              /\ UNCHANGED <<latest, active, session, fields, labelSource, out, visible, retried>>

(* worker.rs:136-147, 239-260: absent/malformed are terminal for session;
   transient DB/join failure is retried at next request; labels not required. *)
ReadLabels == /\ phase = "Labels" /\ phase' = "Publish"
              /\ IF fields = "Pending"
                    THEN \/ /\ fields' = "Ready" /\ labelSource' = session
                         \/ /\ fields' = "Fallback" /\ labelSource' = None
                         \/ /\ fields' = "Retry" /\ labelSource' = None
                    ELSE UNCHANGED <<fields, labelSource>>
              /\ UNCHANGED <<latest, active, session, out, visible, retried>>

Publish == /\ phase = "Publish" /\ Len(out) < 2 /\ phase' = "Idle"
           /\ out' = Append(out, [request |-> active, labels |-> labelSource])
           /\ UNCHANGED <<latest, active, session, fields, labelSource, visible, retried>>

(* investigate.rs:438-481 *)
Poll == /\ Len(out) > 0 /\ out' = Tail(out)
        /\ visible' = IF IgnoreGeneration \/ Head(out).request.gen = latest.gen
                        THEN Head(out) ELSE visible
        /\ UNCHANGED <<latest, active, phase, session, fields, labelSource, retried>>

Next == Request \/ Clear \/ TakeLatest \/ OpenSuccess \/ ReadDetail \/ ReadLabels \/ Publish \/ Poll
Spec == Init /\ [][Next]_vars
LabelsMatch == \A i \in 1..Len(out):
    out[i].labels = None \/ out[i].labels = out[i].request.url
VisibleIsCurrent == visible = EmptyEvent \/ visible.request = latest
RetryUnreachable == ~retried
FallbackUnreachable == fields # "Fallback"
====
