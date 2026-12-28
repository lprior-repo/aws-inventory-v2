---------------------------- MODULE QueryLibrary ----------------------------
EXTENDS Integers, FiniteSets, TLC

CONSTANTS
    Accounts, Regions, Subjects,
    RootKeys,
    Bundled,
    BundledRows,
    SelPool,
    DbPool,
    Faults,
    AccountFilters,
    RegionFilters,
    McpBudgets,
    Surfaces,
    Commands,
    MaxRows,
    MaxBytes,
    MaxScopes,
    ScopeBytes,
    MaxOutCli,
    FaultLiveReads,
    FaultTruncate,
    FaultScopeCap,
    FaultFoldIgnoresMissingKey,
    FaultInventScope,
    FaultSkipCoverage,
    FaultAcceptTruncated,
    FaultEmptyBindAsValue,
    FaultResolveFallback,
    FaultBundledNeedsDb,
    FaultListBundledOnly,
    FaultAssumeDetail,
    FaultDropStale,
    WitnessReason

Questions == {"ids", "by_account", "by_region", "by_state", "missing"}
Library == Subjects \X Questions
AllQueries == Bundled \cup Library

ASSUME Bundled \cap Library = {}
ASSUME "bundled" \notin Subjects
ASSUME BundledRows \in [Bundled -> Nat]
ASSUME RootKeys = {"k1", "k2"}
ASSUME MaxRows \in Nat \ {0} /\ MaxBytes \in Nat \ {0} /\ MaxOutCli \in Nat \ {0}
ASSUME MaxScopes \in Nat \ {0} /\ ScopeBytes \in Nat
ASSUME McpBudgets \subseteq 1..MaxOutCli

VARIABLES
    cmd, surface, sel, useDb, acctF, regF, fault, budget,
    db,
    snap,
    opened,
    phase, reason,
    scopeRows,
    capScopes,
    capRes,
    cursor,
    bytes,
    allScopes,
    capDet,
    out

vars == <<cmd, surface, sel, useDb, acctF, regF, fault, budget, db, snap, opened,
          phase, reason, scopeRows, capScopes, capRes, cursor, bytes, allScopes, capDet, out>>
Inputs == <<cmd, surface, sel, useDb, acctF, regF, fault, budget>>
Reads == <<scopeRows, capScopes, capRes, cursor, bytes, allScopes, capDet>>

NoOutput == [written |-> FALSE]
NoStore == [res |-> {}, keys |-> {}]

---------------------------------------------------------------------------

Res(ord, a, r, s, id, st, stale, size) ==
    [ord |-> ord, a |-> a, r |-> r, s |-> s, id |-> id, st |-> st, stale |-> stale,
     size |-> size]

Key(a, r, s, k, o) == [a |-> a, r |-> r, s |-> s, k |-> k, o |-> o]

Keys(C, P, H) ==
    {Key(p[1], p[2], p[3], k, "complete") : p \in C, k \in {"k1", "k2"}}
    \cup {Key(p[1], p[2], p[3], "k1", "partial") : p \in P}
    \cup {Key(p[1], p[2], p[3], "k2", "complete") : p \in P}
    \cup {Key(p[1], p[2], p[3], "k1", "complete") : p \in H}
Store(res, C, P, H) == [res |-> res, keys |-> Keys(C, P, H)]

R1 == Res(1, "a1", "r1", "s1", "i1", "running", FALSE, 1)
R2 == Res(2, "a1", "r1", "s2", "q1", "fifo", FALSE, 1)
R3 == Res(3, "a1", "r2", "s1", "i3", "absent", FALSE, 1)
R4 == Res(4, "a2", "r1", "s1", "i2", "stopped", FALSE, 1)
R5 == Res(5, "a2", "r1", "s1", "i5", "absent", FALSE, 2)
R7 == Res(7, "a1", "r1", "s1", "i7", "running", TRUE, 1)

