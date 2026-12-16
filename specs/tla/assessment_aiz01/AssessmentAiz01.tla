---- MODULE AssessmentAiz01 ----
EXTENDS Naturals, FiniteSets


VARIABLES phase, bMode, hMode, bSeed, hSeed, bScope, hScope,
          bKind, hKind, bSvc, hSvc, bCnt, hCnt, bRes, hRes,
          removed, added, unproven, kindRes

vars == <<phase, bMode, hMode, bSeed, hSeed, bScope, hScope,
          bKind, hKind, bSvc, hSvc, bCnt, hCnt, bRes, hRes,
          removed, added, unproven, kindRes>>

Accts == {"A", "B"}
Keys == {<<"A", "i-1">>, <<"B", "i-1">>}
KeyAcct(k) == k[1]
Modes == {"full", "sampled"}
Seeds == {1, 2}
ScopeVals == {"complete", "partial", "missing"}
Svcs == {"ec2", "s3", "none"}
Counts == {0, 1, 2}
Phases == {"modes", "base", "head", "delta", "reported", "rejected"}
KindRes == {"none", "unobserved", "unsupported", "limit", "unproven", "changed", "unchanged"}

KindVals == {"undeclared", "absent", "present", "unsupported", "truncated"}

Fits(kind, cnt, res) ==
    IF kind \in {"present", "truncated"} THEN Cardinality(res) = cnt ELSE res = {}

Eff(kind, cnt) == IF kind = "present" THEN cnt ELSE 0

Known(kind) == kind \in {"absent", "present"}

Mapped == bSvc = hSvc /\ bSvc /= "none"

Present(a) == bScope[a] /= "missing" \/ hScope[a] /= "missing"

GroupProven(a) == bScope[a] = "complete" /\ hScope[a] = "complete"

ServicesProven ==
    (\E a \in Accts : Present(a))
        /\ \A a \in Accts : Present(a) => GroupProven(a)

Comparable(k) ==
    /\ Mapped
    /\ GroupProven(KeyAcct(k))
    /\ Known(bKind) /\ Known(hKind)

UnprovenIds == {k \in bRes \cup hRes : ~Comparable(k)}

KindProven == Mapped /\ ServicesProven /\ UnprovenIds = {}

Init ==
    /\ phase = "modes"
    /\ bMode \in Modes /\ hMode \in Modes
    /\ bSeed \in Seeds /\ hSeed \in Seeds
    /\ bScope \in [Accts -> ScopeVals] /\ hScope \in [Accts -> ScopeVals]
    /\ bKind \in KindVals /\ hKind \in KindVals
    /\ bSvc \in Svcs /\ hSvc \in Svcs
    /\ (bKind = "undeclared") => (bSvc = "none")
    /\ (hKind = "undeclared") => (hSvc = "none")
    /\ bCnt \in Counts /\ hCnt \in Counts
    /\ bRes \in SUBSET Keys /\ hRes \in SUBSET Keys
    /\ removed = {} /\ added = {} /\ unproven = {}
    /\ kindRes = "none"

CheckModes ==
    /\ phase = "modes"
    /\ phase' = IF bMode = hMode /\ bSeed = hSeed THEN "base" ELSE "rejected"
    /\ UNCHANGED <<bMode, hMode, bSeed, hSeed, bScope, hScope, bKind, hKind,
                   bSvc, hSvc, bCnt, hCnt, bRes, hRes, removed, added, unproven, kindRes>>

CheckBase ==
    /\ phase = "base"
    /\ phase' = IF Fits(bKind, bCnt, bRes) THEN "head" ELSE "rejected"
    /\ UNCHANGED <<bMode, hMode, bSeed, hSeed, bScope, hScope, bKind, hKind,
                   bSvc, hSvc, bCnt, hCnt, bRes, hRes, removed, added, unproven, kindRes>>

CheckHead ==
    /\ phase = "head"
    /\ phase' = IF Fits(hKind, hCnt, hRes) THEN "delta" ELSE "rejected"
    /\ UNCHANGED <<bMode, hMode, bSeed, hSeed, bScope, hScope, bKind, hKind,
                   bSvc, hSvc, bCnt, hCnt, bRes, hRes, removed, added, unproven, kindRes>>

