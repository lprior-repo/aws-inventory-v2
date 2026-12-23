---------------------------- MODULE ClientReport ----------------------------
(***************************************************************************)
(* `aws-inventory report --format json|csv|pdf --output PATH               *)
(*      --catalog PATH                                                     *)
(*      (--database-env NAME | --history-dir DIR --as-of-local-ms MS)      *)
(*      [--account ID] [--cur-dir DIR --period YYYY-MM] [--query ID]...`   *)
(*                                                                         *)
(* One run.  The report is built from ONE inventory source: either one     *)
(* `REPEATABLE READ READ ONLY` PostgreSQL snapshot, or the one `.snap`     *)
(* file the history index selects as of a time (the snapshot writer's      *)
(* output).  Every resource, scope outcome, query answer and cost          *)
(* candidate verdict comes from that source.  The optional cost section is *)
(* the cost command's pure pipeline output; its candidate join runs        *)
(* against every resource of the same source (not a second database read, *)
(* and not only the --account selection).  Optional named library queries  *)
(* are answered only under the query library's coverage rule and          *)
(* otherwise appear as withheld with a deterministic reason; they need a  *)
(* database source (a `.snap` has no NativeReadContract).  The report     *)
(* is checked against every bound before anything is written; a bound is  *)
(* a refusal, never a truncation.  The output is staged under a private    *)
(* name, fsynced, renamed with RENAME_NOREPLACE (never replacing an        *)
(* existing entry) and the directory is fsynced before success is          *)
(* reported.  A refusal leaves no output.                                  *)
(*                                                                         *)
(* Abstractions                                                            *)
(*  - A store is the committed inventory a reader could see: resources     *)
(*    (account, region, subject, id, estate disposition from               *)
(*    classify_estate_report) and the latest root-scope outcome per        *)
(*    (account, region, subject), folded over the subject's planned root   *)
(*    operations: "complete", "partial" (any stored non-complete outcome), *)
(*    "gap" (a planned root operation with no stored outcome) or "none".   *)
(*    The live database and the `.snap` directory change while the         *)
(*    command runs (DbChanges, DirPublish).                                *)
(*  - A bill line is (row, currency, usage account, amount, candidate key);*)
(*    the cost pipeline (specs/tla/cost_command) is abstracted to its      *)
(*    per-currency and per-account totals and its candidate counts.  Any   *)
(*    refusal of the cost command is one `cost_refused`.                   *)
(*  - The three formats carry the same content (README: per-format         *)
(*    mapping); they differ only in their byte/page caps, abstracted as    *)
(*    `Cap[fmt]` over a size measure.  Encoding is checked in Rust.        *)
(*  - The CSV bundle (a directory) is published like a single file: staged *)
(*    privately, synced, one no-replace rename, parent fsync.              *)
(***************************************************************************)
EXTENDS Integers, FiniteSets, TLC

CONSTANTS
    Accounts, Regions, Subjects,
    Formats,         \* subset of {"json", "csv", "pdf"}
    SrcKinds,        \* subset of {"db", "snap"}
    AccountFilters,  \* --account: "" (none) or an account id
    QuerySets,       \* --query sets explored (each a set of queries)
    CurPool,         \* cost inputs explored (substituted)
    DbPool,          \* live database versions (substituted)
    SnapDirs,        \* initial history directories (substituted)
    NewSnaps,        \* stores the snapshot writer may publish meanwhile
    AsOf,            \* --as-of-local-ms
    MaxTime,         \* latest file time the writer may publish
    Faults,          \* one environment fault per run
    PreTargets,      \* "absent" or "other": what --output names at start
    Squatter,        \* another process may create --output during the run
    Crashes,         \* crash budget (kill or power loss)
    MaxQueries,      \* stands for 16 (q07 catalog bound)
    MaxSource,       \* stands for the 16,384-resource read bound
    MaxScopes,       \* stands for 4,096: root-scope rows read for the selection,
                     \* and section scopes (MAX_SCOPE_OUTCOMES)
    MaxSection,      \* stands for MAX_RESOURCE_COVERAGE = 4,096
    MaxQueryRows,    \* stands for q03::MAX_OUTPUT_ROWS = 10,000
    Cap,             \* [Formats -> Nat]: JSON 16 MiB, CSV 64 MiB, PDF 64 pages / 2 MiB
    Variant,         \* "spec" or one negative-control mutation (README)
    Probe            \* refusal reason targeted by a reachability witness

ASSUME Formats \subseteq {"json", "csv", "pdf"} /\ SrcKinds \subseteq {"db", "snap"}
ASSUME \A f \in Formats : Cap[f] \in Nat
ASSUME MaxSection <= MaxSource

Questions == {"by_account", "by_region"}
ValidQueries == Subjects \X Questions

VARIABLES
    fmt, srcKind, acctF, qs, cur, fault,  \* inputs
    db,        \* live database version (environment)
    dir,       \* visible `.snap` files: set of [t, st] (environment)
    snap,      \* the one source opened: a store, or NoStore
    read,      \* the store records and scopes were read from
    qsrc,      \* the store the query capture was read from
    sel,       \* resources of the --account selection
    answers,   \* query entries <<query, status, rows, reason>>
    cost,      \* cost section
    content,   \* rendered report content
    phase, reason,
    staged,    \* private staging entry: "none" or "written"
    synced,    \* staged (or in-place) bytes fsynced
    target,    \* what --output names now
    dtarget,   \* what --output names after power loss (durable)
    pending,   \* what a not-yet-durable rename would leave after power loss
    squatted,  \* another process created --output during the run
    crashes

vars == <<fmt, srcKind, acctF, qs, cur, fault, db, dir, snap, read, qsrc, sel, answers,
          cost, content, phase, reason, staged, synced, target, dtarget, pending,
          squatted, crashes>>
Inputs == <<fmt, srcKind, acctF, qs, cur, fault>>

---------------------------------------------------------------------------
(* Stores, files, bill inputs.                                             *)

\* d: estate disposition (classify_estate_report): deployed, excluded,
\* unknown, unreadable.
Res(a, r, s, id, d) == [a |-> a, r |-> r, s |-> s, id |-> id, d |-> d]

Obs(C, P, G) == [k \in Accounts \X Regions \X Subjects |->
                IF k \in C THEN "complete" ELSE IF k \in P THEN "partial"
                ELSE IF k \in G THEN "gap" ELSE "none"]
StoreG(id, res, C, P, G) == [id |-> id, res |-> res, obs |-> Obs(C, P, G)]
Store(id, res, C, P) == StoreG(id, res, C, P, {})
NoStore == Store("none", {}, {}, {})

R1 == Res("a1", "r1", "s1", "i1", "deployed")
R2 == Res("a1", "r1", "s2", "q1", "excluded")
R3 == Res("a2", "r1", "s1", "i2", "deployed")
R4 == Res("a2", "r1", "s1", "i4", "unknown")
R5 == Res("a1", "r2", "s1", "i5", "unreadable")
R6 == Res("a1", "r1", "s1", "i6", "deployed")
R7 == Res("a2", "r1", "s2", "q7", "excluded")

\* S1: two accounts, everything classified and complete.
S1 == Store("S1", {R1, R2, R3}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {})
\* S2: a2's s1 scope is partial and holds an unclassified resource; s2 complete.
S2 == Store("S2", {R1, R2, R4}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>}, {<<"a2","r1","s1">>})
\* S3: an unreadable resource in (a1, r2), where s1 was never observed.
S3 == Store("S3", {R1, R5}, {<<"a1","r1","s1">>}, {})
\* S4: no resources; a1's scope complete (an honest zero), a2's partial.
S4 == Store("S4", {}, {<<"a1","r1","s1">>}, {<<"a2","r1","s2">>})
\* S5: nothing stored, nothing observed.
S5 == Store("S5", {}, {}, {})
\* S6: four resources: one account over the section bound unless filtered.
S6 == Store("S6", {R1, R2, R3, R6}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {})
\* S7: five resources: over the source read bound.
S7 == Store("S7", {R1, R2, R3, R6, R7},
            {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>, <<"a2","r1","s2">>}, {})

\* S8: one resource and four observed scopes: over the scope bound.
S8 == Store("S8", {R1}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>, <<"a2","r1","s2">>}, {})

\* S9: a1's s1 has a planned root operation with no stored outcome (a gap);
\* a2's s1 is complete.
S9 == StoreG("S9", {R1, R3}, {<<"a2","r1","s1">>}, {}, {<<"a1","r1","s1">>})
\* S10: three observed scopes (within the read bound) plus an orphan
\* (R5 in an unobserved (a1, r2, s1)): four section scopes unless filtered.
S10 == Store("S10", {R1, R5}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {})

File(t, st) == [t |-> t, st |-> st]

\* Bill lines: row, currency, usage account, amount, candidate key
\* (normalize_cur_line: <<account, region, id>>, or "none").
L(row, c, a, amt, key) == [row |-> row, cur |-> c, a |-> a, amt |-> amt, key |-> key]
NoKey == <<"none", "none", "none">>
L1 == L(1, "USD", "a1", 3, <<"a1", "r1", "i1">>)
L2 == L(2, "USD", "a2", 2, <<"a2", "r1", "i2">>)
L3 == L(3, "EUR", "a1", 1, NoKey)
NoCur == [given |-> FALSE, ok |-> TRUE, lines |-> {}]
C1 == [given |-> TRUE, ok |-> TRUE, lines |-> {L1, L2, L3}]
CBad == [given |-> TRUE, ok |-> FALSE, lines |-> {}]

Q1 == <<"s1", "by_account">>
Q2 == <<"s2", "by_region">>
Q3 == <<"s1", "by_region">>
QBad == <<"bad", "by_account">>  \* bundled sample, unknown or non-canonical id

\* Pools used by the configurations.
DbMain   == {S1, S2, S3, S4, S5, S6, S7, S8, S9, S10}
DbSmall  == {S1, S2}
DbS4     == {S4}
DbS9     == {S9}
DbS6     == {S6}
DirsMain == {{}, {File(1, S2)}, {File(1, S1), File(3, S2)}}
DirsOne  == {{File(1, S1)}}
DirsFaults == {{}, {File(1, S1)}}
NewMain  == {S1}
QsOne    == {{}}
QsMain   == {{}, {Q1, Q2}}
QsAll    == {{}, {Q1}, {Q1, Q2}, {Q1, Q2, Q3}, {QBad}}
CurMain  == {NoCur, C1, CBad}
CurOne   == {C1}
CapMain  == [f \in {"json", "csv", "pdf"} |-> IF f = "pdf" THEN 4 ELSE 9]

---------------------------------------------------------------------------
(* Pure functions (the specification the Rust must refine).               *)

Terminal == {"done", "refused", "indeterminate", "crashed"}

Filter(res, af) == {x \in res : af = "" \/ x.a = af}
Keys(res) == {<<x.a, x.r, x.id>> : x \in res}

\* Section scopes: every observed root scope of the selection, a gap (a
\* planned root operation without a stored outcome) as Unobserved, plus an
\* Unobserved scope for each (account, region, subject) that holds a stored
\* resource but has no observation (never called complete).  The spec fold
\* (SpecSecScopes) is what the invariants check; the fold the run uses
\* (SecScopes) differs only under the observed_only mutation, which reads
\* only stored outcomes and so calls a gap complete.
ScopeState(v) == IF v = "gap" THEN "missing" ELSE v
RunScopeState(v) == IF v = "gap" /\ Variant = "observed_only" THEN "complete" ELSE ScopeState(v)
SelObserved(st, af) ==
    {j \in Accounts \X Regions \X Subjects : st.obs[j] # "none" /\ (af = "" \/ j[1] = af)}
Orphans3(st, af) ==
    {<<x.a, x.r, x.s, "missing">> : x \in {y \in Filter(st.res, af) : st.obs[<<y.a, y.r, y.s>>] = "none"}}
SpecSecScopes(st, af) ==
    {<<k[1], k[2], k[3], ScopeState(st.obs[k])>> : k \in SelObserved(st, af)} \cup Orphans3(st, af)
SecScopes(st, af) ==
    {<<k[1], k[2], k[3], RunScopeState(st.obs[k])>> : k \in SelObserved(st, af)} \cup Orphans3(st, af)

Count(res, d) == Cardinality({x \in res : x.d = d})

\* Estate counts; under the mutation an unknown resource is counted excluded.
Counts(res) ==
    IF Variant = "unknown_as_excluded"
    THEN [deployed |-> Count(res, "deployed"),
          excluded |-> Count(res, "excluded") + Count(res, "unknown"),
          unknown |-> 0, unreadable |-> Count(res, "unreadable")]
    ELSE [deployed |-> Count(res, "deployed"), excluded |-> Count(res, "excluded"),
          unknown |-> Count(res, "unknown"), unreadable |-> Count(res, "unreadable")]
Unclassified(c) == c.unknown + c.unreadable

\* Section status: complete only with every resource classified and every
\* scope of the selection complete (and at least one scope).
ScopesComplete(scopes) == scopes # {} /\ \A sc \in scopes : sc[4] = "complete"
Status(counts, scopes) ==
    IF Unclassified(counts) = 0
       /\ (Variant = "ignore_scopes" \/ ScopesComplete(scopes))
    THEN "complete" ELSE "partial"

\* Query library (specs/tla/query_library): honest scopes and the gate.
SubjectRes(st, s, af) == {x \in Filter(st.res, af) : x.s = s}
QObserved(st, s, af) ==
    {<<k[1], k[2], ScopeState(st.obs[k])>> :
        k \in {j \in Accounts \X Regions \X {s} : st.obs[j] # "none" /\ (af = "" \/ j[1] = af)}}
QOrphans(O, res) ==
    {<<x.a, x.r, "missing">> : x \in {y \in res : ~\E sc \in O : sc[1] = y.a /\ sc[2] = y.r}}
TrueScopes(st, s, af) == QObserved(st, s, af) \cup QOrphans(QObserved(st, s, af), SubjectRes(st, s, af))
CoverageOK(S, af) ==
    LET M == {sc \in S : af = "" \/ sc[1] = af} IN M # {} /\ \A sc \in M : sc[3] = "complete"
Eval(question, rows) ==
    IF question = "by_account"
    THEN {<<a, Cardinality({x \in rows : x.a = a})>> : a \in {x.a : x \in rows}}
    ELSE {<<r, Cardinality({x \in rows : x.r = r})>> : r \in {x.r : x \in rows}}

\* One report entry per requested query: answered with the full result, or
\* withheld with the reason the source determines, in the order of the
\* query command's own checks (not_swept, then coverage_incomplete).
Answer(st, q, af) ==
    LET rows == Eval(q[2], SubjectRes(st, q[1], af)) IN
    IF QObserved(st, q[1], af) = {} /\ Variant # "answer_incomplete"
    THEN <<q, "withheld", {}, "not_swept">>
    ELSE IF ~CoverageOK(TrueScopes(st, q[1], af), af) /\ Variant # "answer_incomplete"
    THEN <<q, "withheld", {}, "coverage_incomplete">>
    ELSE IF Cardinality(rows) > MaxQueryRows
    THEN IF Variant = "truncate_query"
         THEN <<q, "answered", CHOOSE T \in SUBSET rows : Cardinality(T) = MaxQueryRows, "none">>
         ELSE <<q, "withheld", {}, "result_too_large">>
    ELSE <<q, "answered", rows, "none">>

SpecAnswer(st, q, af) ==
    LET rows == Eval(q[2], SubjectRes(st, q[1], af)) IN
    IF QObserved(st, q[1], af) = {} THEN <<q, "withheld", {}, "not_swept">>
    ELSE IF ~CoverageOK(TrueScopes(st, q[1], af), af) THEN <<q, "withheld", {}, "coverage_incomplete">>
    ELSE IF Cardinality(rows) > MaxQueryRows THEN <<q, "withheld", {}, "result_too_large">>
    ELSE <<q, "answered", rows, "none">>

\* Cost pipeline output (cost_command::report::build_report), abstracted:
\* per-currency totals, per-(currency, account) totals, candidate counts.
RECURSIVE SumAmt(_)
SumAmt(S) == IF S = {} THEN 0 ELSE LET l == CHOOSE m \in S : TRUE IN l.amt + SumAmt(S \ {l})
NoCost == [given |-> FALSE, byCur |-> {}, byAcct |-> {}, matched |-> 0, unmatched |-> 0]
CostOut(c, keys) ==
    IF ~c.given THEN NoCost
    ELSE [given |-> TRUE,
          byCur |-> {<<k, SumAmt({l \in c.lines : l.cur = k})>> : k \in {l.cur : l \in c.lines}},
          byAcct |-> {<<p[1], p[2], SumAmt({l \in c.lines : l.cur = p[1] /\ l.a = p[2]})>> :
                        p \in {<<l.cur, l.a>> : l \in c.lines}},
          matched |-> Cardinality({l \in c.lines : l.key \in keys}),
          unmatched |-> Cardinality({l \in c.lines : l.key \notin keys})]

RECURSIVE SumRows(_)
SumRows(S) == IF S = {} THEN 0 ELSE LET e == CHOOSE f \in S : TRUE IN Cardinality(e[3]) + SumRows(S \ {e})

\* Size measure behind every output cap.
Size(c) == Cardinality(c.res) + SumRows(c.queries) + Cardinality(c.cost.byCur)
           + Cardinality(c.cost.byAcct)

Zero == [deployed |-> 0, excluded |-> 0, unknown |-> 0, unreadable |-> 0]
NoContent == [src |-> "none", acct |-> "", fmt |-> "none", res |-> {}, counts |-> Zero,
              status |-> "none", scopes |-> {}, cost |-> NoCost, queries |-> {}]
Entry(k, c) == [kind |-> k, c |-> c]
Absent == Entry("absent", NoContent)
Other  == Entry("other", NoContent)   \* not ours: pre-existing or created by another process
Torn   == Entry("torn", NoContent)    \* empty or partially written
Report(c) == Entry("report", c)
NoPending == Entry("none", NoContent)

\* The history index's as-of choice: the latest file at or before AsOf.
SnapAt(d) ==
    LET E == {f \in d : f.t <= AsOf} IN
    IF E = {} THEN NoStore ELSE (CHOOSE f \in E : \A g \in E : g.t <= f.t).st
MaxT(d) == IF d = {} THEN 0 ELSE (CHOOSE f \in d : \A g \in d : g.t <= f.t).t

\* The store a read uses: the opened source, or (mutation) whatever is live.
LiveSource == IF srcKind = "db" THEN db ELSE SnapAt(dir)
ReadFrom == IF Variant = "live_reads" THEN LiveSource ELSE snap

---------------------------------------------------------------------------
(* Expected behaviour, computed directly from inputs and the one source.  *)

ExpectedContent ==
    LET R == Filter(snap.res, acctF) IN
    [src |-> snap.id, acct |-> acctF, fmt |-> fmt, res |-> R,
     counts |-> [deployed |-> Count(R, "deployed"), excluded |-> Count(R, "excluded"),
                 unknown |-> Count(R, "unknown"), unreadable |-> Count(R, "unreadable")],
     status |-> IF Count(R, "unknown") + Count(R, "unreadable") = 0
                   /\ ScopesComplete(SpecSecScopes(snap, acctF)) THEN "complete" ELSE "partial",
     scopes |-> SpecSecScopes(snap, acctF),
     cost |-> CostOut(cur, Keys(snap.res)),
     queries |-> {SpecAnswer(snap, q, acctF) : q \in qs}]

\* The refusal an ordered scan of the inputs and the source gives.
ExpectedReason ==
    IF \E q \in qs : q \notin ValidQueries THEN "invalid_query"
    ELSE IF Cardinality(qs) > MaxQueries THEN "too_many_queries"
    ELSE IF srcKind = "snap" /\ qs # {} THEN "query_needs_database"
    ELSE IF target.kind = "other" /\ ~squatted THEN "output_exists"
    ELSE IF cur.given /\ ~cur.ok THEN "cost_refused"
    ELSE IF srcKind = "db" /\ fault = "db_unavailable" THEN "db_unavailable"
    ELSE IF srcKind = "snap" /\ fault = "history_invalid" THEN "history_invalid"
    ELSE IF snap = NoStore THEN "no_snapshot"
    ELSE IF srcKind = "db" /\ fault = "catalog" THEN "catalog"
    ELSE IF srcKind = "db" /\ fault = "snapshot_expired" THEN "snapshot_expired"
    ELSE IF Cardinality(snap.res) > MaxSource THEN "source_too_large"
    ELSE IF Cardinality(SelObserved(snap, acctF)) > MaxScopes THEN "too_many_scopes"
    ELSE IF Filter(snap.res, acctF) = {} /\ SpecSecScopes(snap, acctF) = {} THEN "empty_selection"
    ELSE IF Cardinality(Filter(snap.res, acctF)) > MaxSection THEN "section_too_large"
    ELSE IF Cardinality(SpecSecScopes(snap, acctF)) > MaxScopes THEN "section_too_large"
    ELSE IF qs # {} /\ fault = "query_timeout" THEN "query_timeout"
    ELSE IF Size(ExpectedContent) > Cap[fmt] THEN "output_too_large"
    ELSE IF fault = "io_failed" THEN "io_failed"
    ELSE IF squatted THEN "output_exists"
    ELSE "none"

---------------------------------------------------------------------------
(* State machine.                                                          *)

Init ==
    /\ fmt \in Formats
    /\ srcKind \in SrcKinds
    /\ acctF \in AccountFilters
    /\ qs \in QuerySets
    /\ cur \in CurPool
    /\ fault \in Faults
    /\ db \in IF srcKind = "db" THEN DbPool ELSE {CHOOSE s \in DbPool : TRUE}
    /\ dir \in IF srcKind = "snap" THEN SnapDirs ELSE {{}}
    /\ snap = NoStore /\ read = NoStore /\ qsrc = NoStore
    /\ sel = {} /\ answers = {} /\ cost = NoCost /\ content = NoContent
    /\ phase = "start" /\ reason = "none"
    /\ staged = "none" /\ synced = FALSE
    /\ target \in {IF p = "other" THEN Other ELSE Absent : p \in PreTargets}
    /\ dtarget = target
    /\ pending = NoPending
    /\ squatted = FALSE
    /\ crashes = 0

Work == <<snap, read, qsrc, sel, answers, cost, content>>
Files == <<staged, synced, target, dtarget, pending>>

Refuse(why) ==
    /\ phase' = "refused" /\ reason' = why
    /\ staged' = IF Variant = "no_cleanup" THEN staged ELSE "none"
    /\ UNCHANGED <<Inputs, db, dir, Work, synced, target, dtarget, pending, squatted, crashes>>

Goto(p) == phase' = p

InPlace == Variant \in {"direct_write", "early_create"}

\* Argument checks and the cheap --output pre-check, before any read.
\* src/report_command/args.rs::check_request (pure), src/report_command.rs::run.
Start ==
    /\ phase = "start"
    /\ IF \E q \in qs : q \notin ValidQueries THEN Refuse("invalid_query")
       ELSE IF Cardinality(qs) > MaxQueries THEN Refuse("too_many_queries")
       ELSE IF srcKind = "snap" /\ qs # {} THEN Refuse("query_needs_database")
       ELSE IF target.kind # "absent" THEN Refuse("output_exists")
       ELSE /\ Goto("cost") /\ reason' = reason
            /\ IF Variant = "early_create"
               THEN target' = Torn /\ dtarget' = Torn
               ELSE UNCHANGED <<target, dtarget>>
            /\ UNCHANGED <<Inputs, db, dir, Work, staged, synced, pending, squatted, crashes>>

\* cost_command::read_export + validate_counts + reconcile (the ledger);
\* every cost refusal refuses the report.
ReadCost ==
    /\ phase = "cost"
    /\ IF cur.given /\ ~cur.ok THEN Refuse("cost_refused")
       ELSE /\ Goto("open")
            /\ UNCHANGED <<Inputs, db, dir, Work, Files, reason, squatted, crashes>>

\* Open the one source: a REPEATABLE READ READ ONLY transaction, or the
\* as-of file of HistoryIndex::build under the --catalog identity.  Then
\* the reviewed catalog must equal --catalog.
OpenSource ==
    /\ phase = "open"
    /\ IF srcKind = "db" /\ fault = "db_unavailable" THEN Refuse("db_unavailable")
       ELSE IF srcKind = "snap" /\ fault = "history_invalid" THEN Refuse("history_invalid")
       ELSE LET s == IF srcKind = "db" THEN db ELSE SnapAt(dir) IN
            IF s = NoStore THEN Refuse("no_snapshot")
            ELSE IF srcKind = "db" /\ fault = "catalog"
            THEN /\ snap' = s /\ phase' = "refused" /\ reason' = "catalog"
                 /\ UNCHANGED <<Inputs, db, dir, read, qsrc, sel, answers, cost, content,
                                Files, squatted, crashes>>
            ELSE /\ snap' = s /\ Goto("read")
                 /\ UNCHANGED <<Inputs, db, dir, read, qsrc, sel, answers, cost, content,
                                Files, reason, squatted, crashes>>

\* Every record of the source and every root-scope outcome of the
\* --account selection, refusing above the read bounds (never stopping
\* early).  A database snapshot past its maximum age refuses
\* (NativeReadError::SnapshotExpired).
ReadSource ==
    /\ phase = "read"
    /\ LET R == ReadFrom IN
       IF srcKind = "db" /\ fault = "snapshot_expired" THEN Refuse("snapshot_expired")
       ELSE IF Cardinality(R.res) > MaxSource THEN Refuse("source_too_large")
       ELSE IF Cardinality(SelObserved(R, acctF)) > MaxScopes THEN Refuse("too_many_scopes")
       ELSE /\ read' = R /\ Goto("select")
            /\ UNCHANGED <<Inputs, db, dir, snap, qsrc, sel, answers, cost, content, Files,
                           reason, squatted, crashes>>

\* classify_estate_report over every record read, then the --account
\* selection and its section scopes; empty and over-bound selections
\* (resources or section scopes) refuse.
Select ==
    /\ phase = "select"
    /\ LET F == Filter(read.res, acctF)
           S == IF Variant = "truncate_section" /\ Cardinality(F) > MaxSection
                THEN CHOOSE T \in SUBSET F : Cardinality(T) = MaxSection ELSE F
       IN
       IF S = {} /\ SecScopes(read, acctF) = {} THEN Refuse("empty_selection")
       ELSE IF Cardinality(S) > MaxSection THEN Refuse("section_too_large")
       ELSE IF Cardinality(SecScopes(read, acctF)) > MaxScopes THEN Refuse("section_too_large")
       ELSE /\ sel' = S /\ Goto("query")
            /\ UNCHANGED <<Inputs, db, dir, snap, read, qsrc, answers, cost, content, Files,
                           reason, squatted, crashes>>

\* The query library over a capture read from the same source.
RunQueries ==
    /\ phase = "query"
    /\ IF qs # {} /\ fault = "query_timeout" THEN Refuse("query_timeout")
       ELSE LET Q == ReadFrom IN
            /\ qsrc' = Q
            /\ answers' = {Answer(Q, q, acctF) : q \in qs}
            /\ Goto("join")
            /\ UNCHANGED <<Inputs, db, dir, snap, read, sel, cost, content, Files, reason,
                           squatted, crashes>>

\* cost_command::report::verdicts + build_report: the candidate join runs
\* against every resource read from the source.
Join ==
    /\ phase = "join"
    /\ LET keys == CASE Variant = "filtered_join" -> Keys(sel)
                     [] Variant = "separate_cost_snapshot" -> Keys(LiveSource.res)
                     [] OTHER -> Keys(read.res)
       IN cost' = CostOut(cur, keys)
    /\ Goto("render")
    /\ UNCHANGED <<Inputs, db, dir, snap, read, qsrc, sel, answers, content, Files, reason,
                   squatted, crashes>>

\* Build the view and render into a buffer; a cap is a refusal.
Render ==
    /\ phase = "render"
    /\ LET k == Counts(sel)
           c == [src |-> read.id, acct |-> acctF, fmt |-> fmt, res |-> sel, counts |-> k,
                 status |-> Status(k, SecScopes(read, acctF)),
                 scopes |-> SecScopes(read, acctF), cost |-> cost, queries |-> answers]
       IN
       IF Size(c) > Cap[fmt]
       THEN IF Variant = "truncate_output"
            THEN /\ content' = [c EXCEPT !.res = {}] /\ Goto("stage")
                 /\ UNCHANGED <<Inputs, db, dir, snap, read, qsrc, sel, answers, cost, Files,
                                reason, squatted, crashes>>
            ELSE Refuse("output_too_large")
       ELSE /\ content' = c /\ Goto("stage")
            /\ UNCHANGED <<Inputs, db, dir, snap, read, qsrc, sel, answers, cost, Files,
                           reason, squatted, crashes>>

\* Write the buffer to a private O_EXCL entry in the --output parent (or,
\* under the mutations, into --output itself).
Stage ==
    /\ phase = "stage"
    /\ IF InPlace
       THEN /\ target' = Torn /\ staged' = "none"
       ELSE /\ staged' = "written" /\ UNCHANGED target
    /\ Goto("sync")
    /\ UNCHANGED <<Inputs, db, dir, Work, synced, dtarget, pending, reason, squatted, crashes>>

SyncFile ==
    /\ phase = "sync"
    /\ IF fault = "io_failed" THEN Refuse("io_failed")
       ELSE /\ synced' = (Variant # "skip_file_sync") /\ Goto("rename")
            /\ UNCHANGED <<Inputs, db, dir, Work, staged, target, dtarget, pending, reason,
                           squatted, crashes>>

\* renameat2(RENAME_NOREPLACE): an existing --output is never replaced.
Rename ==
    /\ phase = "rename"
    /\ IF ~InPlace /\ target.kind # "absent" /\ Variant # "replace"
       THEN Refuse("output_exists")
       ELSE /\ target' = Report(content)
            /\ pending' = IF synced THEN Report(content) ELSE Torn
            /\ staged' = "none"
            /\ Goto("syncdir")
            /\ UNCHANGED <<Inputs, db, dir, Work, synced, dtarget, reason, squatted, crashes>>

\* fsync(parent) before success is reported.
SyncDir ==
    /\ phase = "syncdir"
    /\ IF fault = "dir_sync"
       THEN /\ Goto("indeterminate")
            /\ UNCHANGED <<Inputs, db, dir, Work, Files, reason, squatted, crashes>>
       ELSE /\ Goto("done")
            /\ IF Variant = "skip_dir_sync"
               THEN UNCHANGED <<dtarget, pending>>
               ELSE dtarget' = pending /\ pending' = NoPending
            /\ UNCHANGED <<Inputs, db, dir, Work, staged, synced, target, reason, squatted,
                           crashes>>

\* Environment.
DbChanges ==
    /\ srcKind = "db" /\ phase \notin Terminal
    /\ db' \in DbPool \ {db}
    /\ UNCHANGED <<Inputs, dir, Work, Files, phase, reason, squatted, crashes>>

\* The snapshot writer appends a strictly newer file.
DirPublish ==
    /\ srcKind = "snap" /\ phase \notin Terminal
    /\ MaxT(dir) < MaxTime
    /\ \E s \in NewSnaps : dir' = dir \cup {File(MaxT(dir) + 1, s)}
    /\ UNCHANGED <<Inputs, db, Work, Files, phase, reason, squatted, crashes>>

\* Another process creates --output while the run is in progress.
Squat ==
    /\ Squatter /\ ~squatted /\ phase \notin Terminal
    /\ target.kind = "absent"
    /\ target' = Other /\ dtarget' = Other /\ squatted' = TRUE
    /\ UNCHANGED <<Inputs, db, dir, Work, staged, synced, pending, phase, reason, crashes>>

\* Process death: the page cache survives, the staging entry is garbage.
Kill ==
    /\ crashes < Crashes /\ phase \notin Terminal
    /\ phase' = "crashed" /\ crashes' = crashes + 1
    /\ UNCHANGED <<Inputs, db, dir, Work, Files, reason, squatted>>

\* Power loss: only durable names and fsynced bytes survive; a rename not
\* yet made durable may or may not survive.
PowerLoss ==
    /\ crashes < Crashes /\ phase \notin {"refused", "crashed"}
    /\ target' \in {dtarget} \cup (IF pending = NoPending THEN {} ELSE {pending})
    /\ dtarget' = target' /\ pending' = NoPending
    /\ phase' = "crashed" /\ crashes' = crashes + 1
    /\ UNCHANGED <<Inputs, db, dir, Work, staged, synced, reason, squatted>>

Next ==
    \/ Start \/ ReadCost \/ OpenSource \/ ReadSource \/ Select \/ RunQueries \/ Join
    \/ Render \/ Stage \/ SyncFile \/ Rename \/ SyncDir
    \/ DbChanges \/ DirPublish \/ Squat \/ Kill \/ PowerLoss

Spec == Init /\ [][Next]_vars

---------------------------------------------------------------------------
(* Invariants.                                                             *)

Phases == {"start", "cost", "open", "read", "select", "query", "join", "render", "stage",
           "sync", "rename", "syncdir"} \cup Terminal
AfterRead == phase \in {"select", "query", "join", "render", "stage", "sync", "rename",
                        "syncdir", "done", "indeterminate"}
AfterSelect == AfterRead /\ phase # "select"
AfterQuery == AfterSelect /\ phase # "query"
AfterJoin == AfterQuery /\ phase # "join"
Rendered == AfterJoin /\ phase # "render"

TypeOK ==
    /\ phase \in Phases
    /\ fmt \in Formats /\ srcKind \in SrcKinds
    /\ staged \in {"none", "written"} /\ synced \in BOOLEAN
    /\ target.kind \in {"absent", "other", "torn", "report"}
    /\ crashes \in 0..Crashes

\* The report is built from one source: records, scopes and the query
\* capture all come from the store opened once, while the database and the
\* history directory change.
OneSource ==
    /\ AfterRead => read = snap
    /\ AfterQuery => qsrc = snap

\* Every resource in the report comes from that source, and all of the
\* selection is there (no truncated section).
NoTruncation ==
    AfterSelect => sel = Filter(snap.res, acctF) /\ Cardinality(sel) <= MaxSection

\* deployed + excluded + unclassified = resources of the selection, each
\* count equal to its disposition's resources.
EstateConservation ==
    Rendered =>
        /\ content.counts.deployed = Count(content.res, "deployed")
        /\ content.counts.excluded = Count(content.res, "excluded")
        /\ Unclassified(content.counts) = Count(content.res, "unknown") + Count(content.res, "unreadable")
        /\ content.counts.deployed + content.counts.excluded + Unclassified(content.counts)
             = Cardinality(content.res)

\* "complete" only when every resource is classified and every scope of the
\* selection (observed or orphan) is complete.
CoverageHonest ==
    Rendered =>
        /\ content.scopes = SpecSecScopes(snap, acctF)
        /\ (content.status = "complete" <=>
              Unclassified(content.counts) = 0 /\ ScopesComplete(content.scopes))

\* The cost section equals the cost pipeline's output, joined against every
\* resource of the one source.
CostMatchesPipeline == AfterJoin => cost = CostOut(cur, Keys(snap.res))

\* One entry per requested query; an answer only with complete coverage of
\* the selection, equal to the full evaluation over the source, within the
\* output bound; a withheld entry carries the deterministic reason.
QueryHonest ==
    AfterQuery =>
        /\ {e[1] : e \in answers} = qs
        /\ Cardinality(answers) = Cardinality(qs)
        /\ \A e \in answers :
              /\ e[2] = "answered" =>
                    /\ CoverageOK(TrueScopes(snap, e[1][1], acctF), acctF)
                    /\ e[3] = Eval(e[1][2], SubjectRes(snap, e[1][1], acctF))
                    /\ Cardinality(e[3]) <= MaxQueryRows
              /\ e = SpecAnswer(snap, e[1], acctF)

\* Whatever --output holds that we wrote is the complete report, within cap.
NoTruncatedOutput ==
    target.kind = "report" =>
        /\ target.c.res = Filter(snap.res, acctF)
        /\ Size(target.c) <= Cap[fmt]

\* --output is never torn: absent, not ours, or a complete report.
AtomicOutput == target.kind \in {"absent", "other", "report"}

\* An entry we did not create is never replaced.
NoOverwrite == (squatted \/ reason = "output_exists") => target = Other

\* A refusal leaves no output and no staging entry.
RefusalNoOutput == phase = "refused" => target.kind \in {"absent", "other"}
StagingCleaned == phase \in {"refused", "done"} => staged = "none"

\* Success is reported only for a complete, durable output.
PublishedDurable == phase = "done" => target.kind = "report" /\ dtarget = target

\* A refusal carries exactly the reason the inputs and the source give; a
\* report equals the expected content, a function of the inputs and the one
\* source only (deterministic, unaffected by later commits or files).
AcceptanceExact ==
    /\ phase = "refused" /\ ~squatted => reason = ExpectedReason
    /\ phase = "refused" /\ squatted => reason \in {ExpectedReason, "output_exists"}
    /\ phase = "done" => ExpectedReason = "none" /\ target = Report(ExpectedContent)

---------------------------------------------------------------------------
(* Reachability witnesses (each must be violated).                         *)

NotReachedRefusal == ~(phase = "refused" /\ reason = Probe)

\* A database report kept on its snapshot while the database changed, with
\* matched and unmatched candidates, an answered and a withheld query, and
\* a partial section.
NotReachedRichDb ==
    ~(phase = "done" /\ srcKind = "db" /\ db # snap
      /\ target.c.cost.matched > 0 /\ target.c.cost.unmatched > 0
      /\ (\E e \in target.c.queries : e[2] = "answered")
      /\ (\E e \in target.c.queries : e[2] = "withheld")
      /\ target.c.status = "partial")

\* A .snap report kept on its file while the writer published a newer file
\* that the as-of time now selects.
NotReachedSnapIsolated ==
    ~(phase = "done" /\ srcKind = "snap" /\ SnapAt(dir) # snap)

\* An --account report whose cost join matched a line of another account.
NotReachedFilteredMatch ==
    ~(phase = "done" /\ acctF # ""
      /\ \E l \in cur.lines : l.key \in Keys(snap.res) /\ l.a # acctF)

\* PDF refused over its cap where the same content fits as JSON.
NotReachedPdfTooLarge ==
    ~(phase = "refused" /\ reason = "output_too_large" /\ fmt = "pdf"
      /\ Size(ExpectedContent) <= Cap["json"])

\* An over-bound section by its scopes alone (orphans pushed it over), with
\* the resources within their bound: the --account split applies.
NotReachedScopeSection ==
    ~(phase = "refused" /\ reason = "section_too_large"
      /\ Cardinality(Filter(snap.res, acctF)) <= MaxSection)

\* A partial report whose only incomplete scope is a planned root operation
\* with no stored outcome.
NotReachedGapPartial ==
    ~(phase = "done" /\ target.c.status = "partial"
      /\ Unclassified(target.c.counts) = 0
      /\ \A sc \in target.c.scopes : sc[4] \in {"complete", "missing"}
      /\ \E k \in SelObserved(snap, acctF) : snap.obs[k] = "gap")

\* A report with a query withheld because nothing of its subject was swept
\* in the selection (the query command's not_swept).
NotReachedNotSwept ==
    ~(phase = "done" /\ \E e \in target.c.queries : e[4] = "not_swept")

\* A complete report with no resources (complete scopes, honest zero).
NotReachedHonestZero ==
    ~(phase = "done" /\ target.c.res = {} /\ target.c.status = "complete")

\* Another process created --output during the run: refused, theirs kept.
NotReachedSquatRefusal ==
    ~(phase = "refused" /\ reason = "output_exists" /\ squatted /\ staged = "none")

\* Power loss after the rename: the complete report survived.
NotReachedCrashSurvives == ~(phase = "crashed" /\ target.kind = "report")

=============================================================================
