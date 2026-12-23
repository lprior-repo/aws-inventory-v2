---------------------------- MODULE QueryLibrary ----------------------------
(***************************************************************************)
(* `aws-inventory query list | show QUERY | execute QUERY                 *)
(*      [--database-env NAME] [--account A] [--region R]`                  *)
(* and the MCP `named_query` tool (`query_id`, `account_id`, `region`).    *)
(*                                                                         *)
(* One request.  The selector resolves to a bundled sample query (q08,     *)
(* offline, unchanged) or to one of the library's named inventory          *)
(* questions (query::library, subject x question).  A library question is  *)
(* answered from stored inventory read in ONE `REPEATABLE READ READ ONLY`  *)
(* snapshot: the subject's root-scope observations, then the subject's     *)
(* stored resources (keyset pages, the account/region filter pushed into   *)
(* the read).  The shell refuses rather than truncate at the capture       *)
(* bounds, builds a CapturedInventory whose scope coverage comes only from *)
(* stored observations (a resource in an unobserved account/region gets an *)
(* Unknown(MissingScope) scope, never a Complete one), and runs            *)
(* InventoryLibrary::run, whose coverage gate refuses an incomplete        *)
(* selection.  A q03 `Truncated` outcome is a refusal, never output.       *)
(* Output is rendered once, after every check.                             *)
(*                                                                         *)
(* Abstractions                                                            *)
(*  - A store version is the committed PostgreSQL state the command could  *)
(*    see: resources (with their projected state and detail evidence) and  *)
(*    the latest root-scope outcome per (account, region, subject), already *)
(*    folded over the subject's root enumeration plans (README).  Other    *)
(*    writers switch the live version at any time (`DbChanges`).           *)
(*  - A resource's `ord` is its ResourceKey order; keyset pages read one   *)
(*    resource per step in that order.                                     *)
(*  - Row and byte caps are MaxRows / MaxBytes (16,384 rows, 64 MiB);      *)
(*    the output cap is the q03 budget's max_rows (10,000 on the CLI, the  *)
(*    client's ToolBudget on MCP).  `size` stands for a record's bytes.    *)
(*  - Query results are sets; ORDER BY and rendering are deterministic     *)
(*    functions of the set and are checked in Rust, not here.              *)
(***************************************************************************)
EXTENDS Integers, FiniteSets, TLC

CONSTANTS
    Accounts, Regions, Subjects,   \* identifiers in the bounded model
    Bundled,          \* bundled sample queries (q08: Q1, Q2), as <<"bundled", id>>
    BundledRows,      \* [Bundled -> Nat]: rows each sample query returns
    SelPool,          \* selectors explored (substituted from this module)
    DbPool,           \* store versions (substituted from this module)
    Faults,           \* environment faults explored
    AccountFilters,   \* --account values: "" (none), ids, "bad" (unparsable)
    RegionFilters,    \* --region values: "" (none), ids
    McpBudgets,       \* client max_rows values for MCP
    Surfaces,         \* subset of {"cli", "mcp"}
    Commands,         \* subset of {"list", "show", "execute"}
    MaxRows,          \* stands for MAX_CAPTURED_RESOURCES = q03::MAX_INPUT_ROWS (16,384)
    MaxBytes,         \* stands for MAX_CAPTURED_BYTES = q03::MAX_WORK_BYTES (64 MiB)
    MaxOutCli,        \* stands for q03::MAX_OUTPUT_ROWS (10,000)
    \* Regression switches; all FALSE in positive configurations.
    FaultLiveReads,        \* each read uses the live database, not the snapshot
    FaultTruncate,         \* stop reading at the row cap and answer anyway
    FaultInventScope,      \* an unobserved account/region scope is called Complete
    FaultSkipCoverage,     \* the coverage gate is skipped
    FaultAcceptTruncated,  \* a q03 Truncated outcome is printed as complete
    FaultEmptyBindAsValue, \* an absent filter is passed as Some("") to the gate
    FaultResolveFallback,  \* an unknown id resolves to some library query
    FaultBundledNeedsDb,   \* bundled queries require --database-env
    FaultListBundledOnly,  \* list shows only the bundled samples
    WitnessReason          \* refusal reason targeted by a reachability witness

Questions == {"ids", "by_account", "by_region", "by_state", "missing"}
Library == Subjects \X Questions
AllQueries == Bundled \cup Library

ASSUME Bundled \cap Library = {}   \* Q1, Q2 vs Q11..Q205; distinct names too
ASSUME "bundled" \notin Subjects
ASSUME BundledRows \in [Bundled -> Nat]
ASSUME MaxRows \in Nat \ {0} /\ MaxBytes \in Nat \ {0} /\ MaxOutCli \in Nat \ {0}
ASSUME McpBudgets \subseteq 1..MaxOutCli  \* q03::QueryBudget::validate caps max_rows

VARIABLES
    cmd, surface, sel, useDb, acctF, regF, fault, budget,  \* inputs
    db,        \* live store version (environment)
    snap,      \* the one snapshot the command opened, or NoStore
    opened,    \* a database snapshot was opened
    phase, reason,
    capScopes, \* observed scopes read for the selection
    capRes,    \* resources read so far
    cursor,    \* keyset cursor: ord of the last resource read
    bytes,     \* record bytes read so far
    allScopes, \* CapturedScope set handed to the library
    out        \* the response written, or NoOutput

vars == <<cmd, surface, sel, useDb, acctF, regF, fault, budget, db, snap, opened,
          phase, reason, capScopes, capRes, cursor, bytes, allScopes, out>>
Inputs == <<cmd, surface, sel, useDb, acctF, regF, fault, budget>>

NoOutput == [written |-> FALSE]
NoStore == [res |-> {}, obs |-> [k \in Accounts \X Regions \X Subjects |-> "none"]]

---------------------------------------------------------------------------
(* Resources, store versions and selectors used by the configurations.    *)

\* st: projected state text or "absent"; det: "complete" or "missing"
\* (CapturedDetail::Complete / Missing(NotCaptured)).
Res(ord, a, r, s, id, st, det, size) ==
    [ord |-> ord, a |-> a, r |-> r, s |-> s, id |-> id, st |-> st, det |-> det, size |-> size]

Obs(C, P) == [k \in Accounts \X Regions \X Subjects |->
                IF k \in C THEN "complete" ELSE IF k \in P THEN "partial" ELSE "none"]
Store(res, C, P) == [res |-> res, obs |-> Obs(C, P)]

R1 == Res(1, "a1", "r1", "s1", "i1", "running", "complete", 1)
R2 == Res(2, "a1", "r1", "s2", "q1", "fifo", "complete", 1)       \* other subject
R3 == Res(3, "a1", "r2", "s1", "i3", "absent", "missing", 1)      \* unobserved region in V3
R4 == Res(4, "a2", "r1", "s1", "i2", "stopped", "missing", 1)
R5 == Res(5, "a2", "r1", "s1", "i5", "absent", "complete", 2)
R7 == Res(7, "a1", "r1", "s1", "i7", "absent", "missing", 1)

\* V1: two accounts, everything complete.
V1 == Store({R1, R2, R4}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {})
\* V2: a2's latest root scope is partial.
V2 == Store({R1, R2, R4}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>}, {<<"a2","r1","s1">>})
\* V3: a stored s1 resource in (a1, r2), where no s1 root scope was observed.
V3 == Store({R1, R3, R4}, {<<"a1","r1","s1">>, <<"a2","r1","s1">>}, {})
\* V4: complete scope with no resources (an honest zero); s2 never observed.
V4 == Store({}, {<<"a1","r1","s1">>}, {})
\* V5: four s1 rows, a two-unit record, a NULL state group and an excluded
\* unobserved state; everything complete.
V5 == Store({R1, R4, R5, R7}, {<<"a1","r1","s1">>, <<"a2","r1","s1">>}, {})

DbMain   == {V1, V2, V3, V4, V5}
DbSmall  == {V1, V2}
DbBounds == {V1, V5}
DbOne    == {V1}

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

FallbackQuery == <<"s1", "ids">>

\* q08 bundled table: two rows for each sample query.
BundledDef == {B1, B2}
BundledRowsDef == [q \in BundledDef |-> 2]

---------------------------------------------------------------------------
(* Pure functions (the specification the Rust must refine).               *)

\* Selector resolution over bundled + library names and ids.  CLI: a known
\* name first, then a canonical `Q<n>` id.  MCP: `query_id` only
\* (q08::parse_query_id), so a name is an invalid id.
Resolve(srf, s) ==
    CASE s.form = "id" -> [ok |-> TRUE, q |-> s.q]
      [] s.form = "name" /\ srf = "cli" -> [ok |-> TRUE, q |-> s.q]
      [] s.form = "name" -> [ok |-> FALSE, why |-> "invalid_id"]
      [] s.form = "noncanonical" -> [ok |-> FALSE, why |-> "invalid_id"]
      [] s.form = "unknown_id" ->
            IF FaultResolveFallback THEN [ok |-> TRUE, q |-> FallbackQuery]
            ELSE [ok |-> FALSE, why |-> "unknown_id"]
      [] OTHER -> [ok |-> FALSE, why |-> IF srf = "cli" THEN "unknown_name" ELSE "invalid_id"]

\* The resolution the specification requires (no fallback).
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

\* SQL filter: "" binds as no filter.
Match(x, af, rf) == (af = "" \/ x.a = af) /\ (rf = "" \/ x.r = rf)

\* The stored resources of subject s in the selection, in one store version.
SubjectRes(st, s, af, rf) == {x \in st.res : x.s = s /\ Match(x, af, rf)}

\* Coverage-gate filter as passed to InventoryLibrary::run: None for an
\* absent filter.  Some("") matches no scope (decision_core optional match).
GateMatch(a, r, af, rf, emptyAsValue) ==
    LET am == IF af = "" THEN ~emptyAsValue ELSE a = af
        rm == IF rf = "" THEN ~emptyAsValue ELSE r = rf
    IN am /\ rm

\* Observed root scopes of subject s in the selection: <<a, r, status>>.
Observed(st, s, af, rf) ==
    {<<p[1], p[2], st.obs[<<p[1], p[2], s>>]>> :
        p \in {q \in Accounts \X Regions :
                 st.obs[<<q[1], q[2], s>>] # "none" /\ (af = "" \/ q[1] = af)
                 /\ (rf = "" \/ q[2] = rf)}}

\* A stored resource whose (account, region) has no observed root scope gets
\* CapturedCoverage::Unknown(MissingScope); the regression calls it Complete.
Orphans(scopes, res, invent) ==
    {<<x.a, x.r, IF invent THEN "complete" ELSE "missing">> :
        x \in {y \in res : ~\E sc \in scopes : sc[1] = y.a /\ sc[2] = y.r}}

\* The honest CapturedScope set for a store version.
TrueScopes(st, s, af, rf) ==
    LET O == Observed(st, s, af, rf) IN O \cup Orphans(O, SubjectRes(st, s, af, rf), FALSE)

\* coverage_complete_by_scopes: some matching scope, and all complete.
\* Empty selections are not zero.
CoverageOKWith(S, af, rf, emptyAsValue) ==
    LET M == {sc \in S : GateMatch(sc[1], sc[2], af, rf, emptyAsValue)} IN
    M # {} /\ \A sc \in M : sc[3] = "complete"
\* The specification.
CoverageOK(S, af, rf) == CoverageOKWith(S, af, rf, FALSE)
\* What the shell does (differs only under the regression).
ShellCoverageOK(S, af, rf) == CoverageOKWith(S, af, rf, FaultEmptyBindAsValue)

\* CapturedProjection publishes only rows whose scope is complete.
Published(res, S) == {x \in res : <<x.a, x.r, "complete">> \in S}

\* StateProjection (Text extractor, absent groupable): an absent value is
\* observed only when detail capture is complete, and groups as NULL.
StateObserved(x) == x.st # "absent" \/ x.det = "complete"
StateVal(x) == IF x.st = "absent" THEN "NULL" ELSE x.st

\* The five library questions over published rows of one subject.
Eval(question, rows) ==
    CASE question = "ids" -> {<<x.a, x.r, x.id>> : x \in rows}
      [] question = "by_account" ->
            {<<a, Cardinality({x \in rows : x.a = a})>> : a \in {x.a : x \in rows}}
      [] question = "by_region" ->
            {<<r, Cardinality({x \in rows : x.r = r})>> : r \in {x.r : x \in rows}}
      [] question = "by_state" ->
            LET O == {x \in rows : StateObserved(x)} IN
            {<<g[1], g[2], g[3], Cardinality({x \in O : <<x.a, x.r, StateVal(x)>> = g})>> :
                g \in {<<x.a, x.r, StateVal(x)>> : x \in O}}
      [] OTHER -> {<<x.a, x.r, x.id, "not_captured">> : x \in {y \in rows : y.det = "missing"}}

\* Rows of a store version in ResourceKey (ord) order, as a bounded scan.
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

\* q08 bundled outcome (unchanged): the bundled table, budget applied by q03.
BundledOut(q, m) ==
    [written |-> TRUE, kind |-> "rows", q |-> q,
     status |-> IF BundledRows[q] > m THEN "truncated" ELSE "complete",
     n |-> IF BundledRows[q] > m THEN m ELSE BundledRows[q]]

---------------------------------------------------------------------------
(* Expected behaviour, computed directly from inputs and the snapshot.    *)

SpecSel == SpecResolve(surface, sel)

ExpectedReason ==
    IF cmd = "list" THEN "none"
    ELSE IF ~SpecSel.ok THEN SpecSel.why
    ELSE IF cmd \in {"list", "show"} \/ SpecSel.q \in Bundled THEN "none"
    ELSE IF ~useDb THEN "database_required"
    ELSE IF acctF = "bad" THEN "invalid_filter"
    ELSE IF fault = "unsupported_schema" THEN "unsupported_schema"
    ELSE IF fault = "db_unavailable" THEN "db_unavailable"
    ELSE LET s == SpecSel.q[1]
             O == Observed(snap, s, acctF, regF)
             R == SubjectRes(snap, s, acctF, regF)
             T == TrueScopes(snap, s, acctF, regF)
         IN
         IF ~CoverageOK(O, acctF, regF) THEN "coverage_incomplete"
         ELSE IF fault = "snapshot_expired" THEN "snapshot_expired"
         ELSE IF ScanRes(R, 0, 0) # "ok" THEN ScanRes(R, 0, 0)
         ELSE IF ~CoverageOK(T, acctF, regF) THEN "coverage_incomplete"
         ELSE IF fault = "timeout" THEN "timeout"
         ELSE IF Cardinality(Eval(SpecSel.q[2], Published(R, T))) > budget
              THEN "result_too_large"
         ELSE "none"

Expected ==
    IF cmd = "list" THEN [written |-> TRUE, kind |-> "list", ids |-> AllQueries]
    ELSE IF cmd = "show" THEN [written |-> TRUE, kind |-> "show", q |-> SpecSel.q]
    ELSE IF SpecSel.q \in Bundled THEN BundledOut(SpecSel.q, budget)
    ELSE LET s == SpecSel.q[1]
             T == TrueScopes(snap, s, acctF, regF)
         IN [written |-> TRUE, kind |-> "rows", q |-> SpecSel.q, status |-> "complete",
             rows |-> Eval(SpecSel.q[2], SubjectRes(snap, s, acctF, regF)),
             scopes |-> T]

---------------------------------------------------------------------------
(* State machine.                                                          *)

Init ==
    /\ surface \in Surfaces
    /\ cmd \in IF surface = "mcp" THEN {"execute"} ELSE Commands
    /\ sel \in IF cmd = "list" THEN {CHOOSE x \in SelPool : TRUE} ELSE SelPool  \* list has no selector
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
    /\ capScopes = {} /\ capRes = {} /\ cursor = 0 /\ bytes = 0
    /\ allScopes = {}
    /\ out = NoOutput

Refuse(why) ==
    /\ phase' = "refused" /\ reason' = why
    /\ UNCHANGED <<Inputs, db, snap, opened, capScopes, capRes, cursor, bytes, allScopes, out>>

Finish(o) ==
    /\ phase' = "done" /\ out' = o
    /\ UNCHANGED <<Inputs, db, snap, opened, reason, capScopes, capRes, cursor, bytes, allScopes>>

\* src/query_command.rs::execute / src/mcp_command.rs::named_query, pure
\* src/query_command/select.rs::resolve and ::check_request.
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
       ELSE IF acctF = "bad" THEN Refuse("invalid_filter")
       ELSE IF fault = "unsupported_schema" THEN Refuse("unsupported_schema")
       ELSE /\ phase' = "open"
            /\ UNCHANGED <<Inputs, db, snap, opened, reason, capScopes, capRes, cursor,
                           bytes, allScopes, out>>

\* NativeReader::open + snapshot(): BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY.
OpenSnapshot ==
    /\ phase = "open"
    /\ IF fault = "db_unavailable" THEN Refuse("db_unavailable")
       ELSE /\ snap' = db /\ opened' = TRUE /\ phase' = "scopes"
            /\ UNCHANGED <<Inputs, db, reason, capScopes, capRes, cursor, bytes, allScopes, out>>

Src == IF FaultLiveReads THEN db ELSE snap

\* Latest root-scope outcomes of the subject in the selection, then the
\* early coverage check on observed scopes (sound: orphans only add
\* Unknown scopes).
ReadScopes ==
    /\ phase = "scopes"
    /\ LET O == Observed(Src, Subj, acctF, regF) IN
       IF ~ShellCoverageOK(O, acctF, regF) /\ ~FaultSkipCoverage
       THEN /\ capScopes' = O /\ phase' = "refused" /\ reason' = "coverage_incomplete"
            /\ UNCHANGED <<Inputs, db, snap, opened, capRes, cursor, bytes, allScopes, out>>
       ELSE /\ capScopes' = O /\ phase' = "page"
            /\ UNCHANGED <<Inputs, db, snap, opened, reason, capRes, cursor, bytes, allScopes, out>>

\* One keyset step of NativeSnapshot::page + details, filter
\* {account, region, kind} pushed into the read.  Refuse at row MaxRows+1
\* or byte MaxBytes+1; never truncate.
ReadPage ==
    /\ phase = "page"
    /\ IF fault = "snapshot_expired" THEN Refuse("snapshot_expired")
       ELSE
       LET rest == {x \in SubjectRes(Src, Subj, acctF, regF) : x.ord > cursor} IN
       IF rest = {}
       THEN /\ phase' = "capture"
            /\ UNCHANGED <<Inputs, db, snap, opened, reason, capScopes, capRes, cursor,
                           bytes, allScopes, out>>
       ELSE LET x == CHOOSE y \in rest : \A z \in rest : y.ord <= z.ord IN
            IF Cardinality(capRes) + 1 > MaxRows
            THEN IF FaultTruncate
                 THEN /\ phase' = "capture"
                      /\ UNCHANGED <<Inputs, db, snap, opened, reason, capScopes, capRes,
                                     cursor, bytes, allScopes, out>>
                 ELSE Refuse("too_many_rows")
            ELSE IF bytes + x.size > MaxBytes
            THEN Refuse("too_large")
            ELSE /\ capRes' = capRes \cup {x} /\ cursor' = x.ord
                 /\ bytes' = bytes + x.size
                 /\ UNCHANGED <<Inputs, db, snap, opened, phase, reason, capScopes,
                                allScopes, out>>

\* Pure src/query_command/capture.rs::captured_scopes, then
\* CapturedInventory::new and CapturedProjection::project.
Capture ==
    /\ phase = "capture"
    /\ allScopes' = capScopes \cup Orphans(capScopes, capRes, FaultInventScope)
    /\ phase' = "execute"
    /\ UNCHANGED <<Inputs, db, snap, opened, reason, capScopes, capRes, cursor, bytes, out>>

\* InventoryLibrary::run: coverage gate, then q03 under the budget.
Execute ==
    /\ phase = "execute"
    /\ LET rows == Eval(Ques, Published(capRes, allScopes)) IN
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

\* Other writers commit while the request runs.
DbChanges ==
    /\ phase \notin {"done", "refused"}
    /\ db' \in DbPool \ {db}
    /\ UNCHANGED <<Inputs, snap, opened, phase, reason, capScopes, capRes, cursor, bytes,
                   allScopes, out>>

Next == Select \/ OpenSnapshot \/ ReadScopes \/ ReadPage \/ Capture \/ Execute \/ DbChanges

Spec == Init /\ [][Next]_vars

---------------------------------------------------------------------------
(* Invariants.                                                             *)

Phases == {"start", "open", "scopes", "page", "capture", "execute", "done", "refused"}
AfterRead == phase \in {"capture", "execute"} \/ (phase = "done" /\ IsLibrary /\ cmd = "execute")
LibraryAnswer == phase = "done" /\ cmd = "execute" /\ IsLibrary

TypeOK ==
    /\ phase \in Phases
    /\ cmd \in {"list", "show", "execute"} /\ surface \in {"cli", "mcp"}
    /\ capRes \subseteq UNION {st.res : st \in DbPool}
    /\ cursor \in Nat /\ bytes \in Nat
    /\ opened \in BOOLEAN
    /\ db \in DbPool

\* The selector resolves exactly; an unknown id never falls back.
SelectionExact ==
    phase = "done" /\ cmd # "list" => SpecSel.ok /\ out.q = SpecSel.q

\* list shows the bundled samples and all library questions.
ListComplete == phase = "done" /\ cmd = "list" => out.ids = AllQueries

\* list and show never touch the database.
ListShowOffline == cmd \in {"list", "show"} => ~opened

\* Bundled queries work offline exactly as before.
BundledUnaffected ==
    cmd = "execute" /\ SpecSel.ok /\ SpecSel.q \in Bundled =>
        /\ ~opened
        /\ phase # "refused"
        /\ phase = "done" => out = BundledOut(SpecSel.q, budget)

\* Everything the answer is built from comes from the one snapshot.
OneSnapshot ==
    /\ phase \in {"page", "capture", "execute"} \/ LibraryAnswer =>
          capScopes = Observed(snap, Subj, acctF, regF)
    /\ capRes \subseteq SubjectRes(snap, Subj, acctF, regF)

\* No silent truncation of the capture: once reading ends, every stored row
\* of the selection was read, within the bounds.
NoTruncation ==
    AfterRead =>
        /\ capRes = SubjectRes(snap, Subj, acctF, regF)
        /\ Cardinality(capRes) <= MaxRows
        /\ bytes = SumSize(capRes) /\ bytes <= MaxBytes

\* Coverage is never invented: the scopes handed to the library are exactly
\* the honest mapping of stored observations.
CoverageHonest ==
    phase = "execute" \/ LibraryAnswer => allScopes = TrueScopes(snap, Subj, acctF, regF)

\* Never answer when coverage for the requested filter is incomplete.
NeverAnswerIncomplete ==
    LibraryAnswer => CoverageOK(TrueScopes(snap, Subj, acctF, regF), acctF, regF)

\* A library answer is complete, within its budget, and never a truncated prefix.
NoTruncatedComplete ==
    LibraryAnswer =>
        /\ out.status = "complete"
        /\ out.rows = Eval(Ques, Published(capRes, allScopes))
        /\ Cardinality(out.rows) <= budget

\* Rows equal the spec-level evaluation of the query over the snapshot.
RowsMatchSpec ==
    LibraryAnswer => out.rows = Eval(Ques, SubjectRes(snap, Subj, acctF, regF))

\* Output only on success; a refusal writes nothing.
OutputOnlyWhenDone ==
    /\ out.written <=> (phase = "done")
    /\ phase = "refused" => out = NoOutput

\* Refuse with exactly the reason the inputs and snapshot determine; answer
\* with the deterministic expected output (a function of inputs and snapshot,
\* independent of later database changes).
AcceptanceExact ==
    /\ phase = "refused" => reason = ExpectedReason
    /\ phase = "done" => ExpectedReason = "none" /\ out = Expected

---------------------------------------------------------------------------
(* Reachability witnesses (each must be violated).                         *)

NotReachedRefusal == ~(phase = "refused" /\ reason = WitnessReason)

\* A complete two-account library answer while the database changed after
\* the snapshot.
NotReachedIsolatedAnswer ==
    ~(LibraryAnswer /\ db # snap /\ Cardinality({x.a : x \in capRes}) = 2)

\* A complete answer with no rows from a complete scope (an honest zero).
NotReachedHonestZero == ~(LibraryAnswer /\ out.rows = {} /\ capRes = {})

\* A filtered answer while another scope of the subject is incomplete.
NotReachedFilteredAnswer ==
    ~(LibraryAnswer /\ (acctF # "" \/ regF # "")
      /\ ~CoverageOK(TrueScopes(snap, Subj, "", ""), "", ""))

\* The library gate refuses for a stored resource in an unobserved scope
\* after the observed scopes all passed the early check.
NotReachedOrphanRefusal ==
    ~(phase = "refused" /\ reason = "coverage_incomplete"
      /\ \E sc \in allScopes : sc[3] = "missing")

\* An MCP library answer.
NotReachedMcpAnswer == ~(LibraryAnswer /\ surface = "mcp")

\* by_state with a NULL group and an excluded unobserved state.
NotReachedStateGroups ==
    ~(LibraryAnswer /\ Ques = "by_state"
      /\ \E g \in out.rows : g[3] = "NULL"
      /\ \E x \in capRes : ~StateObserved(x))

\* A bundled answer without --database-env.
NotReachedBundledOffline ==
    ~(phase = "done" /\ cmd = "execute" /\ IsBundled /\ ~useDb /\ surface = "cli")

=============================================================================