Delta ==
    /\ phase = "delta"
    /\ phase' = "reported"
    /\ removed' = {k \in bRes \ hRes : Comparable(k)}
    /\ added' = {k \in hRes \ bRes : Comparable(k)}
    /\ unproven' = UnprovenIds
    /\ kindRes' =
        IF bKind = "undeclared" /\ hKind = "undeclared" THEN "none"
        ELSE IF (bKind = "undeclared") \/ (hKind = "undeclared") THEN "unobserved"
        ELSE IF (bKind = "unsupported") \/ (hKind = "unsupported") THEN "unsupported"
        ELSE IF (bKind = "truncated") \/ (hKind = "truncated") THEN "limit"
        ELSE IF ~KindProven THEN "unproven"
        ELSE IF Eff(bKind, bCnt) = Eff(hKind, hCnt) THEN "unchanged"
        ELSE "changed"
    /\ UNCHANGED <<bMode, hMode, bSeed, hSeed, bScope, hScope, bKind, hKind,
                   bSvc, hSvc, bCnt, hCnt, bRes, hRes>>

Terminal ==
    /\ phase \in {"reported", "rejected"}
    /\ UNCHANGED vars

Next == CheckModes \/ CheckBase \/ CheckHead \/ Delta \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ bMode \in Modes /\ hMode \in Modes
    /\ bSeed \in Seeds /\ hSeed \in Seeds
    /\ bKind \in KindVals /\ hKind \in KindVals
    /\ bSvc \in Svcs /\ hSvc \in Svcs
    /\ bCnt \in Counts /\ hCnt \in Counts
    /\ kindRes \in KindRes
    /\ removed \subseteq Keys /\ added \subseteq Keys /\ unproven \subseteq Keys

ModesCheckedFirst ==
    phase \in {"base", "head", "delta", "reported"} => bMode = hMode /\ bSeed = hSeed

RejectedOnlyOnMismatch ==
    phase = "rejected" =>
        \/ bMode /= hMode \/ bSeed /= hSeed
        \/ ~Fits(bKind, bCnt, bRes) \/ ~Fits(hKind, hCnt, hRes)

CountsFitDeclared ==
    phase \in {"delta", "reported"} => Fits(bKind, bCnt, bRes) /\ Fits(hKind, hCnt, hRes)

UnobservedIsNotAbsence ==
    (phase = "reported" /\ ((bKind = "undeclared") /= (hKind = "undeclared")))
        => kindRes = "unobserved"

UnsupportedOutranksLimit ==
    (phase = "reported" /\ bKind /= "undeclared" /\ hKind /= "undeclared"
        /\ ((bKind = "unsupported") \/ (hKind = "unsupported")))
        => kindRes = "unsupported"

LimitIsNotACount ==
    (phase = "reported" /\ bKind /= "undeclared" /\ hKind /= "undeclared"
        /\ bKind /= "unsupported" /\ hKind /= "unsupported"
        /\ ((bKind = "truncated") \/ (hKind = "truncated")))
        => kindRes = "limit"

ComparedKindRequiresProof ==
    (phase = "reported" /\ kindRes \in {"changed", "unchanged"})
        => Mapped /\ ServicesProven /\ unproven = {}

NoIdentityWithoutProof ==
    phase = "reported" =>
        /\ removed \cap unproven = {}
        /\ added \cap unproven = {}
        /\ \A k \in removed : Comparable(k)
        /\ \A k \in added : Comparable(k)
        /\ removed \subseteq (bRes \ hRes)
        /\ added \subseteq (hRes \ bRes)

EveryIdentityAccountedFor ==
    phase = "reported" =>
        \A k \in bRes \cup hRes :
            \/ k \in unproven
            \/ k \in removed
            \/ k \in added
            \/ (k \in bRes /\ k \in hRes /\ Comparable(k))

DisagreeingMappingNeverCompared ==
    (phase = "reported" /\ bSvc /= hSvc)
        => removed = {} /\ added = {} /\ unproven = bRes \cup hRes


NotReachedHappy ==
    ~(phase = "reported" /\ kindRes = "unchanged"
        /\ removed = {<<"A", "i-1">>} /\ added = {<<"B", "i-1">>}
        /\ unproven = {})

NotReachedFailure ==
    ~(phase = "rejected" /\ bMode = hMode /\ bSeed = hSeed)

NotReachedEdge ==
    ~(phase = "reported" /\ kindRes = "unproven" /\ unproven # {}
        /\ bKind = "present" /\ hKind = "present" /\ bCnt = hCnt
        /\ "partial" \in {bScope["A"], hScope["A"], bScope["B"], hScope["B"]})
====
