---------------------------- MODULE CostCommand ----------------------------
(***************************************************************************)
(* `aws-inventory cost --cur-dir DIR --period P [--database-env NAME]     *)
(*  [--format json|csv]`                                                   *)
(*                                                                         *)
(* One run of the command over one AWS Data Exports CUR 2.0 partition.     *)
(* The shell reads the manifest, then the listed Parquet parts in manifest *)
(* order, projecting each row into decimal text (cost doubles go through   *)
(* the exact conversion rule `Conv`).  The pure pipeline (library ledger,  *)
(* account / region / category allocation and the candidate join) folds    *)
(* the accepted lines into per-currency buckets.  The report is written    *)
(* once, after every check has passed; every refusal writes nothing.       *)
(*                                                                         *)
(* Abstractions                                                            *)
(*  - A cost double is represented by its shortest round-trip decimal      *)
(*    `u * 10^-f` (or NaN / infinity).  MaxFrac stands for the library's   *)
(*    MONEY_SCALE (10).  Amounts are integers scaled by 10^MaxFrac.        *)
(*  - Environment faults (manifest, files, schema, row count claim,       *)
(*    database) are single-fault: at most one per run.  Row-level faults   *)
(*    (wrong period, NaN, infinity, inexact, out of range) come from the   *)
(*    row pool and combine freely with them.                               *)
(*  - The database is a live set of stored resource keys that the          *)
(*    environment may change at any time; the command reads it once.       *)
(*  - JSON and CSV are two renderings of the same report value `out`.      *)
(***************************************************************************)
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS
    Target,          \* the --period argument
    Parts,           \* part files present in the partition directory (1..n)
    MaxPartRows,     \* rows per part in the bounded model
    RowPool,         \* rows a part may contain (substituted from this module)
    ListedChoices,   \* subsets of Parts the manifest's dataFiles may list
    Faults,          \* environment faults to explore
    KeyPool,         \* resource keys the database may store
    Currencies, AccountBuckets, RegionBuckets, Categories,
    MaxRows,         \* stands for MAX_BILL_LINES / MAX_CUR2_ROWS (100,000)
    MaxLine,         \* per-line |amount| bound (scaled units)
    MaxMoney,        \* bucket range (stands for the i128 Money range)
    MaxFrac,         \* stands for MONEY_SCALE (10 fractional digits)
    \* Regression switches; all FALSE in positive configurations.
    FaultDropLine, FaultMixCurrency, FaultAcceptWrongPeriod, FaultTruncate,
    FaultRoundInexact, FaultPerLineDbRead, FaultReadUnlisted,
    FaultSkipCountCheck, FaultNoLineBound,
    WitnessReason    \* refusal reason targeted by a reachability witness

ASSUME MaxRows * MaxLine <= MaxMoney  \* no bucket can overflow once lines are bounded
ASSUME MaxFrac \in Nat /\ MaxRows \in Nat \ {0}

VARIABLES
    listed,    \* part ids the manifest lists (input)
    content,   \* [Parts -> Seq(RowPool)] on-disk part contents (input)
    fault,     \* the environment fault for this run (input)
    useDb,     \* --database-env given (input)
    db,        \* live stored key set (environment)
    snap,      \* the one database snapshot the command read
    phase,     \* see README
    reason,    \* refusal reason, "none" otherwise
    todo,      \* parts still to open, manifest order
    curPart, pos, count,
    lines,     \* accepted lines (records with unique ids)
    pending,   \* ids of accepted lines not yet folded
    curTot, acctTot, regTot, catTot, catN,
    matched, unmatched,
    verdicts,  \* <<line id, verdict>> pairs produced by the candidate join
    taken,     \* ids the fold has taken out of pending
    out        \* the report written to stdout, or NoOutput

vars == <<listed, content, fault, useDb, db, snap, phase, reason, todo,
          curPart, pos, count, lines, pending, curTot, acctTot, regTot,
          catTot, catN, matched, unmatched, verdicts, taken, out>>

NoOutput == [written |-> FALSE, report |-> "none"]
FaultPart == 1     \* file / schema faults hit the first listed part

---------------------------------------------------------------------------
(* Row pools.  A row is the projection of one CUR 2.0 Parquet row.        *)

Dbl(u, f) == [k |-> "fin", u |-> u, f |-> f]
NaN       == [k |-> "nan", u |-> 0, f |-> 0]
PosInf    == [k |-> "inf", u |-> 0, f |-> 0]

Row(period, cur, acct, region, lit, cost, key) ==
    [period |-> period, cur |-> cur, acct |-> acct, region |-> region,
     lit |-> lit, cost |-> cost, key |-> key]

\* Conservation model: every row valid; two currencies, an unallocated
\* account, an empty region, a negative credit, negative zero, and two lines
\* that share one resource key.
RowsConservation == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage",  Dbl(2, 0),   "k1"),
    Row("2026-01", "EUR", "222", "",          "Tax",    Dbl(-5, 1),  "none"),
    Row("2026-01", "USD", "222", "us-east-1", "Credit", Dbl(-15, 1), "k1"),
    Row("2026-01", "USD", "",    "global",    "SavingsPlanNegation", Dbl(0, 0), "none")}