V1 == Store({R1, R2, R4}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {}, {})
V2 == Store({R1, R2, R4}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>}, {<<"a2","r1","s1">>}, {})
V3 == Store({R1, R3, R4}, {<<"a1","r1","s1">>, <<"a2","r1","s1">>}, {}, {})
V4 == Store({}, {<<"a1","r1","s1">>}, {}, {})
V5 == Store({R1, R4, R5, R7}, {<<"a1","r1","s1">>, <<"a2","r1","s1">>}, {}, {})
V6 == Store({R1, R4}, {<<"a1","r1","s1">>}, {}, {<<"a2","r1","s1">>})
V7 == Store({R1}, {<<"a1","r1","s1">>}, {<<"a2","r1","s1">>}, {})

RootKeysDef == {"k1", "k2"}
DbMain     == {V1, V2, V3, V4, V5, V6}
DbSmall    == {V1, V2}
DbBounds   == {V1, V5}
DbOne      == {V1}
DbFold     == {V1, V6}
DbScopeCap == {V7}

B1 == <<"bundled", "Q1">>
B2 == <<"bundled", "Q2">>
NoQuery == <<"none", "none">>

Sel(form, q) == [form |-> form, q |-> q]
SelMain == {
    Sel("id", B1), Sel("name", B2),
    Sel("id", <<"s1", "ids">>), Sel("name", <<"s1", "by_state">>),
    Sel("id", <<"s1", "by_account">>), Sel("id", <<"s1", "missing">>),
    Sel("id", <<"s2", "by_region">>),
    Sel("noncanonical", NoQuery), Sel("unknown_id", NoQuery), Sel("unknown_name", NoQuery)}
SelFaults == {Sel("id", <<"s1", "ids">>), Sel("id", B1)}
SelLibIds == {Sel("id", <<"s1", "ids">>)}
SelDetail == {Sel("id", <<"s1", "missing">>), Sel("id", <<"s1", "by_state">>)}

FallbackQuery == <<"s1", "ids">>

BundledDef == {B1, B2}
BundledRowsDef == [q \in BundledDef |-> 2]

---------------------------------------------------------------------------

Resolve(srf, s) ==
    CASE s.form = "id" -> [ok |-> TRUE, q |-> s.q]
      [] s.form = "name" /\ srf = "cli" -> [ok |-> TRUE, q |-> s.q]
      [] s.form = "name" -> [ok |-> FALSE, why |-> "invalid_id"]
      [] s.form = "noncanonical" -> [ok |-> FALSE, why |-> "invalid_id"]
      [] s.form = "unknown_id" ->
            IF FaultResolveFallback THEN [ok |-> TRUE, q |-> FallbackQuery]
            ELSE [ok |-> FALSE, why |-> "unknown_id"]
      [] OTHER -> [ok |-> FALSE, why |-> IF srf = "cli" THEN "unknown_name" ELSE "invalid_id"]

SpecResolve(srf, s) ==
    CASE s.form \in {"id"} -> [ok |-> TRUE, q |-> s.q]
      [] s.form = "name" /\ srf = "cli" -> [ok |-> TRUE, q |-> s.q]
      [] s.form \in {"name", "noncanonical"} -> [ok |-> FALSE, why |-> "invalid_id"]
      [] s.form = "unknown_id" -> [ok |-> FALSE, why |-> "unknown_id"]
      [] OTHER -> [ok |-> FALSE, why |-> IF srf = "cli" THEN "unknown_name" ELSE "invalid_id"]

Selected == Resolve(surface, sel)
IsLibrary == Selected.ok /\ Selected.q \in Library
IsBundled == Selected.ok /\ Selected.q \in Bundled
Subj == Selected.q[1]
Ques == Selected.q[2]

BadFilter == acctF = "bad" \/ regF = "bad"

Match(x, af, rf) == (af = "" \/ x.a = af) /\ (rf = "" \/ x.r = rf)

