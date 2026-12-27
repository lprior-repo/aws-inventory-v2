---- MODULE StandaloneDeadlines ----
EXTENDS Naturals

CONSTANTS SkipExtension, ReplaceExplicit
ASSUME /\ SkipExtension \in BOOLEAN /\ ReplaceExplicit \in BOOLEAN

Operation == 30
DefaultSetup == 3
DefaultGrace == 5
Policies == {"default", "off", "short", "long", "downloadOnly"}
Outcomes == {"pending", "connected", "setup", "operation", "stall"}
VARIABLES requested, policy, ticks, outcome
vars == <<requested, policy, ticks, outcome>>

Setup == IF requested = 0 THEN DefaultSetup ELSE requested
ExplicitGrace ==
    CASE policy \in {"off", "downloadOnly"} -> 0
      [] policy = "short" -> 2
      [] policy = "long" -> 25
      [] OTHER -> DefaultGrace
Grace ==
    IF /\ requested > DefaultGrace
       /\ (policy = "default" \/ ReplaceExplicit)
       /\ ~SkipExtension
    THEN requested
    ELSE ExplicitGrace

Init ==
    /\ requested \in {0, 1, 3, 5, 6, 10, 30}
    /\ policy \in Policies
    /\ ticks = 0 /\ outcome = "pending"

Tick ==
    /\ ticks < Setup /\ ticks < Operation
    /\ Grace = 0 \/ ticks < Grace
    /\ ticks' = ticks + 1
    /\ UNCHANGED outcome

End(result) == /\ outcome' = result /\ UNCHANGED ticks
Next ==
    /\ UNCHANGED <<requested, policy>>
    /\ IF outcome = "pending"
       THEN \/ Tick
            \/ End("connected")
            \/ ticks = Setup /\ End("setup")
            \/ ticks = Operation /\ End("operation")
            \/ Grace > 0 /\ ticks = Grace /\ End("stall")
       ELSE UNCHANGED <<outcome, ticks>>

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
TypeOK == /\ ticks \in 0..Operation /\ outcome \in Outcomes
          /\ requested \in 0..Operation /\ policy \in Policies
NoEarlyDefaultStall == policy = "default" /\ outcome = "stall" => ticks >= Setup
PreservePolicy == policy # "default" => Grace = ExplicitGrace
PreserveShortDefault == policy = "default" /\ Setup <= DefaultGrace => Grace = DefaultGrace
BoundedSetup == ticks <= Setup /\ ticks <= Operation
Resolved == <>(outcome # "pending")
====
