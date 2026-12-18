---- MODULE GcpAssetPages ----
EXTENDS Naturals, FiniteSets, Sequences
CONSTANTS Projects, SelectedProjects, Assets, MaxPages, TokenOne, TokenTwo, AssetOne, AssetTwo, FreshAsset
VARIABLES status, cursor, acceptedPages, seenTokens, visible, errors, trailingDiscards, deniedPages, finalPageAccepted, priorPublished, sawDenied, freshRun
vars == <<status, cursor, acceptedPages, seenTokens, visible, errors, trailingDiscards, deniedPages, finalPageAccepted, priorPublished, sawDenied, freshRun>>
Statuses == {"Unobserved", "Complete", "Partial", "Inaccessible", "Failed"}
AssetAt(i) == IF i = 1 THEN AssetOne ELSE AssetTwo
TokenAt(i) == IF i = 1 THEN TokenOne ELSE TokenTwo
Init ==
    /\ SelectedProjects \subseteq Projects
    /\ status = [p \in Projects |-> "Unobserved"]
    /\ cursor = [p \in Projects |-> 0]
    /\ acceptedPages = [p \in Projects |-> 0]
    /\ seenTokens = [p \in Projects |-> {}]
    /\ visible = [p \in Projects |-> {}]
    /\ errors = {}
    /\ trailingDiscards = [p \in Projects |-> 0]
    /\ deniedPages = [p \in Projects |-> 0]
    /\ finalPageAccepted = [p \in Projects |-> FALSE]
    /\ priorPublished = FALSE
    /\ sawDenied = FALSE
    /\ freshRun = 0
Deny(p) ==
    /\ p \in SelectedProjects
    /\ status[p] \in {"Unobserved", "Partial"}
    /\ status' = [status EXCEPT ![p] = "Inaccessible"]
    /\ visible' = [visible EXCEPT ![p] = {}]
    /\ deniedPages' = [deniedPages EXCEPT ![p] = 1]
    /\ sawDenied' = TRUE
    /\ freshRun' = IF freshRun = 1 THEN 2 ELSE freshRun
    /\ UNCHANGED <<cursor, acceptedPages, seenTokens, errors, trailingDiscards, finalPageAccepted, priorPublished>>
DropDeniedPage(p) ==
    /\ p \in SelectedProjects
    /\ status[p] = "Inaccessible"
    /\ deniedPages[p] < 2
    /\ deniedPages' = [deniedPages EXCEPT ![p] = @ + 1]
    /\ errors' = errors \cup {<<p, "ScopeMismatch">>}
    /\ UNCHANGED <<status, cursor, acceptedPages, seenTokens, visible, trailingDiscards, finalPageAccepted, priorPublished, sawDenied, freshRun>>
Fail(p) ==
    /\ p \in SelectedProjects
    /\ status[p] \in {"Unobserved", "Partial"}
    /\ status' = [status EXCEPT ![p] = "Failed"]
    /\ errors' = errors \cup {<<p, "TransportFailure">>}
    /\ UNCHANGED <<cursor, acceptedPages, seenTokens, visible, trailingDiscards, deniedPages, finalPageAccepted, priorPublished, sawDenied, freshRun>>
AcceptPage(p) ==
    /\ p \in SelectedProjects
    /\ status[p] \in {"Unobserved", "Partial"}
    /\ acceptedPages[p] < MaxPages
    /\ cursor[p] < 2
    /\ cursor' = [cursor EXCEPT ![p] = @ + 1]
    /\ acceptedPages' = [acceptedPages EXCEPT ![p] = @ + 1]
    /\ visible' = [visible EXCEPT ![p] = @ \cup {IF freshRun = 1 THEN FreshAsset ELSE AssetAt(cursor[p] + 1)}]
    /\ seenTokens' = [seenTokens EXCEPT ![p] = @ \cup {TokenAt(cursor[p] + 1)}]
    /\ status' = [status EXCEPT ![p] = "Partial"]
    /\ priorPublished' = TRUE
    /\ freshRun' = IF freshRun = 1 THEN 2 ELSE freshRun
    /\ UNCHANGED <<errors, trailingDiscards, deniedPages, finalPageAccepted, sawDenied>>
FinalPage(p) ==
    /\ p \in SelectedProjects
    /\ status[p] \in {"Unobserved", "Partial"}
    /\ acceptedPages[p] < MaxPages
    /\ cursor[p] < 2
    /\ cursor' = [cursor EXCEPT ![p] = @ + 1]
    /\ acceptedPages' = [acceptedPages EXCEPT ![p] = @ + 1]
    /\ visible' = [visible EXCEPT ![p] = @ \cup {IF freshRun = 1 THEN FreshAsset ELSE AssetAt(cursor[p] + 1)}]
    /\ status' = [status EXCEPT ![p] = "Complete"]
    /\ finalPageAccepted' = [finalPageAccepted EXCEPT ![p] = TRUE]
    /\ priorPublished' = TRUE
    /\ freshRun' = IF freshRun = 1 THEN 2 ELSE freshRun
    /\ UNCHANGED <<seenTokens, errors, trailingDiscards, deniedPages, sawDenied>>
DiscardTrailingPage(p) ==
    /\ p \in SelectedProjects
    /\ status[p] = "Complete"
    /\ cursor[p] < 2
    /\ cursor' = [cursor EXCEPT ![p] = @ + 1]
    /\ trailingDiscards' = [trailingDiscards EXCEPT ![p] = @ + 1]
    /\ UNCHANGED <<status, acceptedPages, seenTokens, visible, errors, deniedPages, finalPageAccepted, priorPublished, sawDenied, freshRun>>