SubjectRes(st, s, af, rf) == {x \in st.res : x.s = s /\ Match(x, af, rf)}
ReadRes(st, s, af, rf) ==
    {x \in SubjectRes(st, s, af, rf) : ~(FaultDropStale /\ x.stale)}

SubjectKeys(st, s, af, rf) == {k \in st.keys : k.s = s /\ Match(k, af, rf)}

FoldWith(rows, a, r, ignoreMissing) ==
    LET R == {k \in rows : k.a = a /\ k.r = r} IN
    IF ~ignoreMissing /\ {k.k : k \in R} # RootKeys THEN "missing"
    ELSE IF \E k \in R : k.o = "partial" THEN "partial"
    ELSE IF \E k \in R : k.o # "complete" THEN "failed"
    ELSE "complete"

FoldScopes(rows, ignoreMissing) ==
    {<<p[1], p[2], FoldWith(rows, p[1], p[2], ignoreMissing)>> :
        p \in {<<k.a, k.r>> : k \in rows}}

Observed(st, s, af, rf) == FoldScopes(SubjectKeys(st, s, af, rf), FALSE)

Orphans(scopes, res, invent) ==
    {<<x.a, x.r, IF invent THEN "complete" ELSE "missing">> :
        x \in {y \in res : ~\E sc \in scopes : sc[1] = y.a /\ sc[2] = y.r}}

TrueScopes(st, s, af, rf) ==
    LET O == Observed(st, s, af, rf) IN O \cup Orphans(O, SubjectRes(st, s, af, rf), FALSE)

GateMatch(a, r, af, rf, emptyAsValue) ==
    LET am == IF af = "" THEN ~emptyAsValue ELSE a = af
        rm == IF rf = "" THEN ~emptyAsValue ELSE r = rf
    IN am /\ rm

Matching(S, af, rf, emptyAsValue) == {sc \in S : GateMatch(sc[1], sc[2], af, rf, emptyAsValue)}

CoverageOKWith(S, af, rf, emptyAsValue) ==
    LET M == Matching(S, af, rf, emptyAsValue) IN
    M # {} /\ \A sc \in M : sc[3] = "complete"
CoverageOK(S, af, rf) == CoverageOKWith(S, af, rf, FALSE)
ShellCoverageOK(S, af, rf) == CoverageOKWith(S, af, rf, FaultEmptyBindAsValue)

Published(res, S) == {x \in res : <<x.a, x.r, "complete">> \in S}

StateObserved(x, det) == x.st # "absent" \/ det = "complete"
StateVal(x) == IF x.st = "absent" THEN "NULL" ELSE x.st

Eval(question, rows, det) ==
    CASE question = "ids" -> {<<x.a, x.r, x.id>> : x \in rows}
      [] question = "by_account" ->
            {<<a, Cardinality({x \in rows : x.a = a})>> : a \in {x.a : x \in rows}}
      [] question = "by_region" ->
            {<<r, Cardinality({x \in rows : x.r = r})>> : r \in {x.r : x \in rows}}
      [] question = "by_state" ->
            LET O == {x \in rows : StateObserved(x, det)} IN
            {<<g[1], g[2], g[3], Cardinality({x \in O : <<x.a, x.r, StateVal(x)>> = g})>> :
                g \in {<<x.a, x.r, StateVal(x)>> : x \in O}}
      [] OTHER -> IF det = "complete" THEN {}
                  ELSE {<<x.a, x.r, x.id, "not_captured">> : x \in rows}

SpecDetail == "missing"

RECURSIVE ScanRes(_, _, _)
ScanRes(S, n, b) ==
    IF S = {} THEN "ok"
    ELSE LET x == CHOOSE y \in S : \A z \in S : y.ord <= z.ord IN
         IF n + 1 > MaxRows THEN "too_many_rows"
         ELSE IF b + x.size > MaxBytes THEN "too_large"
         ELSE ScanRes(S \ {x}, n + 1, b + x.size)

