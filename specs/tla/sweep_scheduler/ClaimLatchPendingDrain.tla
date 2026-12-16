---- MODULE ClaimLatchPendingDrain ----
(* One pending final-drain race at an unchanged generation. Capacity, may_claim,
   and the ordinary follow-up store response are fixture assumptions.
   Spent is the #406 trace; never armed is a companion modeled scenario. *)
EXTENDS Naturals
CONSTANTS KeepLatchOnFinalDrain, RearmAfterDrain
VARIABLES pc, pages, forceAtEntry, spent, available
vars == <<pc,pages,forceAtEntry,spent,available>>
CanForce == (forceAtEntry /\ ~spent) \/ (pc = "AfterEmpty" /\ RearmAfterDrain)
Init ==
    /\ pc = "Decide"
    /\ pages \in 0..1
    /\ forceAtEntry = (pages = 0)
    /\ spent = FALSE
    /\ available = TRUE
FirstClaim ==
    /\ pc = "Decide" /\ pages = 0 /\ CanForce
    /\ pc' = "Decide" /\ pages' = 1 /\ spent' = TRUE
    /\ UNCHANGED <<forceAtEntry,available>>
IssueEmpty ==
    /\ pc = "Decide" /\ pages = 1 /\ available
    /\ pc' = "Pending"
    /\ UNCHANGED <<pages,forceAtEntry,spent,available>>
DrainUnproductive ==
    /\ pc = "Pending" /\ pages = 1
    /\ pc' = "Pending" /\ pages' = 0
    /\ UNCHANGED <<forceAtEntry,spent,available>>
EmptyReturns ==
    /\ pc = "Pending" /\ pages = 0
    /\ pc' = "AfterEmpty"
    /\ UNCHANGED spent
    /\ available' = ~KeepLatchOnFinalDrain
    /\ UNCHANGED <<pages,forceAtEntry>>
FollowUp ==
    /\ pc = "AfterEmpty" /\ (available \/ CanForce)
    /\ pc' = IF CanForce THEN "ForcedAgain" ELSE "Ordinary"
    /\ UNCHANGED <<pages,forceAtEntry,spent,available>>
Exits ==
    /\ pc = "AfterEmpty" /\ ~available /\ ~CanForce /\ pages = 0
    /\ pc' = "PrematureExit"
    /\ UNCHANGED <<pages,forceAtEntry,spent,available>>
Done == pc \in {"Ordinary", "ForcedAgain", "PrematureExit"} /\ UNCHANGED vars
Next == FirstClaim \/ IssueEmpty \/ DrainUnproductive \/ EmptyReturns \/ FollowUp \/ Exits \/ Done
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ pc \in {"Decide", "Pending", "AfterEmpty", "ForcedAgain", "Ordinary", "PrematureExit"}
    /\ pages \in 0..1
    /\ forceAtEntry \in BOOLEAN
    /\ spent \in BOOLEAN
    /\ available \in BOOLEAN
NoPrematureExit == pc # "PrematureExit"
NeverExitSpent == ~(pc = "PrematureExit" /\ forceAtEntry /\ spent)
NeverExitNeverArmed == ~(pc = "PrematureExit" /\ ~forceAtEntry /\ ~spent)
NeverForcesAgain == pc # "ForcedAgain"
NeverOrdinarySpent == ~(forceAtEntry /\ spent /\ pc = "Ordinary")
NeverOrdinaryNeverArmed == ~(~forceAtEntry /\ ~spent /\ pc = "Ordinary")
====
