---- MODULE FleetTargetCells ----
EXTENDS Naturals, FiniteSets
CONSTANTS Callers, Epochs, Mutant
VARIABLES roleEnv, cached, initializedBy, pc, choice, captured, wrapper, result, usedHit, seenEnv
vars == <<roleEnv, cached, initializedBy, pc, choice, captured, wrapper, result, usedHit, seenEnv>>

Init ==
    /\ roleEnv = 1 /\ cached = 0 /\ initializedBy = 0
    /\ pc = [c \in Callers |-> "Idle"]
    /\ choice = [c \in Callers |-> "Retained"]
    /\ captured = [c \in Callers |-> 0]
    /\ wrapper = [c \in Callers |-> 0]
    /\ result = [c \in Callers |-> 0]
    /\ usedHit = [c \in Callers |-> FALSE]
    /\ seenEnv = [c \in Callers |-> 0]

Input(c,t) ==
    /\ pc[c] = "Idle"
    /\ pc' = [pc EXCEPT ![c] = "Pending"]
    /\ choice' = [choice EXCEPT ![c] = t]
    /\ UNCHANGED <<roleEnv, cached, initializedBy, captured, wrapper, result, usedHit, seenEnv>>

Owners == {c \in Callers : choice[c] = "Retained" /\ pc[c] = "Loading"}

Start(c) ==
    /\ pc[c] = "Pending"
    /\ choice[c] = "Unretained" \/ (cached = 0 /\ Owners = {})
    /\ captured' = [captured EXCEPT ![c] = roleEnv]
    /\ pc' = [pc EXCEPT ![c] = "Loading"]
    /\ UNCHANGED <<roleEnv, cached, initializedBy, choice, wrapper, result, usedHit, seenEnv>>

Failure(c) ==
    /\ pc[c] \in {"Pending","Loading"}
    /\ pc' = [pc EXCEPT ![c] = "Idle"]
    /\ captured' = [captured EXCEPT ![c] = 0]
    /\ UNCHANGED <<roleEnv, cached, initializedBy, choice, wrapper, result, usedHit, seenEnv>>

Success(c) ==
    /\ pc[c] = "Loading"
    /\ cached' = IF choice[c] = "Retained" THEN captured[c] ELSE cached
    /\ initializedBy' = IF choice[c] = "Retained" THEN c ELSE initializedBy
    /\ pc' = [pc EXCEPT ![c] = "Done"]
    /\ wrapper' = [wrapper EXCEPT ![c] = c]
    /\ result' = [result EXCEPT ![c] = captured[c]]
    /\ seenEnv' = [seenEnv EXCEPT ![c] = roleEnv]
    /\ UNCHANGED <<roleEnv, choice, captured, usedHit>>

Hit(c) ==
    /\ pc[c] = "Pending" /\ choice[c] = "Retained" /\ cached # 0
    /\ pc' = [pc EXCEPT ![c] = "Done"]
    /\ wrapper' = [wrapper EXCEPT ![c] = IF Mutant = "CacheWrapper" THEN initializedBy ELSE c]
    /\ result' = [result EXCEPT ![c] = cached]
    /\ usedHit' = [usedHit EXCEPT ![c] = TRUE]
    /\ seenEnv' = [seenEnv EXCEPT ![c] = roleEnv]
    /\ UNCHANGED <<roleEnv, cached, initializedBy, choice, captured>>

Rotate ==
    /\ roleEnv' \in Epochs \ {roleEnv}
    /\ UNCHANGED <<cached, initializedBy, pc, choice, captured, wrapper, result, usedHit, seenEnv>>

Next == Rotate \/ \E c \in Callers :
    (\E t \in {"Retained","Unretained"} : Input(c,t))
    \/ Start(c) \/ Failure(c) \/ Success(c) \/ Hit(c)

Spec == Init /\ [][Next]_vars
SingleRetainedInitializer == Cardinality(Owners) <= 1
CallerWrapper == \A c \in Callers : pc[c] = "Done" => wrapper[c] = c
RetainedBinding == \A c \in Callers : (pc[c] = "Done" /\ choice[c] = "Retained") => result[c] = cached
ObserveNoOldConfig == \A c \in Callers : usedHit[c] => result[c] = seenEnv[c]
====