RECURSIVE SumSize(_)
SumSize(S) == IF S = {} THEN 0
              ELSE LET x == CHOOSE y \in S : TRUE IN x.size + SumSize(S \ {x})

CaptureBytes(b, S) == b + ScopeBytes * Cardinality(S)

BundledOut(q, m) ==
    [written |-> TRUE, kind |-> "rows", q |-> q,
     status |-> IF BundledRows[q] > m THEN "truncated" ELSE "complete",
     n |-> IF BundledRows[q] > m THEN m ELSE BundledRows[q]]

---------------------------------------------------------------------------

SpecSel == SpecResolve(surface, sel)

ExpectedReason ==
    IF cmd = "list" THEN "none"
    ELSE IF ~SpecSel.ok THEN SpecSel.why
    ELSE IF cmd \in {"list", "show"} \/ SpecSel.q \in Bundled THEN "none"
    ELSE IF ~useDb THEN "database_required"
    ELSE IF BadFilter THEN "invalid_filter"
    ELSE IF fault = "unsupported_schema" THEN "unsupported_schema"
    ELSE IF fault = "db_unavailable" THEN "db_unavailable"
    ELSE IF fault = "catalog_mismatch" THEN "catalog_mismatch"
    ELSE LET s == SpecSel.q[1]
             K == SubjectKeys(snap, s, acctF, regF)
             O == Observed(snap, s, acctF, regF)
             R == SubjectRes(snap, s, acctF, regF)
             T == TrueScopes(snap, s, acctF, regF)
         IN
         IF Cardinality(K) > MaxScopes THEN "too_many_scopes"
         ELSE IF Matching(O, acctF, regF, FALSE) = {} THEN "not_swept"
         ELSE IF ~CoverageOK(O, acctF, regF) THEN "coverage_incomplete"
         ELSE IF fault = "snapshot_expired" THEN "snapshot_expired"
         ELSE IF ScanRes(R, 0, 0) # "ok" THEN ScanRes(R, 0, 0)
         ELSE IF Cardinality(T) > MaxScopes THEN "too_many_scopes"
         ELSE IF CaptureBytes(SumSize(R), T) > MaxBytes THEN "too_large"
         ELSE IF ~CoverageOK(T, acctF, regF) THEN "coverage_incomplete"
         ELSE IF fault = "timeout" THEN "timeout"
         ELSE IF Cardinality(Eval(SpecSel.q[2], Published(R, T), SpecDetail)) > budget
              THEN "result_too_large"
         ELSE "none"

Expected ==
    IF cmd = "list" THEN [written |-> TRUE, kind |-> "list", ids |-> AllQueries]
    ELSE IF cmd = "show" THEN [written |-> TRUE, kind |-> "show", q |-> SpecSel.q]
    ELSE IF SpecSel.q \in Bundled THEN BundledOut(SpecSel.q, budget)
    ELSE LET s == SpecSel.q[1]
             T == TrueScopes(snap, s, acctF, regF)
         IN [written |-> TRUE, kind |-> "rows", q |-> SpecSel.q, status |-> "complete",
             rows |-> Eval(SpecSel.q[2], SubjectRes(snap, s, acctF, regF), SpecDetail),
             scopes |-> T]

---------------------------------------------------------------------------

Init ==
    /\ surface \in Surfaces
    /\ cmd \in IF surface = "mcp" THEN {"execute"} ELSE Commands
    /\ sel \in IF cmd = "list" THEN {CHOOSE x \in SelPool : TRUE} ELSE SelPool
    /\ useDb \in BOOLEAN
    /\ acctF \in AccountFilters
    /\ regF \in RegionFilters
    /\ fault \in Faults
    /\ budget \in IF surface = "mcp" THEN McpBudgets ELSE {MaxOutCli}
    /\ db \in DbPool
    /\ snap = NoStore
    /\ opened = FALSE
    /\ phase = "start"
    /\ reason = "none"
    /\ scopeRows = {} /\ capScopes = {} /\ capRes = {} /\ cursor = 0 /\ bytes = 0
    /\ allScopes = {} /\ capDet = "none"
    /\ out = NoOutput

