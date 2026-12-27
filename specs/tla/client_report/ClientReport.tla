---------------------------- MODULE ClientReport ----------------------------
EXTENDS Integers, FiniteSets, TLC

CONSTANTS
    Accounts, Regions, Subjects,
    Formats,
    SrcKinds,
    AccountFilters,
    QuerySets,
    CurPool,
    DbPool,
    SnapDirs,
    NewSnaps,
    AsOf,
    MaxTime,
    Faults,
    PreTargets,
    Squatter,
    Crashes,
    MaxQueries,
    MaxSource,
    MaxScopes,
    MaxSection,
    MaxQueryRows,
    Cap,
    Variant,
    Probe

ASSUME Formats \subseteq {"json", "csv", "pdf"} /\ SrcKinds \subseteq {"db", "snap"}
ASSUME \A f \in Formats : Cap[f] \in Nat
ASSUME MaxSection <= MaxSource

Questions == {"by_account", "by_region"}
ValidQueries == Subjects \X Questions

VARIABLES
    fmt, srcKind, acctF, qs, cur, fault,
    db,
    dir,
    snap,
    read,
    qsrc,
    sel,
    answers,
    cost,
    content,
    phase, reason,
    staged,
    synced,
    target,
    dtarget,
    pending,
    squatted,
    crashes

vars == <<fmt, srcKind, acctF, qs, cur, fault, db, dir, snap, read, qsrc, sel, answers,
          cost, content, phase, reason, staged, synced, target, dtarget, pending,
          squatted, crashes>>
Inputs == <<fmt, srcKind, acctF, qs, cur, fault>>

---------------------------------------------------------------------------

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

S1 == Store("S1", {R1, R2, R3}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {})
S2 == Store("S2", {R1, R2, R4}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>}, {<<"a2","r1","s1">>})
S3 == Store("S3", {R1, R5}, {<<"a1","r1","s1">>}, {})
S4 == Store("S4", {}, {<<"a1","r1","s1">>}, {<<"a2","r1","s2">>})
S5 == Store("S5", {}, {}, {})
S6 == Store("S6", {R1, R2, R3, R6}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {})
S7 == Store("S7", {R1, R2, R3, R6, R7},
            {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>, <<"a2","r1","s2">>}, {})

S8 == Store("S8", {R1}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>, <<"a2","r1","s2">>}, {})

S9 == StoreG("S9", {R1, R3}, {<<"a2","r1","s1">>}, {}, {<<"a1","r1","s1">>})
S10 == Store("S10", {R1, R5}, {<<"a1","r1","s1">>, <<"a1","r1","s2">>, <<"a2","r1","s1">>}, {})

File(t, st) == [t |-> t, st |-> st]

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
QBad == <<"bad", "by_account">>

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

Terminal == {"done", "refused", "indeterminate", "crashed"}

Filter(res, af) == {x \in res : af = "" \/ x.a = af}
Keys(res) == {<<x.a, x.r, x.id>> : x \in res}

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

Counts(res) ==
    IF Variant = "unknown_as_excluded"
    THEN [deployed |-> Count(res, "deployed"),
          excluded |-> Count(res, "excluded") + Count(res, "unknown"),
          unknown |-> 0, unreadable |-> Count(res, "unreadable")]
    ELSE [deployed |-> Count(res, "deployed"), excluded |-> Count(res, "excluded"),
          unknown |-> Count(res, "unknown"), unreadable |-> Count(res, "unreadable")]
Unclassified(c) == c.unknown + c.unreadable

ScopesComplete(scopes) == scopes # {} /\ \A sc \in scopes : sc[4] = "complete"
Status(counts, scopes) ==
    IF Unclassified(counts) = 0
       /\ (Variant = "ignore_scopes" \/ ScopesComplete(scopes))
    THEN "complete" ELSE "partial"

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

Size(c) == Cardinality(c.res) + SumRows(c.queries) + Cardinality(c.cost.byCur)
           + Cardinality(c.cost.byAcct)

Zero == [deployed |-> 0, excluded |-> 0, unknown |-> 0, unreadable |-> 0]
NoContent == [src |-> "none", acct |-> "", fmt |-> "none", res |-> {}, counts |-> Zero,
              status |-> "none", scopes |-> {}, cost |-> NoCost, queries |-> {}]