RepeatToken(p) ==
    /\ p \in SelectedProjects
    /\ status[p] = "Partial"
    /\ acceptedPages[p] < MaxPages
    /\ seenTokens[p] # {}
    /\ status' = [status EXCEPT ![p] = "Failed"]
    /\ errors' = errors \cup {<<p, "TokenCycle">>}
    /\ UNCHANGED <<cursor, acceptedPages, seenTokens, visible, trailingDiscards, deniedPages, finalPageAccepted, priorPublished, sawDenied, freshRun>>
AllSelectedProjectsTerminal ==
    \A p \in SelectedProjects :
        status[p] \in {"Complete", "Inaccessible", "Failed"}
        \/ (status[p] = "Partial" /\ (acceptedPages[p] >= MaxPages \/ cursor[p] >= 2))
BeginFreshRun ==
    /\ freshRun \in {0, 2}
    /\ priorPublished
    /\ sawDenied
    /\ AllSelectedProjectsTerminal
    /\ status' = [p \in Projects |-> IF p \in SelectedProjects THEN "Unobserved" ELSE "Failed"]
    /\ cursor' = [p \in Projects |-> 0]
    /\ acceptedPages' = [p \in Projects |-> 0]
    /\ seenTokens' = [p \in Projects |-> {}]
    /\ visible' = [p \in Projects |-> {}]
    /\ errors' = {}
    /\ trailingDiscards' = [p \in Projects |-> 0]
    /\ deniedPages' = [p \in Projects |-> 0]
    /\ finalPageAccepted' = [p \in Projects |-> FALSE]
    /\ freshRun' = 1
    /\ UNCHANGED <<priorPublished, sawDenied>>
TerminalStutter == AllSelectedProjectsTerminal /\ UNCHANGED vars
Next == (\E p \in Projects : Deny(p) \/ DropDeniedPage(p) \/ Fail(p) \/ AcceptPage(p) \/ FinalPage(p) \/ RepeatToken(p) \/ DiscardTrailingPage(p)) \/ BeginFreshRun \/ TerminalStutter
TypeOK ==
    /\ SelectedProjects \subseteq Projects
    /\ status \in [Projects -> Statuses]
    /\ cursor \in [Projects -> 0..2]
    /\ acceptedPages \in [Projects -> 0..MaxPages]
    /\ seenTokens \in [Projects -> SUBSET {TokenOne, TokenTwo}]
    /\ visible \in [Projects -> SUBSET Assets]
    /\ errors \subseteq Projects \X {"TransportFailure", "TokenCycle", "ScopeMismatch"}
    /\ trailingDiscards \in [Projects -> Nat]
    /\ deniedPages \in [Projects -> Nat]
    /\ finalPageAccepted \in [Projects -> BOOLEAN]
    /\ priorPublished \in BOOLEAN
    /\ sawDenied \in BOOLEAN
    /\ freshRun \in {0, 1, 2}
DeniedHasNoAssets == \A p \in Projects : status[p] = "Inaccessible" => visible[p] = {}
CompleteHasFinalPage == \A p \in Projects : status[p] = "Complete" => finalPageAccepted[p]
FailedCannotComplete == \A p \in Projects : status[p] = "Failed" => status[p] # "Complete"
PageBound == \A p \in Projects : acceptedPages[p] <= MaxPages
NoUnselectedPublication == \A p \in Projects \ SelectedProjects : visible[p] = {}
FreshRunDoesNotReuseData == freshRun = 1 => visible = [p \in Projects |-> {}]
Spec == Init /\ [][Next]_vars
ReachedHappy == \E p \in SelectedProjects : status[p] = "Complete" /\ AssetOne \in visible[p] /\ AssetTwo \in visible[p]
ReachedFailure == \E p \in SelectedProjects : status[p] = "Failed" /\ (<<p, "TokenCycle">> \in errors \/ <<p, "TransportFailure">> \in errors)
ReachedEdge == \E p \in SelectedProjects : status[p] = "Inaccessible" /\ visible[p] = {}
ReachedLimitComplete == \E p \in SelectedProjects : status[p] = "Complete" /\ acceptedPages[p] = MaxPages /\ visible[p] # {}
ReachedOverflowRecovery == freshRun = 2 /\ \E p \in SelectedProjects : status[p] = "Complete" /\ acceptedPages[p] = MaxPages /\ visible[p] # {}
ReachedTrailingDiscard == \E p \in SelectedProjects : status[p] = "Complete" /\ trailingDiscards[p] = 1
ReachedDeniedPages == \E p \in SelectedProjects : status[p] = "Inaccessible" /\ deniedPages[p] = 2
ReachedFreshRecovery ==
    /\ freshRun = 2
    /\ priorPublished
    /\ \E p \in SelectedProjects :
        status[p] = "Complete"
        /\ acceptedPages[p] > 0
        /\ finalPageAccepted[p]
        /\ FreshAsset \in visible[p]
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedLimitComplete == ~ReachedLimitComplete
NotReachedOverflowRecovery == ~ReachedOverflowRecovery
NotReachedDeniedPages == ~ReachedDeniedPages
NotReachedTrailingDiscard == ~ReachedTrailingDiscard
NotReachedFreshRecovery == ~ReachedFreshRecovery
====