Refuse(why) ==
    /\ phase' = "refused" /\ reason' = why
    /\ UNCHANGED <<Inputs, db, snap, opened, Reads, out>>

Finish(o) ==
    /\ phase' = "done" /\ out' = o
    /\ UNCHANGED <<Inputs, db, snap, opened, reason, Reads>>

Select ==
    /\ phase = "start"
    /\ IF cmd = "list" THEN
            Finish([written |-> TRUE, kind |-> "list",
                    ids |-> IF FaultListBundledOnly THEN Bundled ELSE AllQueries])
       ELSE IF ~Selected.ok THEN Refuse(Selected.why)
       ELSE IF cmd = "show" THEN Finish([written |-> TRUE, kind |-> "show", q |-> Selected.q])
       ELSE IF IsBundled THEN
            IF FaultBundledNeedsDb /\ ~useDb THEN Refuse("database_required")
            ELSE Finish(BundledOut(Selected.q, budget))
       ELSE IF ~useDb THEN Refuse("database_required")
       ELSE IF BadFilter THEN Refuse("invalid_filter")
       ELSE IF fault = "unsupported_schema" THEN Refuse("unsupported_schema")
       ELSE /\ phase' = "open"
            /\ UNCHANGED <<Inputs, db, snap, opened, reason, Reads, out>>

OpenSnapshot ==
    /\ phase = "open"
    /\ IF fault = "db_unavailable" THEN Refuse("db_unavailable")
       ELSE /\ snap' = db /\ opened' = TRUE
            /\ IF fault = "catalog_mismatch"
               THEN phase' = "refused" /\ reason' = "catalog_mismatch"
               ELSE phase' = "scopes" /\ reason' = reason
            /\ UNCHANGED <<Inputs, db, Reads, out>>

Src == IF FaultLiveReads THEN db ELSE snap

ReadScopes ==
    /\ phase = "scopes"
    /\ LET K == SubjectKeys(Src, Subj, acctF, regF) IN
       IF Cardinality(K) > MaxScopes /\ ~FaultScopeCap
       THEN Refuse("too_many_scopes")
       ELSE
       LET rows == IF Cardinality(K) > MaxScopes THEN {k \in K : k.a = "a1"} ELSE K
           O == FoldScopes(rows, FaultFoldIgnoresMissingKey)
       IN /\ scopeRows' = rows /\ capScopes' = O
          /\ IF FaultSkipCoverage THEN phase' = "page" /\ reason' = reason
             ELSE IF Matching(O, acctF, regF, FaultEmptyBindAsValue) = {}
             THEN phase' = "refused" /\ reason' = "not_swept"
             ELSE IF ~ShellCoverageOK(O, acctF, regF)
             THEN phase' = "refused" /\ reason' = "coverage_incomplete"
             ELSE phase' = "page" /\ reason' = reason
          /\ UNCHANGED <<Inputs, db, snap, opened, capRes, cursor, bytes, allScopes, capDet, out>>

