-------------------------- MODULE ResourceObservation --------------------------
(*
Model of the resource observation / deletion lifecycle across sweeps.

Each sweep is one atomic "drain" step: scope outcomes and observations are
chosen nondeterministically (the work phase), then the drain computes the
miss/retirement/deletion phases that the Rust code runs once no work is
pending. See README.md for the source mapping and the simplifications.
*)
EXTENDS Naturals, FiniteSets, TLC

CONSTANT MaxSweeps

\* Guarded = FALSE: code as written. TRUE: hypothetical fix in which rows observed
\* in the current sweep are survivors and are never forced to missing_complete=2.
CONSTANT Guarded

R  == {"r1", "r2"}                       \* resources (r1 is the parent of scope s1)
S  == {"s1", "s2"}                       \* scope keys (resource_scopes.scope_key)
Pairs == R \X S                          \* resource_scopes rows (candidate)
Outcomes == {"complete", "partial", "failed", "unworked"}

\* Scope parent: members of s1 are children of r1 (page.lease.scope().parent()).
\* resource_parents rows are written with parent = ParentS[scope], child = member.
ParentS == [s \in S |-> IF s = "s1" THEN "r1" ELSE "none"]
LinkPairs == {p \in Pairs : ParentS[p[2]] /= "none" /\ p[1] /= ParentS[p[2]]}
\* A parent resource is never a member of its own child scope.
Members == Pairs \ {<<"r1", "s1">>}

\* One unresolved_refs row: r2 references r1.
RefFrom == "r2"
RefTo   == "r1"

VARIABLES
    res,        \* res[r]: inventory.resources row exists
    rowP,       \* rowP[<<r,s>>]: inventory.resource_scopes row exists
    miss,       \* miss[<<r,s>>]: resource_scopes.missing_complete (0..2)
    link,       \* link[<<c,s>>]: inventory.resource_parents row (child c, scope s)
    refRes,     \* unresolved_refs.resolution, or "none" when the ref row is absent
    outcome,    \* outcome[s]: scope outcome of the latest sweep ("unworked" = no work item)
    obs,        \* ghost: rows observed in the latest sweep
    dels,       \* ghost: resources deleted by the latest sweep
    blocked,    \* ghost: resources deleted while a live row sat in a non-complete scope
    done,       \* sweeps.completed of the latest sweep
    sweep       \* number of drains run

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