\* Refusal model: one valid row and one row per row-level refusal.
RowsRefusal == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", Dbl(15, 1), "k1"),
    Row("2026-02", "USD", "111", "us-east-1", "Usage", Dbl(1, 0),  "k1"),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", NaN,        "k1"),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", PosInf,     "k1"),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", Dbl(3, 2),  "k1"),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", Dbl(3, 0),  "k1")}

---------------------------------------------------------------------------
(* Pure helpers.                                                           *)

RECURSIVE Pow10(_)
Pow10(n) == IF n = 0 THEN 1 ELSE 10 * Pow10(n - 1)

Abs(x) == IF x < 0 THEN -x ELSE x

\* The exact double-to-decimal rule (the specification).  `d.u`, `d.f`
\* describe the shortest decimal that round-trips to the double.
Conv(d) ==
    IF d.k # "fin" THEN [ok |-> FALSE, v |-> 0, why |-> "nonfinite"]
    ELSE IF d.f > MaxFrac THEN [ok |-> FALSE, v |-> 0, why |-> "inexact"]
    ELSE LET v == d.u * Pow10(MaxFrac - d.f) IN
         IF Abs(v) > MaxLine THEN [ok |-> FALSE, v |-> 0, why |-> "out_of_range"]
         ELSE [ok |-> TRUE, v |-> v, why |-> "ok"]

\* What the reader actually does (differs from Conv only under faults).
ReaderConv(d) ==
    LET v == IF d.k = "fin" /\ d.f > MaxFrac THEN d.u \div Pow10(d.f - MaxFrac)
             ELSE d.u * Pow10(MaxFrac - d.f)
    IN  IF d.k # "fin" THEN [ok |-> FALSE, v |-> 0, why |-> "nonfinite"]
        ELSE IF d.f > MaxFrac /\ ~FaultRoundInexact
             THEN [ok |-> FALSE, v |-> 0, why |-> "inexact"]
        ELSE IF Abs(v) > MaxLine /\ ~FaultNoLineBound
             THEN [ok |-> FALSE, v |-> 0, why |-> "out_of_range"]
        ELSE [ok |-> TRUE, v |-> v, why |-> "ok"]

\* finance::charge_category::classify_cur_line (subset of its table).
Classify(lit) ==
    CASE lit \in {"Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"} -> "usage"
      [] lit = "Credit" -> "credit"
      [] lit = "Refund" -> "refund"
      [] lit = "Tax"    -> "tax"
      [] lit \in {"Discount", "BundledDiscount", "SavingsPlanNegation"} -> "discount"
      [] OTHER -> "unclassified"

\* finance::region_allocation::classify_bill_region.
RegionBucket(r) == IF r = "" THEN "unknown" ELSE r
\* AccountIdentity::UnallocatedAccount when line_item_usage_account_id is null.
AccountBucket(a) == IF a = "" THEN "unallocated" ELSE a

\* Candidate join verdict for one line against a key set.
Verdict(l, keys) ==
    IF l.key = "none" THEN "unnormalized"          \* normalize_cur_line -> Unmatched
    ELSE IF l.key \in keys THEN "matched"
    ELSE "not_stored"

