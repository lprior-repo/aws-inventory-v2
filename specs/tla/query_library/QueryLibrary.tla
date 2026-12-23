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
(* snapshot: the stored catalog digest is checked, then every page of the  *)
(* new `latest_scope_outcomes` read for the subject's root enumeration     *)
(* plans (one row per stored root scope key with its latest outcome), then *)
(* the subject's stored resources (keyset pages; the account/region filter *)
(* is pushed into both reads).  The shell refuses rather than truncate at  *)
(* the capture bounds, folds the root-scope rows into one CapturedScope    *)
(* per (account, region) (a planned root key with no row is                *)
(* Unknown(MissingScope), never Complete), adds Unknown(MissingScope) for  *)
(* a stored resource in an account/region with no observed root scope,     *)
(* marks every resource's detail Missing(NotCaptured) (no stored detail    *)
(* evidence exists), and runs InventoryLibrary::run, whose coverage gate   *)
(* refuses an incomplete selection.  A q03 `Truncated` outcome is a        *)
(* refusal, never output.  Output is rendered once, after every check.     *)
(*                                                                         *)
(* Abstractions                                                            *)
(*  - A store version is the committed PostgreSQL state the command could  *)
(*    see: resources (projected state; `stale` marks a row that a later    *)
(*    complete scope no longer listed but the engine has not yet deleted)  *)
(*    and the latest outcome of every stored root scope key (`keys`; the   *)
(*    SQL picks "latest" with latest_scope_observation's ordering, which   *)
(*    is a Rust differential test, not modelled here).  Other writers      *)
(*    switch the live version at any time (`DbChanges`).                   *)
(*  - RootKeys are the root scope keys the catalog plans for a subject in  *)
(*    one account/region (one per root enumeration plan and branch).       *)
(*  - A resource's `ord` is its ResourceKey order; keyset pages read one   *)
(*    resource per step in that order.  The scope read is one step: all    *)
(*    of its pages are read in the same snapshot before any resource.      *)
(*  - Caps: MaxRows / MaxBytes / MaxScopes stand for                       *)
(*    MAX_CAPTURED_RESOURCES / MAX_CAPTURED_BYTES / MAX_CAPTURED_SCOPES    *)
(*    (16,384 / 64 MiB / 16,384); the output cap is the q03 budget's       *)
(*    max_rows (10,000 on the CLI, the client's ToolBudget on MCP).        *)
(*    `size` stands for the bytes validate_capture_bytes charges for a     *)
(*    resource (key + record); ScopeBytes for each CapturedScope.          *)
(*  - Query results are sets; ORDER BY and rendering are deterministic     *)
(*    functions of the set and are checked in Rust, not here.              *)
(***************************************************************************)
EXTENDS Integers, FiniteSets, TLC

CONSTANTS
    Accounts, Regions, Subjects,   \* identifiers in the bounded model
    RootKeys,         \* root scope keys planned per (account, region, subject)
    Bundled,          \* bundled sample queries (q08: Q1, Q2), as <<"bundled", id>>
    BundledRows,      \* [Bundled -> Nat]: rows each sample query returns
    SelPool,          \* selectors explored (substituted from this module)
    DbPool,           \* store versions (substituted from this module)
    Faults,           \* environment faults explored
    AccountFilters,   \* --account values: "" (absent), ids, "bad" (unparsable)
    RegionFilters,    \* --region values: "" (absent), ids, "bad" (unparsable)
    McpBudgets,       \* client max_rows values for MCP
    Surfaces,         \* subset of {"cli", "mcp"}
    Commands,         \* subset of {"list", "show", "execute"}
    MaxRows,          \* stands for MAX_CAPTURED_RESOURCES = q03::MAX_INPUT_ROWS (16,384)
    MaxBytes,         \* stands for MAX_CAPTURED_BYTES = q03::MAX_WORK_BYTES (64 MiB)
    MaxScopes,        \* stands for MAX_CAPTURED_SCOPES (16,384): scope rows read, scopes captured
    ScopeBytes,       \* bytes validate_capture_bytes charges per CapturedScope
    MaxOutCli,        \* stands for q03::MAX_OUTPUT_ROWS (10,000)
    \* Regression switches; all FALSE in positive configurations.
    FaultLiveReads,        \* each read uses the live database, not the snapshot
    FaultTruncate,         \* stop reading resources at the row cap and answer anyway
    FaultScopeCap,         \* past the scope cap, keep only the first page and go on
    FaultFoldIgnoresMissingKey, \* a planned root key with no row is not MissingScope
    FaultInventScope,      \* an unobserved account/region scope is called Complete
    FaultSkipCoverage,     \* the coverage checks are skipped
    FaultAcceptTruncated,  \* a q03 Truncated outcome is printed as complete
    FaultEmptyBindAsValue, \* an absent filter is passed as Some("") to the gate
    FaultResolveFallback,  \* an unknown id resolves to some library query
    FaultBundledNeedsDb,   \* bundled queries require --database-env
    FaultListBundledOnly,  \* list shows only the bundled samples
    FaultAssumeDetail,     \* every resource's detail is called Complete
    FaultDropStale,        \* stale rows are filtered out of the resource read
    WitnessReason          \* refusal reason targeted by a reachability witness

Questions == {"ids", "by_account", "by_region", "by_state", "missing"}
Library == Subjects \X Questions
AllQueries == Bundled \cup Library

ASSUME Bundled \cap Library = {}   \* Q1, Q2 vs Q11..Q205; distinct names too
ASSUME "bundled" \notin Subjects
ASSUME BundledRows \in [Bundled -> Nat]
ASSUME RootKeys = {"k1", "k2"}     \* the store versions below use these two
ASSUME MaxRows \in Nat \ {0} /\ MaxBytes \in Nat \ {0} /\ MaxOutCli \in Nat \ {0}
ASSUME MaxScopes \in Nat \ {0} /\ ScopeBytes \in Nat
ASSUME McpBudgets \subseteq 1..MaxOutCli  \* q03::QueryBudget::validate caps max_rows

VARIABLES
    cmd, surface, sel, useDb, acctF, regF, fault, budget,  \* inputs
    db,        \* live store version (environment)
    snap,      \* the one snapshot the command opened, or NoStore
    opened,    \* a database snapshot was opened
    phase, reason,
    scopeRows, \* root scope rows read for the selection
    capScopes, \* observed scopes folded from scopeRows
    capRes,    \* resources read so far
    cursor,    \* keyset cursor: ord of the last resource read
    bytes,     \* resource bytes read so far
    allScopes, \* CapturedScope set handed to the library
    capDet,    \* CapturedDetail given to every resource: "missing" or "complete"
    out        \* the response written, or NoOutput

vars == <<cmd, surface, sel, useDb, acctF, regF, fault, budget, db, snap, opened,
          phase, reason, scopeRows, capScopes, capRes, cursor, bytes, allScopes, capDet, out>>
Inputs == <<cmd, surface, sel, useDb, acctF, regF, fault, budget>>
Reads == <<scopeRows, capScopes, capRes, cursor, bytes, allScopes, capDet>>

NoOutput == [written |-> FALSE]
NoStore == [res |-> {}, keys |-> {}]

---------------------------------------------------------------------------
(* Resources, store versions and selectors used by the configurations.    *)

\* st: projected state text or "absent"; stale: a later complete scope no
\* longer listed it (resource_scopes.missing_complete > 0), not yet deleted.
Res(ord, a, r, s, id, st, stale, size) ==
    [ord |-> ord, a |-> a, r |-> r, s |-> s, id |-> id, st |-> st, stale |-> stale,
     size |-> size]

\* The latest outcome of one stored root scope key ("failed" stands for
\* failed, inaccessible, unsupported and unobserved).
Key(a, r, s, k, o) == [a |-> a, r |-> r, s |-> s, k |-> k, o |-> o]

\* C: every planned root key complete.  P: "k1" partial, "k2" complete.
\* H: only "k1" stored (complete); "k2" has no observation.
Keys(C, P, H) ==
    {Key(p[1], p[2], p[3], k, "complete") : p \in C, k \in {"k1", "k2"}}
    \cup {Key(p[1], p[2], p[3], "k1", "partial") : p \in P}
    \cup {Key(p[1], p[2], p[3], "k2", "complete") : p \in P}
    \cup {Key(p[1], p[2], p[3], "k1", "complete") : p \in H}
Store(res, C, P, H) == [res |-> res, keys |-> Keys(C, P, H)]

R1 == Res(1, "a1", "r1", "s1", "i1", "running", FALSE, 1)
R2 == Res(2, "a1", "r1", "s2", "q1", "fifo", FALSE, 1)       \* other subject
R3 == Res(3, "a1", "r2", "s1", "i3", "absent", FALSE, 1)     \* unobserved region in V3
R4 == Res(4, "a2", "r1", "s1", "i2", "stopped", FALSE, 1)
R5 == Res(5, "a2", "r1", "s1", "i5", "absent", FALSE, 2)
R7 == Res(7, "a1", "r1", "s1", "i7", "running", TRUE, 1)     \* stale

\* V1: two accounts, everything complete.
V1 == Store({R1, R2, R4}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {}, {})
\* V2: a2's latest root scope is partial.
V2 == Store({R1, R2, R4}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>}, {<<"a2","r1","s1">>}, {})
\* V3: a stored s1 resource in (a1, r2), where no s1 root scope was observed.
V3 == Store({R1, R3, R4}, {<<"a1","r1","s1">>, <<"a2","r1","s1">>}, {}, {})
\* V4: complete scope with no resources (an honest zero); s2 never observed.
V4 == Store({}, {<<"a1","r1","s1">>}, {}, {})
\* V5: four s1 rows, a two-unit record, an absent state, a stale row;
\* everything complete.
V5 == Store({R1, R4, R5, R7}, {<<"a1","r1","s1">>, <<"a2","r1","s1">>}, {}, {})
\* V6: (a2, r1) has a row for only one of its two planned root keys.
V6 == Store({R1, R4}, {<<"a1","r1","s1">>}, {}, {<<"a2","r1","s1">>})
\* V7: (a2, r1) is partial and holds no resource.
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

\* q08 bundled table: two rows for each sample query.
BundledDef == {B1, B2}
BundledRowsDef == [q \in BundledDef |-> 2]

---------------------------------------------------------------------------
(* Pure functions (the specification the Rust must refine).               *)

\* Selector resolution over bundled + library names and ids
\* (q08::classify_selector over the union).  CLI: a known name first, then a
\* `Q`-prefixed selector parsed as a canonical id.  MCP: `query_id` only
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

\* AccountId::parse / Region::parse fail (an explicitly empty value included).
BadFilter == acctF = "bad" \/ regF = "bad"

\* SQL filter: "" binds as no filter.
Match(x, af, rf) == (af = "" \/ x.a = af) /\ (rf = "" \/ x.r = rf)

\* The stored resources of subject s in the selection, in one store version.
SubjectRes(st, s, af, rf) == {x \in st.res : x.s = s /\ Match(x, af, rf)}
\* What the shell's resource read returns (differs only under the regression).
ReadRes(st, s, af, rf) ==
    {x \in SubjectRes(st, s, af, rf) : ~(FaultDropStale /\ x.stale)}

\* latest_scope_outcomes for the subject's root plans, filter pushed down.
SubjectKeys(st, s, af, rf) == {k \in st.keys : k.s = s /\ Match(k, af, rf)}

\* Pure captured_coverage: fold the root-key rows of one (account, region).
\* A planned root key with no row is MissingScope; else any partial is
\* Partial; else any other non-complete outcome is Failed; else Complete.
FoldWith(rows, a, r, ignoreMissing) ==
    LET R == {k \in rows : k.a = a /\ k.r = r} IN
    IF ~ignoreMissing /\ {k.k : k \in R} # RootKeys THEN "missing"
    ELSE IF \E k \in R : k.o = "partial" THEN "partial"
    ELSE IF \E k \in R : k.o # "complete" THEN "failed"
    ELSE "complete"

\* Observed scopes <<a, r, status>>: one per account/region with any row.
FoldScopes(rows, ignoreMissing) ==
    {<<p[1], p[2], FoldWith(rows, p[1], p[2], ignoreMissing)>> :
        p \in {<<k.a, k.r>> : k \in rows}}

Observed(st, s, af, rf) == FoldScopes(SubjectKeys(st, s, af, rf), FALSE)

\* A stored resource whose (account, region) has no observed root scope gets
\* CapturedCoverage::Unknown(MissingScope); the regression calls it Complete.
Orphans(scopes, res, invent) ==
    {<<x.a, x.r, IF invent THEN "complete" ELSE "missing">> :
        x \in {y \in res : ~\E sc \in scopes : sc[1] = y.a /\ sc[2] = y.r}}

\* The honest CapturedScope set for a store version.
TrueScopes(st, s, af, rf) ==
    LET O == Observed(st, s, af, rf) IN O \cup Orphans(O, SubjectRes(st, s, af, rf), FALSE)

\* Coverage-gate filter as passed to InventoryLibrary::run: None for an
\* absent filter.  Some("") matches no scope (decision_core optional match).
GateMatch(a, r, af, rf, emptyAsValue) ==
    LET am == IF af = "" THEN ~emptyAsValue ELSE a = af
        rm == IF rf = "" THEN ~emptyAsValue ELSE r = rf
    IN am /\ rm

Matching(S, af, rf, emptyAsValue) == {sc \in S : GateMatch(sc[1], sc[2], af, rf, emptyAsValue)}

\* coverage_complete_by_scopes: some matching scope, and all complete.
\* Empty selections are not zero.
CoverageOKWith(S, af, rf, emptyAsValue) ==
    LET M == Matching(S, af, rf, emptyAsValue) IN
    M # {} /\ \A sc \in M : sc[3] = "complete"
CoverageOK(S, af, rf) == CoverageOKWith(S, af, rf, FALSE)
ShellCoverageOK(S, af, rf) == CoverageOKWith(S, af, rf, FaultEmptyBindAsValue)

\* CapturedProjection publishes only rows whose scope is complete.
Published(res, S) == {x \in res : <<x.a, x.r, "complete">> \in S}

\* StateProjection (Text extractor, absent groupable): an absent value is
\* observed only when detail capture is complete, and then groups as NULL.
StateObserved(x, det) == x.st # "absent" \/ det = "complete"
StateVal(x) == IF x.st = "absent" THEN "NULL" ELSE x.st

\* The five library questions over published rows of one subject, given the
\* CapturedDetail every resource carries.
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

\* No detail evidence is stored, so every resource is Missing(NotCaptured).
SpecDetail == "missing"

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

\* validate_capture_bytes: resource bytes plus every captured scope.
CaptureBytes(b, S) == b + ScopeBytes * Cardinality(S)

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
    /\ scopeRows = {} /\ capScopes = {} /\ capRes = {} /\ cursor = 0 /\ bytes = 0
    /\ allScopes = {} /\ capDet = "none"
    /\ out = NoOutput

Refuse(why) ==
    /\ phase' = "refused" /\ reason' = why
    /\ UNCHANGED <<Inputs, db, snap, opened, Reads, out>>

Finish(o) ==
    /\ phase' = "done" /\ out' = o
    /\ UNCHANGED <<Inputs, db, snap, opened, reason, Reads>>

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
       ELSE IF BadFilter THEN Refuse("invalid_filter")
       ELSE IF fault = "unsupported_schema" THEN Refuse("unsupported_schema")
       ELSE /\ phase' = "open"
            /\ UNCHANGED <<Inputs, db, snap, opened, reason, Reads, out>>

\* NativeReader::open + snapshot(): BEGIN ISOLATION LEVEL REPEATABLE READ
\* READ ONLY; then the stored catalog digest (NativeReadContract) must equal
\* the digest of the catalog whose schemas decode the records.
OpenSnapshot ==
    /\ phase = "open"
    /\ IF fault = "db_unavailable" THEN Refuse("db_unavailable")
       ELSE /\ snap' = db /\ opened' = TRUE
            /\ IF fault = "catalog_mismatch"
               THEN phase' = "refused" /\ reason' = "catalog_mismatch"
               ELSE phase' = "scopes" /\ reason' = reason
            /\ UNCHANGED <<Inputs, db, Reads, out>>

Src == IF FaultLiveReads THEN db ELSE snap

\* Every page of latest_scope_outcomes (root keys of the subject's root
\* enumeration plans, filter pushed down), refused at row MaxScopes + 1;
\* pure fold; then the early coverage check on observed scopes (sound:
\* orphans only add Unknown scopes).  No matching observed scope is
\* `not_swept`.  The regression keeps only the first page (account "a1").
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

\* One keyset step of NativeSnapshot::page + details, filter
\* {account, region, kind} pushed into the read.  Refuse at row MaxRows+1
\* or byte MaxBytes+1; never truncate.  Stale rows are read like any other.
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

\* Pure src/query_command/capture.rs::captured_scopes and the constant
\* CapturedDetail, then CapturedInventory::new (Limit -> too_many_scopes or
\* too_large) and CapturedProjection::project.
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

\* InventoryLibrary::run: coverage gate, then q03 under the budget.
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

\* Other writers commit while the request runs.
DbChanges ==
    /\ phase \notin {"done", "refused"}
    /\ db' \in DbPool \ {db}
    /\ UNCHANGED <<Inputs, snap, opened, phase, reason, Reads, out>>

Next == Select \/ OpenSnapshot \/ ReadScopes \/ ReadPage \/ Capture \/ Execute \/ DbChanges

Spec == Init /\ [][Next]_vars

---------------------------------------------------------------------------
(* Invariants.                                                             *)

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
    /\ scopeRows \subseteq SubjectKeys(snap, Subj, acctF, regF)
    /\ capRes \subseteq SubjectRes(snap, Subj, acctF, regF)

\* No silent truncation of either read: once a read ends, every stored row
\* of the selection was read, within the bounds.
NoTruncation ==
    /\ AfterScopes =>
        /\ scopeRows = SubjectKeys(snap, Subj, acctF, regF)
        /\ Cardinality(scopeRows) <= MaxScopes
    /\ AfterRead =>
        /\ capRes = SubjectRes(snap, Subj, acctF, regF)
        /\ Cardinality(capRes) <= MaxRows
        /\ bytes = SumSize(capRes) /\ bytes <= MaxBytes

\* Coverage is never invented: the scopes handed to the library are exactly
\* the honest fold of stored observations plus MissingScope orphans.
CoverageHonest ==
    phase = "execute" \/ LibraryAnswer => allScopes = TrueScopes(snap, Subj, acctF, regF)

\* Detail completeness is never invented: no stored evidence exists.
DetailNeverInvented ==
    phase = "execute" \/ LibraryAnswer => capDet = SpecDetail

\* Never answer when coverage for the requested filter is incomplete.
NeverAnswerIncomplete ==
    LibraryAnswer => CoverageOK(TrueScopes(snap, Subj, acctF, regF), acctF, regF)

\* A library answer is complete, within its budget, and never a truncated prefix.
NoTruncatedComplete ==
    LibraryAnswer =>
        /\ out.status = "complete"
        /\ out.rows = Eval(Ques, Published(capRes, allScopes), capDet)
        /\ Cardinality(out.rows) <= budget

\* Rows equal the spec-level evaluation of the question over the snapshot,
\* stale rows included, and the answer names the scopes it covers.
RowsMatchSpec ==
    LibraryAnswer =>
        /\ out.rows = Eval(Ques, SubjectRes(snap, Subj, acctF, regF), SpecDetail)
        /\ out.scopes = TrueScopes(snap, Subj, acctF, regF)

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

\* The early check refuses an account/region missing a planned root key.
NotReachedMissingKeyRefusal ==
    ~(phase = "refused" /\ reason = "coverage_incomplete"
      /\ \E sc \in capScopes : sc[3] = "missing")

\* CapturedInventory::new's byte bound refuses after the resource read passed.
NotReachedCaptureTooLarge ==
    ~(phase = "refused" /\ reason = "too_large" /\ allScopes # {})

\* An MCP library answer.
NotReachedMcpAnswer == ~(LibraryAnswer /\ surface = "mcp")

\* A non-empty by_state answer that leaves out a resource whose state is
\* absent (its detail capture is not known to be complete).
NotReachedStateGroups ==
    ~(LibraryAnswer /\ Ques = "by_state" /\ out.rows # {}
      /\ \E x \in capRes : x.st = "absent")

\* missing_details lists every resource of a non-empty answer.
NotReachedMissingDetails ==
    ~(LibraryAnswer /\ Ques = "missing" /\ capRes # {}
      /\ Cardinality(out.rows) = Cardinality(capRes))

\* An identifiers answer that includes a stale row.
NotReachedStaleAnswer ==
    ~(LibraryAnswer /\ Ques = "ids" /\ \E x \in capRes : x.stale)

\* A bundled answer without --database-env.
NotReachedBundledOffline ==
    ~(phase = "done" /\ cmd = "execute" /\ IsBundled /\ ~useDb /\ surface = "cli")

=============================================================================
