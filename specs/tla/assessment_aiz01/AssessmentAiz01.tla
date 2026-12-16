---- MODULE AssessmentAiz01 ----
EXTENDS Naturals, FiniteSets

\* Bounded model of release::z01::delta. Identities are typed (account, id) keys.
\* Keys <<"A","i-1">> and <<"B","i-1">> share a resource id across two accounts.

VARIABLES phase, bMode, hMode, bSeed, hSeed, bScope, hScope,
          bKind, hKind, bOK, hOK, bRes, hRes,
          removed, added, unproven, kindRes

vars == <<phase, bMode, hMode, bSeed, hSeed, bScope, hScope,
          bKind, hKind, bOK, hOK, bRes, hRes,
          removed, added, unproven, kindRes>>

Accts == {"A", "B"}
Keys == {<<"A", "i-1">>, <<"B", "i-1">>}
KeyAcct(k) == k[1]
Modes == {"full", "sampled"}
Seeds == {1, 2}
ScopeVals == {"complete", "partial"}
Kinds == {"absent", "present", "unsupported", "truncated"}
Phases == {"modes", "base", "head", "delta", "reported", "rejected"}
KindRes == {"none", "changed", "unchanged", "unproven", "unsupported", "limit"}

\* Only Absent and Present expose a count that identities can be compared under.
Known(kind) == kind \in {"absent", "present"}

\* Absent and Unsupported declare zero resources; Unsupported never yields a count.
Fits(kind, res, ok) == ok /\ (kind \in {"absent", "unsupported"} => res = {})

\* An identity is decidable only when its account scope is Complete on both
\* sides and its kind is known on both sides.
Comparable(k) ==
    /\ bScope[KeyAcct(k)] = "complete"
    /\ hScope[KeyAcct(k)] = "complete"
    /\ Known(bKind) /\ Known(hKind)

Init ==
    /\ phase = "modes"
    /\ bMode \in Modes /\ hMode \in Modes
    /\ bSeed \in Seeds /\ hSeed \in Seeds
    /\ bScope \in [Accts -> ScopeVals] /\ hScope \in [Accts -> ScopeVals]
    /\ bKind \in Kinds /\ hKind \in Kinds
    /\ bOK \in BOOLEAN /\ hOK \in BOOLEAN
    /\ bRes \in SUBSET Keys /\ hRes \in SUBSET Keys
    /\ removed = {} /\ added = {} /\ unproven = {}
    /\ kindRes = "none"

CheckModes ==
    /\ phase = "modes"
    /\ phase' = IF bMode = hMode /\ bSeed = hSeed THEN "base" ELSE "rejected"
    /\ UNCHANGED <<bMode, hMode, bSeed, hSeed, bScope, hScope, bKind, hKind,
                   bOK, hOK, bRes, hRes, removed, added, unproven, kindRes>>

CheckBase ==
    /\ phase = "base"
    /\ phase' = IF Fits(bKind, bRes, bOK) THEN "head" ELSE "rejected"
    /\ UNCHANGED <<bMode, hMode, bSeed, hSeed, bScope, hScope, bKind, hKind,
                   bOK, hOK, bRes, hRes, removed, added, unproven, kindRes>>

CheckHead ==
    /\ phase = "head"
    /\ phase' = IF Fits(hKind, hRes, hOK) THEN "delta" ELSE "rejected"
    /\ UNCHANGED <<bMode, hMode, bSeed, hSeed, bScope, hScope, bKind, hKind,
                   bOK, hOK, bRes, hRes, removed, added, unproven, kindRes>>

Delta ==
    /\ phase = "delta"
    /\ phase' = "reported"
    /\ removed' = {k \in bRes : k \notin hRes /\ Comparable(k)}
    /\ added' = {k \in hRes : k \notin bRes /\ Comparable(k)}
    /\ unproven' = {k \in bRes \cup hRes : ~Comparable(k)}
    /\ kindRes' =
        IF bKind = "unsupported" \/ hKind = "unsupported" THEN "unsupported"
        ELSE IF bKind = "truncated" \/ hKind = "truncated" THEN "limit"
        ELSE IF {k \in bRes \cup hRes : ~Comparable(k)} # {} THEN "unproven"
        ELSE IF Cardinality(bRes) = Cardinality(hRes) THEN "unchanged"
        ELSE "changed"
    /\ UNCHANGED <<bMode, hMode, bSeed, hSeed, bScope, hScope, bKind, hKind,
                   bOK, hOK, bRes, hRes>>

Terminal ==
    /\ phase \in {"reported", "rejected"}
    /\ UNCHANGED vars

Next == CheckModes \/ CheckBase \/ CheckHead \/ Delta \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ bMode \in Modes /\ hMode \in Modes
    /\ bSeed \in Seeds /\ hSeed \in Seeds
    /\ bKind \in Kinds /\ hKind \in Kinds
    /\ kindRes \in KindRes
    /\ removed \subseteq Keys /\ added \subseteq Keys /\ unproven \subseteq Keys

ModesCheckedFirst ==
    phase \in {"base", "head", "delta", "reported"} => bMode = hMode /\ bSeed = hSeed

CountsFitDeclared ==
    phase \in {"delta", "reported"} => Fits(bKind, bRes, bOK) /\ Fits(hKind, hRes, hOK)

UnsupportedIsNotChanged ==
    (phase = "reported" /\ (bKind = "unsupported" \/ hKind = "unsupported"))
        => kindRes = "unsupported"

\* Equal counts never certify an unchanged kind while any identity is unproven.
UnchangedRequiresProof ==
    (phase = "reported" /\ kindRes = "unchanged") => unproven = {}

LimitIsNotACount ==
    (phase = "reported" /\ (bKind = "truncated" \/ hKind = "truncated")
        /\ bKind # "unsupported" /\ hKind # "unsupported")
        => kindRes = "limit"

NoIdentityWithoutProof ==
    phase = "reported" =>
        /\ removed \cap unproven = {}
        /\ added \cap unproven = {}
        /\ \A k \in removed : Comparable(k)
        /\ \A k \in added : Comparable(k)

EveryIdentityAccountedFor ==
    phase = "reported" =>
        \A k \in bRes \cup hRes :
            \/ k \in unproven
            \/ k \in removed
            \/ k \in added
            \/ (k \in bRes /\ k \in hRes /\ Comparable(k))

\* Witnesses: each NotReached invariant is violated exactly when its
\* scenario is reachable. Run with the matching expect-violation config.

\* Happy: same id in two accounts, equal counts, fully proven. Reported as one
\* removal and one addition, not as an unchanged identity.
NotReachedHappy ==
    ~(phase = "reported" /\ kindRes = "unchanged"
        /\ removed = {<<"A", "i-1">>} /\ added = {<<"B", "i-1">>}
        /\ unproven = {})

\* Failure: a count that does not fit its declared presence is rejected rather
\* than compared, with modes and seeds equal.
NotReachedFailure ==
    ~(phase = "rejected" /\ bMode = hMode /\ bSeed = hSeed)

\* Edge: equal counts under a partial scope are unproven, never unchanged.
NotReachedEdge ==
    ~(phase = "reported" /\ kindRes = "unproven" /\ unproven # {}
        /\ "partial" \in {bScope["A"], hScope["A"], bScope["B"], hScope["B"]})
====