PartSeq(S) == LET n == Cardinality(S)
                  RECURSIVE Build(_, _)
                  Build(rest, acc) == IF rest = {} THEN acc
                                      ELSE LET m == CHOOSE x \in rest : \A y \in rest : x <= y
                                           IN Build(rest \ {m}, Append(acc, m))
              IN Build(S, <<>>)

ListedSeq == PartSeq(listed)

RECURSIVE SumLen(_)
SumLen(S) == IF S = {} THEN 0
             ELSE LET p == CHOOSE x \in S : TRUE IN Len(content[p]) + SumLen(S \ {p})

TotalListedRows == SumLen(listed)
Claimed == CASE fault = "count_high" -> TotalListedRows + 1
             [] fault = "count_low"  -> TotalListedRows - 1
             [] OTHER                -> TotalListedRows

RECURSIVE SumAmt(_)
SumAmt(S) == IF S = {} THEN 0
             ELSE LET l == CHOOSE x \in S : TRUE IN l.amt + SumAmt(S \ {l})

MkLine(p, i, v) ==
    LET r == content[p][i] IN
    [id |-> <<p, i>>, part |-> p, period |-> r.period, cur |-> r.cur,
     acct |-> AccountBucket(r.acct), region |-> RegionBucket(r.region),
     cat |-> Classify(r.lit), cost |-> r.cost, key |-> r.key, amt |-> v]

LineOf(id) == CHOOSE l \in lines : l.id = id

---------------------------------------------------------------------------
(* Expected behaviour, computed directly from the inputs.                  *)

RECURSIVE ScanRows(_, _, _), ScanParts(_, _)
ScanRows(rs, i, n) ==
    IF i > Len(rs) THEN [why |-> "ok", count |-> n]
    ELSE IF n + 1 > MaxRows THEN [why |-> "too_many_rows", count |-> n]
    ELSE IF rs[i].period # Target THEN [why |-> "wrong_period", count |-> n]
    ELSE IF ~Conv(rs[i].cost).ok THEN [why |-> Conv(rs[i].cost).why, count |-> n]
    ELSE ScanRows(rs, i + 1, n + 1)

ScanParts(ps, n) ==
    IF ps = <<>> THEN [why |-> "ok", count |-> n]
    ELSE LET p == Head(ps) IN
         IF p = FaultPart /\ fault = "part_missing" THEN [why |-> "part_missing", count |-> n]
         ELSE IF p = FaultPart /\ fault = "missing_column" THEN [why |-> "missing_column", count |-> n]
         ELSE IF p = FaultPart /\ fault = "bad_column_type" THEN [why |-> "bad_column_type", count |-> n]
         ELSE LET r == ScanRows(content[p], 1, n) IN
              IF r.why # "ok" THEN r ELSE ScanParts(Tail(ps), r.count)

\* The one refusal reason the command must report, or "none".
ExpectedReason ==
    IF fault = "no_manifest" THEN "no_manifest"
    ELSE IF fault = "ambiguous_manifest" THEN "ambiguous_manifest"
    ELSE IF Claimed > MaxRows THEN "too_many_rows"
    ELSE LET r == ScanParts(ListedSeq, 0) IN
         IF r.why # "ok" THEN r.why
         ELSE IF r.count # Claimed THEN "row_count_mismatch"
         ELSE IF r.count = 0 THEN "empty_period"
         ELSE IF useDb /\ fault = "db_fail" THEN "db_unavailable"
         ELSE "none"

ExpectedLines ==
    UNION {{MkLine(p, i, Conv(content[p][i].cost).v) : i \in 1..Len(content[p])} : p \in listed}

Expected ==
    LET EL == ExpectedLines
        nm == IF useDb THEN Cardinality({l \in EL : Verdict(l, snap) = "matched"}) ELSE 0
    IN
    [cur  |-> [c \in Currencies |-> SumAmt({l \in EL : l.cur = c})],
     acct |-> [k \in Currencies \X AccountBuckets |->
                 SumAmt({l \in EL : l.cur = k[1] /\ l.acct = k[2]})],
     reg  |-> [k \in Currencies \X RegionBuckets |->
                 SumAmt({l \in EL : l.cur = k[1] /\ l.region = k[2]})],
     cat  |-> [k \in Currencies \X Categories |->
                 SumAmt({l \in EL : l.cur = k[1] /\ l.cat = k[2]})],
     catN |-> [g \in Categories |-> Cardinality({l \in EL : l.cat = g})],
     matched   |-> nm,
     unmatched |-> IF useDb THEN Cardinality(EL) - nm ELSE 0,
     candidate |-> useDb]