ReadPage ==
    /\ phase = "page"
    /\ IF fault = "snapshot_expired" THEN Refuse("snapshot_expired")
       ELSE
       LET rest == {x \in ReadRes(Src, Subj, acctF, regF) : x.ord > cursor} IN
       IF rest = {}
       THEN /\ phase' = "capture"
            /\ UNCHANGED <<Inputs, db, snap, opened, reason, Reads, out>>
       ELSE LET x == CHOOSE y \in rest : \A z \in rest : y.ord <= z.ord IN
            IF Cardinality(capRes) + 1 > MaxRows
            THEN IF FaultTruncate
                 THEN /\ phase' = "capture"
                      /\ UNCHANGED <<Inputs, db, snap, opened, reason, Reads, out>>
                 ELSE Refuse("too_many_rows")
            ELSE IF bytes + x.size > MaxBytes
            THEN Refuse("too_large")
            ELSE /\ capRes' = capRes \cup {x} /\ cursor' = x.ord
                 /\ bytes' = bytes + x.size
                 /\ UNCHANGED <<Inputs, db, snap, opened, phase, reason, scopeRows,
                                capScopes, allScopes, capDet, out>>

Capture ==
    /\ phase = "capture"
    /\ LET S == capScopes \cup Orphans(capScopes, capRes, FaultInventScope) IN
       /\ allScopes' = S
       /\ capDet' = IF FaultAssumeDetail THEN "complete" ELSE "missing"
       /\ IF Cardinality(S) > MaxScopes
          THEN phase' = "refused" /\ reason' = "too_many_scopes"
          ELSE IF CaptureBytes(bytes, S) > MaxBytes
          THEN phase' = "refused" /\ reason' = "too_large"
          ELSE phase' = "execute" /\ reason' = reason
    /\ UNCHANGED <<Inputs, db, snap, opened, scopeRows, capScopes, capRes, cursor, bytes, out>>

Execute ==
    /\ phase = "execute"
    /\ LET rows == Eval(Ques, Published(capRes, allScopes), capDet) IN
       IF ~ShellCoverageOK(allScopes, acctF, regF) /\ ~FaultSkipCoverage
       THEN Refuse("coverage_incomplete")
       ELSE IF fault = "timeout" THEN Refuse("timeout")
       ELSE IF Cardinality(rows) > budget
       THEN IF FaultAcceptTruncated
            THEN Finish([written |-> TRUE, kind |-> "rows", q |-> Selected.q,
                         status |-> "complete",
                         rows |-> CHOOSE T \in SUBSET rows : Cardinality(T) = budget,
                         scopes |-> allScopes])
            ELSE Refuse("result_too_large")
       ELSE Finish([written |-> TRUE, kind |-> "rows", q |-> Selected.q,
                    status |-> "complete", rows |-> rows, scopes |-> allScopes])

DbChanges ==
    /\ phase \notin {"done", "refused"}
    /\ db' \in DbPool \ {db}
    /\ UNCHANGED <<Inputs, snap, opened, phase, reason, Reads, out>>

Next == Select \/ OpenSnapshot \/ ReadScopes \/ ReadPage \/ Capture \/ Execute \/ DbChanges

Spec == Init /\ [][Next]_vars

---------------------------------------------------------------------------

Phases == {"start", "open", "scopes", "page", "capture", "execute", "done", "refused"}
LibraryAnswer == phase = "done" /\ cmd = "execute" /\ IsLibrary
AfterScopes == phase \in {"page", "capture", "execute"} \/ LibraryAnswer
AfterRead == phase \in {"capture", "execute"} \/ LibraryAnswer

TypeOK ==
    /\ phase \in Phases
    /\ cmd \in {"list", "show", "execute"} /\ surface \in {"cli", "mcp"}
    /\ capRes \subseteq UNION {st.res : st \in DbPool}
    /\ scopeRows \subseteq UNION {st.keys : st \in DbPool}
    /\ cursor \in Nat /\ bytes \in Nat
    /\ capDet \in {"none", "missing", "complete"}
    /\ opened \in BOOLEAN
    /\ db \in DbPool

SelectionExact ==
    phase = "done" /\ cmd # "list" => SpecSel.ok /\ out.q = SpecSel.q

ListComplete == phase = "done" /\ cmd = "list" => out.ids = AllQueries

ListShowOffline == cmd \in {"list", "show"} => ~opened

