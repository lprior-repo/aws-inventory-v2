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

Request == /\ latest.gen < MaxGen
           /\ \E url \in Urls : latest' = [gen |-> latest.gen + 1, url |-> url]
           /\ visible' = EmptyEvent
           /\ UNCHANGED <<active, phase, session, fields, labelSource, out, retried>>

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

OpenSuccess == /\ phase = "Open" /\ phase' = "Detail" /\ session' = active.url
               /\ fields' = IF fields = "Ready" THEN fields ELSE "Pending"
               /\ UNCHANGED <<latest, active, labelSource, out, visible, retried>>

ReadDetail == /\ phase = "Detail" /\ phase' = "Labels"
              /\ UNCHANGED <<latest, active, session, fields, labelSource, out, visible, retried>>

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