---------------------------------------------------------------------------
(* State machine.                                                          *)

Zero(D) == [x \in D |-> 0]

Init ==
    /\ listed \in ListedChoices
    /\ content \in [Parts -> UNION {[1..n -> RowPool] : n \in 0..MaxPartRows}]
    /\ fault \in Faults
    /\ useDb \in BOOLEAN
    /\ db \in SUBSET KeyPool
    /\ snap = {}
    /\ phase = "start"
    /\ reason = "none"
    /\ todo = IF FaultReadUnlisted THEN PartSeq(Parts) ELSE PartSeq(listed)
    /\ curPart = 0 /\ pos = 0 /\ count = 0
    /\ lines = {} /\ pending = {}
    /\ curTot = Zero(Currencies)
    /\ acctTot = Zero(Currencies \X AccountBuckets)
    /\ regTot = Zero(Currencies \X RegionBuckets)
    /\ catTot = Zero(Currencies \X Categories)
    /\ catN = Zero(Categories)
    /\ matched = 0 /\ unmatched = 0
    /\ verdicts = {}
    /\ taken = {}
    /\ out = NoOutput

Inputs == <<listed, content, fault, useDb>>
Acc == <<curTot, acctTot, regTot, catTot, catN, matched, unmatched, verdicts, taken>>

Refuse(why) ==
    /\ phase' = "refused" /\ reason' = why
    /\ UNCHANGED <<Inputs, db, snap, todo, curPart, pos, count, lines, pending, Acc, out>>

\* src/cost_command.rs: locate exactly one manifest, parse it.
ReadManifest ==
    /\ phase = "start"
    /\ CASE fault = "no_manifest" -> Refuse("no_manifest")
         [] fault = "ambiguous_manifest" -> Refuse("ambiguous_manifest")
         [] Claimed > MaxRows /\ ~FaultTruncate -> Refuse("too_many_rows")
         [] OTHER -> /\ phase' = "open"
                     /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos,
                                    count, lines, pending, Acc, out>>

\* Open the next listed part; check existence and schema.
OpenPart ==
    /\ phase = "open"
    /\ IF todo = <<>>
       THEN /\ phase' = "validate"
            /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos, count,
                           lines, pending, Acc, out>>
       ELSE LET p == Head(todo) IN
            CASE p = FaultPart /\ fault = "part_missing" -> Refuse("part_missing")
              [] p = FaultPart /\ fault = "missing_column" -> Refuse("missing_column")
              [] p = FaultPart /\ fault = "bad_column_type" -> Refuse("bad_column_type")
              [] OTHER -> /\ phase' = "rows" /\ curPart' = p /\ pos' = 1
                          /\ todo' = Tail(todo)
                          /\ UNCHANGED <<Inputs, db, snap, reason, count, lines,
                                         pending, Acc, out>>

\* Project one row; convert its cost; enforce period and row bound.
ReadRow ==
    /\ phase = "rows"
    /\ IF pos > Len(content[curPart])
       THEN /\ phase' = "open"
            /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos, count,
                           lines, pending, Acc, out>>
       ELSE LET r == content[curPart][pos]
                c == ReaderConv(r.cost)
            IN
            IF count + 1 > MaxRows
            THEN IF FaultTruncate
                 THEN \* regression: keep counting, silently drop the row
                      /\ pos' = pos + 1 /\ count' = count + 1
                      /\ UNCHANGED <<Inputs, db, snap, phase, reason, todo, curPart,
                                     lines, pending, Acc, out>>
                 ELSE Refuse("too_many_rows")
            ELSE IF r.period # Target /\ ~FaultAcceptWrongPeriod
            THEN Refuse("wrong_period")
            ELSE IF ~c.ok
            THEN Refuse(c.why)
            ELSE /\ lines' = lines \cup {MkLine(curPart, pos, c.v)}
                 /\ pos' = pos + 1 /\ count' = count + 1
                 /\ UNCHANGED <<Inputs, db, snap, phase, reason, todo, curPart,
                                pending, Acc, out>>

