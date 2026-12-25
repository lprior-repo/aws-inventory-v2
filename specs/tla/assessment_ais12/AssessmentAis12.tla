---- MODULE AssessmentAis12 ----
EXTENDS Naturals, FiniteSets

CONSTANTS Sections, Outcomes, Refusing

VARIABLES verdict, published, previous, phase

vars == <<verdict, published, previous, phase>>

Verified == "Verified"
Refused == "Refused"
Pending == "Pending"

Init ==
  /\ verdict = [s \in Sections |-> Pending]
  /\ published = FALSE
  /\ previous = "none"
  /\ phase = "collect"

Decide(s) ==
  /\ phase = "collect"
  /\ verdict[s] = Pending
  /\ verdict' = [verdict EXCEPT ![s] = IF s \in Refusing THEN Refused ELSE Verified]
  /\ UNCHANGED <<published, previous, phase>>

Seal ==
  /\ phase = "collect"
  /\ \A s \in Sections: verdict[s] /= Pending
  /\ phase' = IF \A s \in Sections: verdict[s] = Verified THEN "publish" ELSE "refuse"
  /\ UNCHANGED <<verdict, published, previous>>

Publish ==
  /\ phase = "publish"
  /\ published' = TRUE
  /\ previous' = "new"
  /\ phase' = "done"
  /\ UNCHANGED verdict

Refuse ==
  /\ phase = "refuse"
  /\ phase' = "done"
  /\ UNCHANGED <<verdict, published, previous>>

Next == (\E s \in Sections: Decide(s)) \/ Seal \/ Publish \/ Refuse

Spec == Init /\ [][Next]_vars /\ WF_vars(Seal) /\ WF_vars(Publish) /\ WF_vars(Refuse)

TypeOK ==
  /\ verdict \in [Sections -> {Pending, Verified, Refused}]
  /\ published \in BOOLEAN
  /\ phase \in {"collect", "publish", "refuse", "done"}

PublishRequiresAllVerified ==
  published => \A s \in Sections: verdict[s] = Verified

RefusalKeepsPrevious ==
  (phase = "done" /\ ~published) => previous = "none"

NotReachedPublish == ~published
NotReachedRefusal == ~(phase = "done" /\ ~published)
====
