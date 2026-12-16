---- MODULE ReviewedCatalogJoin ----
\* Refinement slice after initialize_shared has committed the catalog digest.
\* schema.rs populate joins independently committed catalog and kind work.
\* Good means the bytes are within the bound and hash to the expected digest.
\* Bad is a pre-existing conflicting row, not a normal installer write.
\* The successful insert trusts the local registry; conflict checks contents.
\* One installer at a time; ignores SQL pool scheduling and extension internals.
EXTENDS Naturals

CONSTANTS Seed, Mutant
VARIABLES reviewed, kinds, catResult, kindResult, phase, crashed, cut
vars == <<reviewed, kinds, catResult, kindResult, phase, crashed, cut>>

Init ==
    /\ reviewed = Seed
    /\ kinds = FALSE
    /\ catResult = "pending" /\ kindResult = "pending"
    /\ phase = "join"
    /\ crashed = FALSE /\ cut = "none"

Catalog ==
    /\ phase = "join" /\ catResult = "pending"
    /\ reviewed' = IF reviewed = "missing" THEN "good" ELSE reviewed
    /\ catResult' = IF reviewed = "bad" /\ Mutant # "PresenceOnly"
                     THEN "mismatch" ELSE "ok"
    /\ UNCHANGED <<kinds, kindResult, phase, crashed, cut>>

Kinds ==
    /\ phase = "join" /\ kindResult = "pending"
    /\ kinds' = TRUE /\ kindResult' = "ok"
    /\ UNCHANGED <<reviewed, catResult, phase, crashed, cut>>

Join ==
    /\ phase = "join" /\ kindResult = "ok"
    /\ (catResult # "pending" \/ Mutant = "SkipCatalogJoin")
    /\ phase' = IF catResult = "mismatch" THEN "refused" ELSE "extensions"
    /\ UNCHANGED <<reviewed, kinds, catResult, kindResult, crashed, cut>>

Publish ==
    /\ phase = "extensions"
    /\ phase' = "ready"
    /\ UNCHANGED <<reviewed, kinds, catResult, kindResult, crashed, cut>>

Crash ==
    /\ phase \in {"join", "extensions"}
    /\ ~crashed
    /\ crashed' = TRUE
    /\ cut' = IF reviewed = "good" /\ ~kinds THEN "catalog-first"
               ELSE IF reviewed = "missing" /\ kinds THEN "kinds-first"
               ELSE "other"
    /\ phase' = "join"
    /\ catResult' = "pending" /\ kindResult' = "pending"
    /\ UNCHANGED <<reviewed, kinds>>

Next == Catalog \/ Kinds \/ Join \/ Publish \/ Crash
Spec == Init /\ [][Next]_vars

ReadyVerified == phase = "ready" => (reviewed = "good" /\ kinds)
ConflictPreserved == Seed = "bad" => reviewed = "bad"
NoCatalogFirstRestart == ~(cut = "catalog-first" /\ phase = "ready")
NoKindsFirstRestart == ~(cut = "kinds-first" /\ phase = "ready")
NoRefusalAfterKinds == ~(phase = "refused" /\ kinds /\ reviewed = "bad")
====