\* One complete sweep. o: scope outcomes; pre: work_queue.authority_complete
\* per scope (prefix flag); ob: resource_scopes rows observed (only in worked
\* scopes). Parent links written by the observations are addL = ob \cap LinkPairs:
\* every observed member of a parented scope gets its link (resources.rs:17,
\* resource_write.rs:156-158), so no observed child is left unlinked.
Drain(o, pre, ob) ==
    LET W == {s \in S : o[s] /= "unworked"}
        obsRes == {p[1] : p \in ob}
        addL == ob \cap LinkPairs
        \* observation upsert (resource_write.rs:73-80,122-129; resources.rs:17)
        resU == [r \in R |-> res[r] \/ r \in obsRes]
        rowU == [p \in Pairs |-> rowP[p] \/ p \in ob]
        missU == [p \in Pairs |-> IF p \in ob THEN 0 ELSE miss[p]]
        linkU == [p \in Pairs |-> link[p] \/ p \in addL]
        auth == [s \in S |-> o[s] = "complete" /\ pre[s]]
        \* MISSES (completion/authorities.rs:15): complete AND prefix authority,
        \* only rows not observed this sweep. completed_sweep is set on every match.
        completed == {p \in Pairs : rowU[p] /\ p[2] \in W /\ auth[p[2]] /\ p \notin ob}
        missover == [p \in Pairs |->
                        IF p \in completed
                        THEN (IF missU[p] < 2 THEN missU[p] + 1 ELSE 2)
                        ELSE missU[p]]
        \* deletion::stage ROOTS (deletion.rs:12): no row with missing_complete<2
        RootsP == {r \in R : resU[r] /\ \A s \in S : rowU[<<r, s>>] => missover[<<r, s>>] = 2}
        \* TREE (deletion.rs:19): candidates = roots + children linked to a candidate parent
        Cand == RootsP \cup {c \in R : \E s \in S : linkU[<<c, s>>] /\ ParentS[s] \in RootsP}
        \* survivors (deletion.rs:18): live row, and no link to a candidate parent
        Base == {c \in Cand : \E s \in S :
                    rowU[<<c, s>>] /\ missover[<<c, s>>] < 2
                    /\ (~linkU[<<c, s>>] \/ ParentS[s] \notin Cand \/ (Guarded /\ <<c, s>> \in ob))}
        Surv == Base \cup {c \in Cand : \E s \in S :
                    linkU[<<c, s>>] /\ ParentS[s] \in Base
                    /\ rowU[<<c, s>>] /\ missover[<<c, s>>] < 2}
        D == Cand \ Surv                               \* retire keys
        \* SOURCES (deletion.rs:22-23): first arm = missing>=2 completed this sweep
        \* (SQL also joins resource_facets on source_key; the join is not modeled,
        \* see README); second arm = children of retired parents, regardless of their
        \* own state (the SQL has no facet join and no observed/authority check).
        SRC1 == {p \in completed : missover[p] >= 2 /\ p[1] \notin D}
        SRC2 == {p \in LinkPairs : linkU[p] /\ ParentS[p[2]] \in D /\ p[1] \notin D /\ rowU[p]
                                   /\ ~(Guarded /\ p \in ob)
                                   /\ (~Guarded \/ o[p[2]] = "complete")}
        SRC  == SRC1 \cup SRC2
        \* deletion.rs:65: greatest(missing_complete, 2) on every source row, no observed check
        missF == [p \in Pairs |->
                    IF p \in SRC /\ rowU[p] /\ missover[p] < 2 THEN 2 ELSE missover[p]]
        \* facets.rs:16-18: parent links whose child scope is a source are removed
        \* (facets.rs:19-20 also deletes the facet rows; facets are not modeled)
        linkR == [p \in Pairs |-> linkU[p] /\ p \notin SRC]
        \* resource deletion cascades to scope rows and parent links (shared.rs FKs)
        resF == [r \in R |-> resU[r] /\ r \notin D]
        rowF == [p \in Pairs |-> rowU[p] /\ resF[p[1]]]
        linkF == [p \in Pairs |->
                    linkR[p] /\ resF[p[1]]
                    /\ (IF ParentS[p[2]] = "none" THEN TRUE ELSE resF[ParentS[p[2]]])]
        missFinal == [p \in Pairs |-> IF rowF[p] THEN missF[p] ELSE 0]
        \* reference reconciliation runs for changed keys (observed or deleted)
        \* projection.rs STAGE includes the source keys (deleted=false) as well
        changed == obsRes \cup D \cup {p[1] : p \in SRC}
        refNew ==
            IF ~resF[RefFrom] THEN "none"
            ELSE IF RefFrom \in changed \/ RefTo \in changed
                 THEN (IF resF[RefTo] THEN "resolved" ELSE "unresolved")
                 ELSE refRes
        \* safety ghost: a deleted resource that still had a live row in a non-complete scope
        blockedNew == {r \in D : \E s \in S :
                          rowU[<<r, s>>] /\ o[s] /= "complete" /\ missover[<<r, s>>] < 2}
        doneNew == \A s \in S : o[s] /= "unworked" => o[s] = "complete"
    IN  /\ sweep < MaxSweeps
        /\ \A p \in ob : o[p[2]] /= "unworked"
        \* FK resource_parents.parent -> resources: a link to an absent parent fails
        \* the commit, so the drain is not enabled (no transition).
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
    \/ /\ sweep = MaxSweeps          \* terminal stutter (bounded horizon)
       /\ UNCHANGED vars

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
(* Invariants *)

\* Referential integrity of the model itself (FKs and cascades).
FKIntegrity ==
    /\ \A p \in Pairs : rowP[p] => res[p[1]]
    /\ \A p \in LinkPairs : link[p] => rowP[p] /\ res[ParentS[p[2]]]
    /\ \A p \in Pairs : (link[p] /\ p \notin LinkPairs) => FALSE

\* unresolved_refs: row exists iff source present; resolved iff target present.
RefConsistent ==
    /\ (refRes = "none") <=> ~res[RefFrom]
    /\ (refRes \in {"resolved", "unresolved"}) => ((refRes = "resolved") <=> res[RefTo])

\* sweeps.completed is only set when every worked scope completed (success.rs:4).
\* NOTE: tautological in this model. done' is defined by the same formula
\* (doneNew), so this only re-checks the transcription of MARK, not a behaviour.
DoneSound == done => \A s \in S : outcome[s] \in {"complete", "unworked"}

\* Safety 1: no resource is deleted while one of its live rows sits in a scope
\* whose outcome this sweep was not complete (partial, failed or unworked).
NoDeleteWithLiveIncompleteScope == blocked = {}

\* Safety 2: a resource observed in the latest sweep is never deleted by it.
ObservedNotDeleted == \A r \in dels : \A s \in S : <<r, s>> \notin obs

\* Safety 3: a row observed in the latest sweep keeps missing_complete = 0.
ObservedKeepsZeroMissing == \A p \in obs : rowP[p] => miss[p] = 0

\* Action property: missing_complete only grows in a sweep whose scope is complete.
MissOnlyOnComplete ==
    [][\A p \in Pairs : (rowP[p] /\ miss'[p] > miss[p]) => outcome'[p[2]] = "complete"]_vars

\* Sanity: deletion is reachable (expected to be VIOLATED by ReachDeletion.cfg).
NoDeletion == dels = {}

=============================================================================