Entry(k, c) == [kind |-> k, c |-> c]
Absent == Entry("absent", NoContent)
Other  == Entry("other", NoContent)
Torn   == Entry("torn", NoContent)
Report(c) == Entry("report", c)
NoPending == Entry("none", NoContent)

SnapAt(d) ==
    LET E == {f \in d : f.t <= AsOf} IN
    IF E = {} THEN NoStore ELSE (CHOOSE f \in E : \A g \in E : g.t <= f.t).st
MaxT(d) == IF d = {} THEN 0 ELSE (CHOOSE f \in d : \A g \in d : g.t <= f.t).t

LiveSource == IF srcKind = "db" THEN db ELSE SnapAt(dir)
ReadFrom == IF Variant = "live_reads" THEN LiveSource ELSE snap

---------------------------------------------------------------------------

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

ReadCost ==
    /\ phase = "cost"
    /\ IF cur.given /\ ~cur.ok THEN Refuse("cost_refused")
       ELSE /\ Goto("open")
            /\ UNCHANGED <<Inputs, db, dir, Work, Files, reason, squatted, crashes>>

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

ReadSource ==
    /\ phase = "read"
    /\ LET R == ReadFrom IN
       IF srcKind = "db" /\ fault = "snapshot_expired" THEN Refuse("snapshot_expired")
       ELSE IF Cardinality(R.res) > MaxSource THEN Refuse("source_too_large")
       ELSE IF Cardinality(SelObserved(R, acctF)) > MaxScopes THEN Refuse("too_many_scopes")
       ELSE /\ read' = R /\ Goto("select")
            /\ UNCHANGED <<Inputs, db, dir, snap, qsrc, sel, answers, cost, content, Files,
                           reason, squatted, crashes>>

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

RunQueries ==
    /\ phase = "query"
    /\ IF qs # {} /\ fault = "query_timeout" THEN Refuse("query_timeout")
       ELSE LET Q == ReadFrom IN
            /\ qsrc' = Q
            /\ answers' = {Answer(Q, q, acctF) : q \in qs}
            /\ Goto("join")
            /\ UNCHANGED <<Inputs, db, dir, snap, read, sel, cost, content, Files, reason,
                           squatted, crashes>>

Join ==
    /\ phase = "join"
    /\ LET keys == CASE Variant = "filtered_join" -> Keys(sel)
                     [] Variant = "separate_cost_snapshot" -> Keys(LiveSource.res)
                     [] OTHER -> Keys(read.res)
       IN cost' = CostOut(cur, keys)
    /\ Goto("render")
    /\ UNCHANGED <<Inputs, db, dir, snap, read, qsrc, sel, answers, content, Files, reason,
                   squatted, crashes>>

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

Rename ==
    /\ phase = "rename"
    /\ IF ~InPlace /\ target.kind # "absent" /\ Variant # "replace"
       THEN Refuse("output_exists")
       ELSE /\ target' = Report(content)
            /\ pending' = IF synced THEN Report(content) ELSE Torn
            /\ staged' = "none"
            /\ Goto("syncdir")
            /\ UNCHANGED <<Inputs, db, dir, Work, synced, dtarget, reason, squatted, crashes>>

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

DbChanges ==
    /\ srcKind = "db" /\ phase \notin Terminal
    /\ db' \in DbPool \ {db}
    /\ UNCHANGED <<Inputs, dir, Work, Files, phase, reason, squatted, crashes>>

DirPublish ==
    /\ srcKind = "snap" /\ phase \notin Terminal
    /\ MaxT(dir) < MaxTime
    /\ \E s \in NewSnaps : dir' = dir \cup {File(MaxT(dir) + 1, s)}
    /\ UNCHANGED <<Inputs, db, Work, Files, phase, reason, squatted, crashes>>

Squat ==
    /\ Squatter /\ ~squatted /\ phase \notin Terminal
    /\ target.kind = "absent"
    /\ target' = Other /\ dtarget' = Other /\ squatted' = TRUE
    /\ UNCHANGED <<Inputs, db, dir, Work, staged, synced, pending, phase, reason, crashes>>

