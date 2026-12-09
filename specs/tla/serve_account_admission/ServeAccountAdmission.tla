---- MODULE ServeAccountAdmission ----
EXTENDS Naturals, FiniteSets
CONSTANTS SameAccount, CheckSeed
Actor == 1..2
Sweep == 1..3
Account == 1..2
NoSweep == 0
AccountOf(a) == IF SameAccount THEN 1 ELSE a
VARIABLES pc, hint, selected, owner, active
vars == <<pc, hint, selected, owner, active>>
Init ==
  /\ pc = [a \in Actor |-> "idle"]
  /\ hint = [a \in Actor |-> NoSweep]
  /\ selected = [a \in Actor |-> NoSweep]
  /\ owner = [s \in Sweep |-> 0]
  /\ active = {}
Pending(a) == {s \in active : owner[s] = AccountOf(a)}
Plan(a) ==
  /\ pc[a] = "idle"
  /\ IF Pending(a) = {}
     THEN /\ pc' = [pc EXCEPT ![a] = "fresh"]
          /\ UNCHANGED hint
     ELSE /\ \E s \in Pending(a): hint' = [hint EXCEPT ![a] = s]
          /\ pc' = [pc EXCEPT ![a] = "resume"]
  /\ UNCHANGED <<selected, owner, active>>
FreshManifest(a, s) ==
  /\ pc[a] = "fresh" /\ owner[s] = 0
  /\ owner' = [owner EXCEPT ![s] = AccountOf(a)]
  /\ selected' = [selected EXCEPT ![a] = s]
  /\ pc' = [pc EXCEPT ![a] = "manifest"]
  /\ UNCHANGED <<hint, active>>
Resume(a, s) ==
  /\ pc[a] = "resume" /\ s \in Pending(a)
  /\ selected' = [selected EXCEPT ![a] = s]
  /\ pc' = [pc EXCEPT ![a] = "manifest"]
  /\ UNCHANGED <<hint, owner, active>>
ResumeGone(a) ==
  /\ pc[a] = "resume" /\ Pending(a) = {}
  /\ pc' = [pc EXCEPT ![a] = "failed"]
  /\ UNCHANGED <<hint, selected, owner, active>>
Seed(a) ==
  /\ pc[a] = "manifest"
  /\ LET s == selected[a] IN
     IF ~CheckSeed \/ Pending(a) \subseteq {s}
     THEN /\ active' = active \cup {s}
          /\ pc' = [pc EXCEPT ![a] = "run"]
     ELSE /\ active' = active
          /\ pc' = [pc EXCEPT ![a] = "conflict"]
  /\ UNCHANGED <<hint, selected, owner>>
Finish(a) ==
  /\ pc[a] = "run" /\ selected[a] \in active
  /\ active' = active \ {selected[a]}
  /\ pc' = [pc EXCEPT ![a] = "done"]
  /\ UNCHANGED <<hint, selected, owner>>
Stop(a) ==
  /\ pc[a] \in {"idle", "fresh", "resume", "manifest", "run"}
  /\ pc' = [pc EXCEPT ![a] = "stopped"]
  /\ UNCHANGED <<hint, selected, owner, active>>
Retry(a) ==
  /\ pc[a] \in {"done", "conflict", "failed"}
  /\ pc' = [pc EXCEPT ![a] = "idle"]
  /\ hint' = [hint EXCEPT ![a] = NoSweep]
  /\ selected' = [selected EXCEPT ![a] = NoSweep]
  /\ UNCHANGED <<active, owner>>
Next ==
  \/ \E a \in Actor: Plan(a) \/ ResumeGone(a) \/ Seed(a) \/ Finish(a) \/ Stop(a) \/ Retry(a)
  \/ \E a \in Actor, s \in Sweep: FreshManifest(a,s) \/ Resume(a,s)
Spec == Init /\ [][Next]_vars
OneActivePerAccount == \A a \in Actor: Cardinality(Pending(a)) <= 1
OwnSelected ==
   \A a \in Actor: selected[a] # NoSweep => owner[selected[a]] = AccountOf(a)
NoSeedContention == \A a \in Actor: pc[a] # "conflict"
NoHintDrift ==
   \A a \in Actor: hint[a] # NoSweep /\ selected[a] # NoSweep => hint[a] = selected[a]
NoConcurrentDifferentAccounts == Cardinality(active) <= 1
====