\* Whole-export checks after the last part.
Validate ==
    /\ phase = "validate"
    /\ CASE count # Claimed /\ ~FaultSkipCountCheck -> Refuse("row_count_mismatch")
         [] lines = {} -> Refuse("empty_period")
         [] OTHER -> /\ phase' = IF useDb THEN "db" ELSE "fold"
                     /\ pending' = {l.id : l \in lines}
                     /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos,
                                    count, lines, Acc, out>>

\* One read-only snapshot of stored resource keys.
ReadSnapshot ==
    /\ phase = "db"
    /\ IF fault = "db_fail"
       THEN Refuse("db_unavailable")
       ELSE /\ snap' = db /\ phase' = "fold"
            /\ UNCHANGED <<Inputs, db, reason, todo, curPart, pos, count, lines,
                           pending, Acc, out>>

InRange(x) == Abs(x) <= MaxMoney

\* The pure pipeline, one line at a time, in any order.
FoldLine(id) ==
    LET l   == LineOf(id)
        ac  == IF FaultMixCurrency THEN "USD" ELSE l.cur
        v   == IF ~useDb THEN "absent"
               ELSE Verdict(l, IF FaultPerLineDbRead THEN db ELSE snap)
        nc  == curTot[l.cur] + l.amt
        na  == acctTot[<<ac, l.acct>>] + l.amt
        nr  == regTot[<<l.cur, l.region>>] + l.amt
        ng  == catTot[<<l.cur, l.cat>>] + l.amt
    IN
    IF ~(InRange(nc) /\ InRange(na) /\ InRange(nr) /\ InRange(ng))
    THEN Refuse("overflow")
    ELSE /\ curTot' = [curTot EXCEPT ![l.cur] = nc]
         /\ acctTot' = [acctTot EXCEPT ![<<ac, l.acct>>] = na]
         /\ regTot' = [regTot EXCEPT ![<<l.cur, l.region>>] = nr]
         /\ catTot' = [catTot EXCEPT ![<<l.cur, l.cat>>] = ng]
         /\ catN' = [catN EXCEPT ![l.cat] = @ + 1]
         /\ matched' = matched + (IF v = "matched" THEN 1 ELSE 0)
         /\ unmatched' = unmatched + (IF v \in {"unnormalized", "not_stored"} THEN 1 ELSE 0)
         /\ verdicts' = verdicts \cup {<<id, v>>}
         /\ taken' = taken \cup {id}
         /\ pending' = pending \ {id}
         /\ UNCHANGED <<Inputs, db, snap, phase, reason, todo, curPart, pos, count,
                        lines, out>>

DropLine(id) ==  \* regression only
    /\ FaultDropLine
    /\ pending' = pending \ {id}
    /\ taken' = taken \cup {id}
    /\ UNCHANGED <<Inputs, db, snap, phase, reason, todo, curPart, pos, count,
                   lines, curTot, acctTot, regTot, catTot, catN, matched,
                   unmatched, verdicts, out>>

Fold ==
    /\ phase = "fold"
    /\ IF pending = {}
       THEN /\ phase' = "emit"
            /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos, count,
                           lines, pending, Acc, out>>
       ELSE \E id \in pending : FoldLine(id) \/ DropLine(id)

Render ==
    [cur |-> curTot, acct |-> acctTot, reg |-> regTot, cat |-> catTot,
     catN |-> catN, matched |-> matched, unmatched |-> unmatched,
     candidate |-> useDb]

\* Render the whole report into a buffer, then one write to stdout.
Emit ==
    /\ phase = "emit"
    /\ out' = [written |-> TRUE, report |-> Render] /\ phase' = "done"
    /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos, count, lines,
                   pending, Acc>>

\* Other writers change the inventory while the command runs.
DbChanges ==
    /\ phase \notin {"done", "refused"}
    /\ db' \in SUBSET KeyPool /\ db' # db
    /\ UNCHANGED <<Inputs, snap, phase, reason, todo, curPart, pos, count, lines,
                   pending, Acc, out>>

Next == ReadManifest \/ OpenPart \/ ReadRow \/ Validate \/ ReadSnapshot
        \/ Fold \/ Emit \/ DbChanges