Kill ==
    /\ crashes < Crashes /\ phase \notin Terminal
    /\ phase' = "crashed" /\ crashes' = crashes + 1
    /\ UNCHANGED <<Inputs, db, dir, Work, Files, reason, squatted>>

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

OneSource ==
    /\ AfterRead => read = snap
    /\ AfterQuery => qsrc = snap

NoTruncation ==
    AfterSelect => sel = Filter(snap.res, acctF) /\ Cardinality(sel) <= MaxSection

EstateConservation ==
    Rendered =>
        /\ content.counts.deployed = Count(content.res, "deployed")
        /\ content.counts.excluded = Count(content.res, "excluded")
        /\ Unclassified(content.counts) = Count(content.res, "unknown") + Count(content.res, "unreadable")
        /\ content.counts.deployed + content.counts.excluded + Unclassified(content.counts)
             = Cardinality(content.res)

CoverageHonest ==
    Rendered =>
        /\ content.scopes = SpecSecScopes(snap, acctF)
        /\ (content.status = "complete" <=>
              Unclassified(content.counts) = 0 /\ ScopesComplete(content.scopes))

CostMatchesPipeline == AfterJoin => cost = CostOut(cur, Keys(snap.res))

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

NoTruncatedOutput ==
    target.kind = "report" =>
        /\ target.c.res = Filter(snap.res, acctF)
        /\ Size(target.c) <= Cap[fmt]

AtomicOutput == target.kind \in {"absent", "other", "report"}

NoOverwrite == (squatted \/ reason = "output_exists") => target = Other

RefusalNoOutput == phase = "refused" => target.kind \in {"absent", "other"}
StagingCleaned == phase \in {"refused", "done"} => staged = "none"

PublishedDurable == phase = "done" => target.kind = "report" /\ dtarget = target

AcceptanceExact ==
    /\ phase = "refused" /\ ~squatted => reason = ExpectedReason
    /\ phase = "refused" /\ squatted => reason \in {ExpectedReason, "output_exists"}
    /\ phase = "done" => ExpectedReason = "none" /\ target = Report(ExpectedContent)

---------------------------------------------------------------------------

NotReachedRefusal == ~(phase = "refused" /\ reason = Probe)

NotReachedRichDb ==
    ~(phase = "done" /\ srcKind = "db" /\ db # snap
      /\ target.c.cost.matched > 0 /\ target.c.cost.unmatched > 0
      /\ (\E e \in target.c.queries : e[2] = "answered")
      /\ (\E e \in target.c.queries : e[2] = "withheld")
      /\ target.c.status = "partial")

NotReachedSnapIsolated ==
    ~(phase = "done" /\ srcKind = "snap" /\ SnapAt(dir) # snap)

NotReachedFilteredMatch ==
    ~(phase = "done" /\ acctF # ""
      /\ \E l \in cur.lines : l.key \in Keys(snap.res) /\ l.a # acctF)

NotReachedPdfTooLarge ==
    ~(phase = "refused" /\ reason = "output_too_large" /\ fmt = "pdf"
      /\ Size(ExpectedContent) <= Cap["json"])

NotReachedScopeSection ==
    ~(phase = "refused" /\ reason = "section_too_large"
      /\ Cardinality(Filter(snap.res, acctF)) <= MaxSection)

NotReachedGapPartial ==
    ~(phase = "done" /\ target.c.status = "partial"
      /\ Unclassified(target.c.counts) = 0
      /\ \A sc \in target.c.scopes : sc[4] \in {"complete", "missing"}
      /\ \E k \in SelObserved(snap, acctF) : snap.obs[k] = "gap")

NotReachedNotSwept ==
    ~(phase = "done" /\ \E e \in target.c.queries : e[4] = "not_swept")

NotReachedHonestZero ==
    ~(phase = "done" /\ target.c.res = {} /\ target.c.status = "complete")

NotReachedSquatRefusal ==
    ~(phase = "refused" /\ reason = "output_exists" /\ squatted /\ staged = "none")

NotReachedCrashSurvives == ~(phase = "crashed" /\ target.kind = "report")

=============================================================================