BundledUnaffected ==
    cmd = "execute" /\ SpecSel.ok /\ SpecSel.q \in Bundled =>
        /\ ~opened
        /\ phase # "refused"
        /\ phase = "done" => out = BundledOut(SpecSel.q, budget)

OneSnapshot ==
    /\ scopeRows \subseteq SubjectKeys(snap, Subj, acctF, regF)
    /\ capRes \subseteq SubjectRes(snap, Subj, acctF, regF)

NoTruncation ==
    /\ AfterScopes =>
        /\ scopeRows = SubjectKeys(snap, Subj, acctF, regF)
        /\ Cardinality(scopeRows) <= MaxScopes
    /\ AfterRead =>
        /\ capRes = SubjectRes(snap, Subj, acctF, regF)
        /\ Cardinality(capRes) <= MaxRows
        /\ bytes = SumSize(capRes) /\ bytes <= MaxBytes

CoverageHonest ==
    phase = "execute" \/ LibraryAnswer => allScopes = TrueScopes(snap, Subj, acctF, regF)

DetailNeverInvented ==
    phase = "execute" \/ LibraryAnswer => capDet = SpecDetail

NeverAnswerIncomplete ==
    LibraryAnswer => CoverageOK(TrueScopes(snap, Subj, acctF, regF), acctF, regF)

NoTruncatedComplete ==
    LibraryAnswer =>
        /\ out.status = "complete"
        /\ out.rows = Eval(Ques, Published(capRes, allScopes), capDet)
        /\ Cardinality(out.rows) <= budget

RowsMatchSpec ==
    LibraryAnswer =>
        /\ out.rows = Eval(Ques, SubjectRes(snap, Subj, acctF, regF), SpecDetail)
        /\ out.scopes = TrueScopes(snap, Subj, acctF, regF)

OutputOnlyWhenDone ==
    /\ out.written <=> (phase = "done")
    /\ phase = "refused" => out = NoOutput

AcceptanceExact ==
    /\ phase = "refused" => reason = ExpectedReason
    /\ phase = "done" => ExpectedReason = "none" /\ out = Expected

---------------------------------------------------------------------------

NotReachedRefusal == ~(phase = "refused" /\ reason = WitnessReason)

NotReachedIsolatedAnswer ==
    ~(LibraryAnswer /\ db # snap /\ Cardinality({x.a : x \in capRes}) = 2)

NotReachedHonestZero == ~(LibraryAnswer /\ out.rows = {} /\ capRes = {})

NotReachedFilteredAnswer ==
    ~(LibraryAnswer /\ (acctF # "" \/ regF # "")
      /\ ~CoverageOK(TrueScopes(snap, Subj, "", ""), "", ""))

NotReachedOrphanRefusal ==
    ~(phase = "refused" /\ reason = "coverage_incomplete"
      /\ \E sc \in allScopes : sc[3] = "missing")

NotReachedMissingKeyRefusal ==
    ~(phase = "refused" /\ reason = "coverage_incomplete"
      /\ \E sc \in capScopes : sc[3] = "missing")

NotReachedCaptureTooLarge ==
    ~(phase = "refused" /\ reason = "too_large" /\ allScopes # {})

NotReachedMcpAnswer == ~(LibraryAnswer /\ surface = "mcp")

NotReachedStateGroups ==
    ~(LibraryAnswer /\ Ques = "by_state" /\ out.rows # {}
      /\ \E x \in capRes : x.st = "absent")

NotReachedMissingDetails ==
    ~(LibraryAnswer /\ Ques = "missing" /\ capRes # {}
      /\ Cardinality(out.rows) = Cardinality(capRes))

NotReachedStaleAnswer ==
    ~(LibraryAnswer /\ Ques = "ids" /\ \E x \in capRes : x.stale)

NotReachedBundledOffline ==
    ~(phase = "done" /\ cmd = "execute" /\ IsBundled /\ ~useDb /\ surface = "cli")

=============================================================================