Spec == Init /\ [][Next]_vars

---------------------------------------------------------------------------
(* Invariants.                                                             *)

Phases == {"start", "open", "rows", "validate", "db", "fold", "emit", "done", "refused"}

TypeOK ==
    /\ phase \in Phases
    /\ count \in 0..(Cardinality(Parts) * MaxPartRows)
    /\ pending \subseteq {l.id : l \in lines}
    /\ matched \in Nat /\ unmatched \in Nat
    /\ snap \subseteq KeyPool /\ db \subseteq KeyPool

Folded == {l \in lines : l.id \in taken}
Settled == phase \in {"emit", "done"}

\* Only rows of the requested billing period are ever accepted.
OnlyTargetPeriod == \A l \in lines : l.period = Target

\* Every accepted amount is the exact conversion of its double.
ExactAmounts == \A l \in lines : Conv(l.cost).ok /\ l.amt = Conv(l.cost).v

\* Only parts the manifest lists are read.
OnlyListedParts == \A l \in lines : l.part \in listed

\* Conservation: each bucket family equals the sum of the folded lines.
CurrencyConservation ==
    \A c \in Currencies : curTot[c] = SumAmt({l \in Folded : l.cur = c})
AccountConservation ==
    \A k \in Currencies \X AccountBuckets :
        acctTot[k] = SumAmt({l \in Folded : l.cur = k[1] /\ l.acct = k[2]})
RegionConservation ==
    \A k \in Currencies \X RegionBuckets :
        regTot[k] = SumAmt({l \in Folded : l.cur = k[1] /\ l.region = k[2]})
CategoryConservation ==
    \A k \in Currencies \X Categories :
        catTot[k] = SumAmt({l \in Folded : l.cur = k[1] /\ l.cat = k[2]})

\* Every folded line lands in exactly one category bucket.
CategoryPartition ==
    /\ \A g \in Categories : catN[g] = Cardinality({l \in Folded : l.cat = g})
    /\ \A l \in lines : l.cat \in Categories

\* matched + unmatched = lines (with a database), 0 + 0 without one.
CandidatePartition ==
    /\ useDb => matched + unmatched = Cardinality({v[1] : v \in verdicts})
    /\ Settled /\ useDb => matched + unmatched = Cardinality(lines)
    /\ ~useDb => matched = 0 /\ unmatched = 0

\* Every verdict was decided against the single snapshot.
OneSnapshot ==
    \A v \in verdicts : useDb => v[2] = Verdict(LineOf(v[1]), snap)

\* No silent truncation: a report covers every listed row.
NoTruncation == phase = "done" => Cardinality(lines) = TotalListedRows

\* The manifest's rowCount agrees with what was read.
ManifestRowCountAgrees == phase = "done" => count = Claimed

\* With bounded lines no bucket can overflow.
OverflowUnreachable == reason # "overflow"

\* Output only on success, and then exactly the expected report.
OutputOnlyWhenDone ==
    /\ out.written <=> (phase = "done")
    /\ phase = "refused" => out = NoOutput

\* Refuse exactly when the input violates a condition, with the reason the
\* manifest-order scan determines; succeed with the deterministic report.
AcceptanceExact ==
    /\ phase = "refused" => reason = ExpectedReason
    /\ phase = "done" => ExpectedReason = "none" /\ out.report = Expected

---------------------------------------------------------------------------
(* Reachability witnesses (each must be violated).                         *)

NotReachedRefusal == ~(phase = "refused" /\ reason = WitnessReason)

\* A report with two currencies, an unknown region, an unallocated account
\* and both matched and unmatched candidates.
NotReachedRichReport ==
    ~(/\ phase = "done" /\ useDb
      /\ \E l1, l2 \in lines : l1.cur # l2.cur
      /\ \E l \in lines : l.region = "unknown"
      /\ \E l \in lines : l.acct = "unallocated"
      /\ matched > 0 /\ unmatched > 0)

\* A database change after the snapshot that the report does not see.
NotReachedSnapshotIsolation ==
    ~(phase = "done" /\ useDb /\ db # snap /\ matched > 0)

\* A report without --database-env.
NotReachedReportWithoutDb == ~(phase = "done" /\ ~useDb)

=============================================================================
