----------------------- MODULE RegionExclusionSummary -------------------------
EXTENDS Naturals, FiniteSets
CONSTANT Fault
VARIABLES phase, pending, counted
vars == <<phase, pending, counted>>

Scopes == {"seed", "late", "ordinary"}
Init == /\ phase = [s \in Scopes |-> "new"]
        /\ pending = {}
        /\ counted = {}

Seed(s) ==
    /\ phase[s] = "new"
    /\ phase' = [phase EXCEPT ![s] = IF s = "seed" THEN "excluded" ELSE "ready"]
    /\ pending' = IF s = "seed" THEN pending ELSE pending \cup {s}
    /\ UNCHANGED counted

Claim(s) ==
    /\ phase[s] = "ready"
    /\ phase' = [phase EXCEPT ![s] = "leased"]
    /\ UNCHANGED <<pending, counted>>

Finish(s) ==
    /\ phase[s] = "leased"
    /\ phase' = [phase EXCEPT ![s] = IF s = "late" THEN "excluded" ELSE "unobserved"]
    /\ pending' = pending \ {s}
    /\ counted' = IF (s = "late" /\ Fault = "countLate") \/
                     (s = "ordinary" /\ Fault # "dropOrdinary")
                  THEN counted \cup {s} ELSE counted

Next == \E s \in Scopes : Seed(s) \/ Claim(s) \/ Finish(s)
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in [Scopes -> {"new", "ready", "leased", "excluded", "unobserved"}]
          /\ pending \subseteq Scopes
          /\ counted \subseteq Scopes

PendingExact == pending = {s \in Scopes : phase[s] \in {"ready", "leased"}}
SummaryExact == counted = {s \in Scopes : phase[s] = "unobserved"}
MixedTerminalUnreachable ==
    ~(phase["seed"] = "excluded" /\ phase["late"] = "excluded" /\
      phase["ordinary"] = "unobserved" /\ Cardinality(pending) = 0 /\
      Cardinality(counted) = 1)
=============================================================================
