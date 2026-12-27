-------------------------- MODULE ResourceObservation --------------------------
EXTENDS Naturals, FiniteSets, TLC

CONSTANT MaxSweeps

CONSTANT Guarded

R  == {"r1", "r2"}
S  == {"s1", "s2"}
Pairs == R \X S
Outcomes == {"complete", "partial", "failed", "unworked"}

ParentS == [s \in S |-> IF s = "s1" THEN "r1" ELSE "none"]
LinkPairs == {p \in Pairs : ParentS[p[2]] /= "none" /\ p[1] /= ParentS[p[2]]}
Members == Pairs \ {<<"r1", "s1">>}

RefFrom == "r2"
RefTo   == "r1"

VARIABLES
    res,
    rowP,
    miss,
    link,
    refRes,
    outcome,
    obs,
    dels,
    blocked,
    done,
    sweep

vars == <<res, rowP, miss, link, refRes, outcome, obs, dels, blocked, done, sweep>>

TypeOK ==
    /\ res     \in [R -> BOOLEAN]
    /\ rowP    \in [Pairs -> BOOLEAN]
    /\ miss    \in [Pairs -> 0..2]
    /\ link    \in [Pairs -> BOOLEAN]
    /\ refRes  \in {"none", "unresolved", "resolved"}
    /\ outcome \in [S -> Outcomes]
    /\ obs     \subseteq Pairs
    /\ dels    \subseteq R
    /\ blocked \subseteq R
    /\ done    \in BOOLEAN
    /\ sweep   \in 0..MaxSweeps

Init ==
    /\ res     = [r \in R |-> FALSE]
    /\ rowP    = [p \in Pairs |-> FALSE]
    /\ miss    = [p \in Pairs |-> 0]
    /\ link    = [p \in Pairs |-> FALSE]
    /\ refRes  = "none"
    /\ outcome = [s \in S |-> "unworked"]
    /\ obs     = {}
    /\ dels    = {}
    /\ blocked = {}
    /\ done    = FALSE
    /\ sweep   = 0

Drain(o, pre, ob) ==
    LET W == {s \in S : o[s] /= "unworked"}
        obsRes == {p[1] : p \in ob}
        addL == ob \cap LinkPairs
        resU == [r \in R |-> res[r] \/ r \in obsRes]
        rowU == [p \in Pairs |-> rowP[p] \/ p \in ob]
        missU == [p \in Pairs |-> IF p \in ob THEN 0 ELSE miss[p]]
        linkU == [p \in Pairs |-> link[p] \/ p \in addL]
        auth == [s \in S |-> o[s] = "complete" /\ pre[s]]
        completed == {p \in Pairs : rowU[p] /\ p[2] \in W /\ auth[p[2]] /\ p \notin ob}
        missover == [p \in Pairs |->
                        IF p \in completed
                        THEN (IF missU[p] < 2 THEN missU[p] + 1 ELSE 2)
                        ELSE missU[p]]
        RootsP == {r \in R : resU[r] /\ \A s \in S : rowU[<<r, s>>] => missover[<<r, s>>] = 2}
        Cand == RootsP \cup {c \in R : \E s \in S : linkU[<<c, s>>] /\ ParentS[s] \in RootsP}
        Base == {c \in Cand : \E s \in S :
                    rowU[<<c, s>>] /\ missover[<<c, s>>] < 2
                    /\ (~linkU[<<c, s>>] \/ ParentS[s] \notin Cand \/ (Guarded /\ (<<c, s>> \in ob \/ ~auth[s])))}
        Surv == Base \cup {c \in Cand : \E s \in S :
                    linkU[<<c, s>>] /\ ParentS[s] \in Base
                    /\ rowU[<<c, s>>] /\ missover[<<c, s>>] < 2}
        D == Cand \ Surv
        SRC1 == {p \in completed : missover[p] >= 2 /\ p[1] \notin D}
        SRC2 == {p \in LinkPairs : linkU[p] /\ ParentS[p[2]] \in D /\ p[1] \notin D /\ rowU[p]
                                   /\ ~(Guarded /\ p \in ob)
                                   /\ (~Guarded \/ auth[p[2]])}
        SRC  == SRC1 \cup SRC2
        missF == [p \in Pairs |->
                    IF p \in SRC /\ rowU[p] /\ missover[p] < 2 THEN 2 ELSE missover[p]]
        linkR == [p \in Pairs |-> linkU[p] /\ p \notin SRC]
        resF == [r \in R |-> resU[r] /\ r \notin D]
        rowF == [p \in Pairs |-> rowU[p] /\ resF[p[1]]]
        linkF == [p \in Pairs |->
                    linkR[p] /\ resF[p[1]]
                    /\ (IF ParentS[p[2]] = "none" THEN TRUE ELSE resF[ParentS[p[2]]])]
        missFinal == [p \in Pairs |-> IF rowF[p] THEN missF[p] ELSE 0]
        changed == obsRes \cup D \cup {p[1] : p \in SRC}
        refNew ==
            IF ~resF[RefFrom] THEN "none"
            ELSE IF RefFrom \in changed \/ RefTo \in changed
                 THEN (IF resF[RefTo] THEN "resolved" ELSE "unresolved")
                 ELSE refRes
        blockedNew == {r \in D : \E s \in S :
                          rowU[<<r, s>>] /\ ~(o[s] = "complete" /\ pre[s]) /\ missover[<<r, s>>] < 2}
        doneNew == \A s \in S : o[s] /= "unworked" => o[s] = "complete"
    IN  /\ sweep < MaxSweeps
        /\ \A p \in ob : o[p[2]] /= "unworked"
        /\ \A p \in addL : resU[ParentS[p[2]]]
        /\ res'     = resF
        /\ rowP'    = rowF
        /\ miss'    = missFinal
        /\ link'    = linkF
        /\ refRes'  = refNew
        /\ outcome' = o
        /\ obs'     = ob
        /\ dels'    = D
        /\ blocked' = blockedNew
        /\ done'    = doneNew
        /\ sweep'   = sweep + 1

Next ==
    \/ \E o \in [S -> Outcomes], pre \in [S -> BOOLEAN], ob \in SUBSET Members :
           Drain(o, pre, ob)
    \/ /\ sweep = MaxSweeps
       /\ UNCHANGED vars

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------

FKIntegrity ==
    /\ \A p \in Pairs : rowP[p] => res[p[1]]
    /\ \A p \in LinkPairs : link[p] => rowP[p] /\ res[ParentS[p[2]]]
    /\ \A p \in Pairs : (link[p] /\ p \notin LinkPairs) => FALSE

RefConsistent ==
    /\ (refRes = "none") <=> ~res[RefFrom]
    /\ (refRes \in {"resolved", "unresolved"}) => ((refRes = "resolved") <=> res[RefTo])

DoneSound == done => \A s \in S : outcome[s] \in {"complete", "unworked"}

NoDeleteWithLiveIncompleteScope == blocked = {}

ObservedNotDeleted == \A r \in dels : \A s \in S : <<r, s>> \notin obs

ObservedKeepsZeroMissing == \A p \in obs : rowP[p] => miss[p] = 0

MissOnlyOnComplete ==
    [][\A p \in Pairs : (rowP[p] /\ miss'[p] > miss[p]) => outcome'[p[2]] = "complete"]_vars

NoDeletion == dels = {}

=============================================================================
