---------------------------- MODULE CostCommand ----------------------------
(***************************************************************************)
(* `aws-inventory cost --cur-dir DIR --period P [--database-env NAME]     *)
(*  [--format json|csv]`                                                   *)
(*                                                                         *)
(* One run of the command over one AWS Data Exports CUR 2.0 partition.     *)
(* The shell reads the manifest, then the listed Parquet parts in manifest *)
(* order, projecting each row into decimal text (doubles go through the    *)
(* conversion rule `Conv`).  The library ledger then adapts every row      *)
(* (any rejection refuses the run), and the pure pipeline (account /       *)
(* region / category allocation and the candidate join) folds the lines   *)
(* into per-currency buckets.  The report is written once, after every     *)
(* check has passed; every refusal writes nothing.                         *)
(*                                                                         *)
(* Abstractions                                                            *)
(*  - A double is represented by its shortest round-trip decimal           *)
(*    `u * 10^-f` (canonical: f = 0 or u not divisible by 10), or NaN /    *)
(*    infinity.  MaxFrac stands for MONEY_SCALE (10).  Amounts are         *)
(*    integers scaled by 10^MaxFrac.                                       *)
(*  - Environment faults (manifest, data-file list, part files, schema,    *)
(*    row count claim, database) are single-fault: at most one per run,    *)
(*    hitting the part `faultPart`.  Row-level faults (wrong period,       *)
(*    non-finite, out of range, library rejection) come from the row pool  *)
(*    and combine freely with them.                                        *)
(*  - `bad` abstracts every per-row rejection of the library adapter       *)
(*    (cur2_adapter::adapt, parse_cur_line, account ids, intervals,        *)
(*    reservation ARNs, null required fields).                             *)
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
    FaultParts,      \* parts a part-level fault may hit
    KeyPool,         \* resource keys the database may store
    ValidRegions,    \* region codes RegionId::is_valid accepts
    Currencies, AccountBuckets, RegionBuckets, Categories,
    MaxRows,         \* stands for MAX_BILL_LINES / MAX_CUR2_ROWS (100,000)
    MaxParts,        \* stands for MAX_BILL_FILES (4096)
    MaxLine,         \* per-line |amount| bound (scaled units)
    MaxMoney,        \* bucket range (stands for the i128 Money range)
    MaxFrac,         \* stands for MONEY_SCALE (10 fractional digits)
    ExactScale,      \* scale at which every pool double is exact
    \* Regression switches; all FALSE in positive configurations.
    FaultDropLine, FaultMixCurrency, FaultAcceptWrongPeriod, FaultTruncate,
    FaultTruncateDigits, FaultHideRounding, FaultPerLineDbRead,
    FaultReadUnlisted, FaultSkipCountCheck, FaultNoLineBound,
    FaultLocalRowNumbers,
    WitnessReason    \* refusal reason targeted by a reachability witness

ASSUME MaxRows * MaxLine <= MaxMoney  \* no bucket can overflow once lines are bounded
ASSUME MaxFrac \in Nat /\ MaxRows \in Nat \ {0} /\ ExactScale >= MaxFrac
ASSUME \A r \in RowPool : r.cost.f <= ExactScale

VARIABLES
    listed,    \* part ids the manifest lists (input)
    content,   \* [Parts -> Seq(RowPool)] on-disk part contents (input)
    fault,     \* the environment fault for this run (input)
    faultPart, \* the part a part-level fault hits (input)
    useDb,     \* --database-env given (input)
    db,        \* live stored key set (environment)
    snap,      \* the one database snapshot the command read
    phase,     \* see README
    reason,    \* refusal reason, "none" otherwise
    todo,      \* parts still to open, manifest order
    curPart, pos, count,
    lines,     \* accepted lines (records with unique ids)
    pending,   \* ids of accepted lines not yet folded
    curTot, acctTot, regTot, catTot, catN, rndN,
    matched, unmatched,
    verdicts,  \* <<line id, verdict>> pairs produced by the candidate join
    taken,     \* ids the fold has taken out of pending
    out        \* the report written to stdout, or NoOutput

vars == <<listed, content, fault, faultPart, useDb, db, snap, phase, reason,
          todo, curPart, pos, count, lines, pending, curTot, acctTot, regTot,
          catTot, catN, rndN, matched, unmatched, verdicts, taken, out>>

NoOutput == [written |-> FALSE, report |-> "none"]

\* Faults whose name is also the refusal reason.
ManifestFaults == {"no_manifest", "ambiguous_manifest", "bad_manifest",
                   "unsupported_format", "bad_data_file", "duplicate_part"}
PartFaults == {"part_missing", "unreadable_part", "missing_column", "bad_column_type"}

---------------------------------------------------------------------------
(* Row pools.  A row is the projection of one CUR 2.0 Parquet row.        *)

Dbl(u, f) == [k |-> "fin", u |-> u, f |-> f]
NaN       == [k |-> "nan", u |-> 0, f |-> 0]
PosInf    == [k |-> "inf", u |-> 0, f |-> 0]

\* res: a reservation ARN is present (and parses); bad: the library adapter
\* rejects the row.
Row(period, cur, acct, region, lit, res, cost, usage, key, bad) ==
    [period |-> period, cur |-> cur, acct |-> acct, region |-> region,
     lit |-> lit, res |-> res, cost |-> cost, usage |-> usage, key |-> key,
     bad |-> bad]

\* Conservation model (MaxFrac = 1): every row valid.  Two currencies, an
\* unallocated account, an empty region, a region RegionId rejects, a
\* negative credit that rounds away from zero, two exact ties (one rounds
\* down to even, one up to even), negative zero, a reservation fee
\* (commitment), a line item type the library does not know (unclassified),
\* and lines sharing a key.
RowsConservation == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(2, 0), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "EUR", "222", "", "Tax", FALSE, Dbl(-5, 1), Dbl(1, 0), "none", FALSE),
    Row("2026-01", "USD", "222", "us-east-1", "Credit", FALSE, Dbl(-17, 2), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "", "global", "SavingsPlanNegation", FALSE, Dbl(0, 0), Dbl(1, 0), "none", FALSE),
    Row("2026-01", "USD", "111", "edge", "Fee", TRUE, Dbl(25, 2), Dbl(1, 0), "none", FALSE),
    Row("2026-01", "EUR", "111", "us-east-1", "NewLineItemType", FALSE, Dbl(35, 2), Dbl(1, 0), "k1", FALSE)}

\* Row-level refusal model: one valid row and one row per row-level refusal.
RowsRefusal == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(15, 1), Dbl(1, 0), "k1", FALSE),
    Row("2026-02", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(1, 0), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, NaN, Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, PosInf, Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(3, 0), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(1, 0), Dbl(1, 0), "k1", TRUE)}

\* Environment-fault model: small pool so every fault meets every position.
RowsFaults == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(15, 1), Dbl(1, 0), "k1", FALSE),
    Row("2026-02", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(1, 0), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(1, 0), Dbl(1, 0), "k1", TRUE)}

\* Usage-amount refusal model: finite cost, non-finite usage amount, so the
\* refusal comes from the usage conversion alone (one row each, for a witness).
RowsUsageNan == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(2, 0), NaN, "k1", FALSE)}
RowsUsageInf == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(2, 0), PosInf, "k1", FALSE)}

---------------------------------------------------------------------------
(* Pure helpers.                                                           *)

RECURSIVE Pow10(_)
Pow10(n) == IF n = 0 THEN 1 ELSE 10 * Pow10(n - 1)

Abs(x) == IF x < 0 THEN -x ELSE x
Sign(x, m) == IF x < 0 THEN -m ELSE m

\* Scale the shortest decimal u * 10^-f to s fractional digits, rounding
\* half to even on the decimal digits (the specification).
RoundHalfEven(u, f, s) ==
    IF f <= s THEN u * Pow10(s - f)
    ELSE LET m == Pow10(f - s)
             q == Abs(u) \div m
             r == Abs(u) % m
         IN  Sign(u, IF 2 * r > m \/ (2 * r = m /\ q % 2 = 1) THEN q + 1 ELSE q)

\* Regression only: drop the excess digits.
Truncate(u, f, s) ==
    IF f <= s THEN u * Pow10(s - f) ELSE Sign(u, Abs(u) \div Pow10(f - s))

\* The double-to-decimal rule (the specification).
Conv(d) ==
    IF d.k # "fin" THEN [ok |-> FALSE, v |-> 0, why |-> "nonfinite"]
    ELSE LET v == RoundHalfEven(d.u, d.f, MaxFrac) IN
         IF Abs(v) > MaxLine THEN [ok |-> FALSE, v |-> 0, why |-> "out_of_range"]
         ELSE [ok |-> TRUE, v |-> v, why |-> "ok"]

\* The usage-amount conversion (finance::bill bills the cost, not usage): the
\* non-finite check only, with no per-line bound, matching double_to_decimal.
ConvUsage(d) ==
    IF d.k # "fin" THEN [ok |-> FALSE, v |-> 0, why |-> "nonfinite"]
    ELSE [ok |-> TRUE, v |-> RoundHalfEven(d.u, d.f, MaxFrac), why |-> "ok"]

\* The double had more than MaxFrac fractional digits and was rounded.
Rounded(d) == d.k = "fin" /\ d.f > MaxFrac

\* What the reader actually does (differs from Conv only under faults).
ReaderConv(d) ==
    LET v == IF FaultTruncateDigits THEN Truncate(d.u, d.f, MaxFrac)
             ELSE RoundHalfEven(d.u, d.f, MaxFrac)
    IN  IF d.k # "fin" THEN [ok |-> FALSE, v |-> 0, why |-> "nonfinite"]
        ELSE IF Abs(v) > MaxLine /\ ~FaultNoLineBound
             THEN [ok |-> FALSE, v |-> 0, why |-> "out_of_range"]
        ELSE [ok |-> TRUE, v |-> v, why |-> "ok"]

\* finance::charge_category::classify_cur_line (charge_category/decision.rs
\* charge_types! and classify): the whole table.
Classify(lit, res) ==
    CASE lit \in {"Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"} -> "usage"
      [] lit = "Credit" -> "credit"
      [] lit = "Refund" -> "refund"
      [] lit = "Tax"    -> "tax"
      [] lit = "Fee" /\ res -> "commitment"
      [] lit \in {"Fee", "FlatRateSubscription", "FlateRateSubscription"} -> "fee"
      [] lit \in {"Discount", "EdpDiscount", "PrivateRateDiscount",
                  "BundledDiscount", "SavingsPlanNegation"} -> "discount"
      [] lit \in {"RIFee", "SavingsPlanRecurringFee", "SavingsPlanUpfrontFee",
                  "CommitmentFee"} -> "commitment"
      [] OTHER -> "unclassified"

\* finance::region_allocation::classify_bill_region_mapping.
RegionBucket(r) ==
    CASE r = "global" -> "global"
      [] r = "" -> "unknown"
      [] r \in ValidRegions -> r
      [] OTHER -> "unallocated"
\* AccountIdentity::UnallocatedAccount when line_item_usage_account_id is null.
AccountBucket(a) == IF a = "" THEN "unallocated" ELSE a

\* Candidate join verdict for one line against a key set.  normalize_cur_line
\* returns Unmatched(MissingAccount) without a usage account, and Unmatched
\* when the identity does not normalize (key "none").
Verdict(l, keys) ==
    IF l.acct = "unallocated" \/ l.key = "none" THEN "unnormalized"
    ELSE IF l.key \in keys THEN "matched"
    ELSE "not_stored"

PartSeq(S) == LET RECURSIVE Build(_, _)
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
             [] fault = "count_low" /\ TotalListedRows > 0 -> TotalListedRows - 1
             [] OTHER -> TotalListedRows

RECURSIVE SumAmt(_)
SumAmt(S) == IF S = {} THEN 0
             ELSE LET l == CHOOSE x \in S : TRUE IN l.amt + SumAmt(S \ {l})

Exact(l) == l.cost.u * Pow10(ExactScale - l.cost.f)
RECURSIVE SumExact(_)
SumExact(S) == IF S = {} THEN 0
               ELSE LET l == CHOOSE x \in S : TRUE IN Exact(l) + SumExact(S \ {l})

\* `row` is the global 1-based row number in manifest read order.
MkLine(p, i, v, row) ==
    LET r == content[p][i] IN
    [id |-> <<p, i>>, row |-> row, part |-> p, period |-> r.period, cur |-> r.cur,
     acct |-> AccountBucket(r.acct), region |-> RegionBucket(r.region),
     cat |-> Classify(r.lit, r.res), cost |-> r.cost, key |-> r.key,
     bad |-> r.bad, amt |-> v]

LineOf(id) == CHOOSE l \in lines : l.id = id

---------------------------------------------------------------------------
(* Expected behaviour, computed directly from the inputs.                  *)

PartFault(p) == IF p = faultPart /\ fault \in PartFaults THEN fault ELSE "ok"

RECURSIVE ScanRows(_, _, _), ScanParts(_, _)
ScanRows(rs, i, n) ==
    IF i > Len(rs) THEN [why |-> "ok", count |-> n]
    ELSE IF n + 1 > MaxRows THEN [why |-> "too_many_rows", count |-> n]
    ELSE IF rs[i].period # Target THEN [why |-> "wrong_period", count |-> n]
    ELSE IF ~Conv(rs[i].cost).ok THEN [why |-> Conv(rs[i].cost).why, count |-> n]
    ELSE IF ~ConvUsage(rs[i].usage).ok
    THEN [why |-> ConvUsage(rs[i].usage).why, count |-> n]
    ELSE ScanRows(rs, i + 1, n + 1)

ScanParts(ps, n) ==
    IF ps = <<>> THEN [why |-> "ok", count |-> n]
    ELSE LET p == Head(ps) IN
         IF PartFault(p) # "ok" THEN [why |-> PartFault(p), count |-> n]
         ELSE LET r == ScanRows(content[p], 1, n) IN
              IF r.why # "ok" THEN r ELSE ScanParts(Tail(ps), r.count)

ExpectedLines ==
    UNION {{MkLine(p, i, Conv(content[p][i].cost).v, 0) : i \in 1..Len(content[p])}
           : p \in listed}

\* The one refusal reason the command must report, or "none".
ExpectedReason ==
    IF fault \in ManifestFaults THEN fault
    ELSE IF Cardinality(listed) > MaxParts THEN "too_many_parts"
    ELSE IF Claimed > MaxRows THEN "too_many_rows"
    ELSE LET r == ScanParts(ListedSeq, 0) IN
         IF r.why # "ok" THEN r.why
         ELSE IF r.count # Claimed THEN "row_count_mismatch"
         ELSE IF r.count = 0 THEN "empty_period"
         ELSE IF \E l \in ExpectedLines : l.bad THEN "invalid_line"
         ELSE IF useDb /\ fault = "db_fail" THEN "db_unavailable"
         ELSE "none"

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
     rndN |-> [c \in Currencies |-> Cardinality({l \in EL : l.cur = c /\ Rounded(l.cost)})],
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
    /\ faultPart \in FaultParts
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
    /\ rndN = Zero(Currencies)
    /\ matched = 0 /\ unmatched = 0
    /\ verdicts = {}
    /\ taken = {}
    /\ out = NoOutput

Inputs == <<listed, content, fault, faultPart, useDb>>
Acc == <<curTot, acctTot, regTot, catTot, catN, rndN, matched, unmatched, verdicts, taken>>

Refuse(why) ==
    /\ phase' = "refused" /\ reason' = why
    /\ UNCHANGED <<Inputs, db, snap, todo, curPart, pos, count, lines, pending, Acc, out>>

\* src/cost_command.rs: locate exactly one manifest, parse it, check the
\* data-file list (format, location, duplicates, count) and rowCount.
ReadManifest ==
    /\ phase = "start"
    /\ CASE fault \in ManifestFaults -> Refuse(fault)
         [] Cardinality(listed) > MaxParts -> Refuse("too_many_parts")
         [] Claimed > MaxRows /\ ~FaultTruncate -> Refuse("too_many_rows")
         [] OTHER -> /\ phase' = "open"
                     /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos,
                                    count, lines, pending, Acc, out>>

\* Open the next listed part; check existence, readability and schema.
OpenPart ==
    /\ phase = "open"
    /\ IF todo = <<>>
       THEN /\ phase' = "validate"
            /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos, count,
                           lines, pending, Acc, out>>
       ELSE LET p == Head(todo) IN
            IF PartFault(p) # "ok"
            THEN Refuse(PartFault(p))
            ELSE /\ phase' = "rows" /\ curPart' = p /\ pos' = 1
                 /\ todo' = Tail(todo)
                 /\ UNCHANGED <<Inputs, db, snap, reason, count, lines,
                                pending, Acc, out>>

\* Project one row; convert its cost; enforce row bound, period and Conv.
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
            ELSE IF ~ConvUsage(r.usage).ok
            THEN Refuse(ConvUsage(r.usage).why)
            ELSE /\ lines' = lines \cup {MkLine(curPart, pos, c.v,
                                     IF FaultLocalRowNumbers THEN pos ELSE count + 1)}
                 /\ pos' = pos + 1 /\ count' = count + 1
                 /\ UNCHANGED <<Inputs, db, snap, phase, reason, todo, curPart,
                                pending, Acc, out>>

\* Whole-export checks after the last part, then the library ledger
\* (reconcile_bill_exports adapts every row; any rejection refuses).
Validate ==
    /\ phase = "validate"
    /\ CASE count # Claimed /\ ~FaultSkipCountCheck -> Refuse("row_count_mismatch")
         [] lines = {} -> Refuse("empty_period")
         [] \E l \in lines : l.bad -> Refuse("invalid_line")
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
         /\ rndN' = [rndN EXCEPT ![l.cur] =
                        @ + (IF Rounded(l.cost) /\ ~FaultHideRounding THEN 1 ELSE 0)]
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
                   lines, curTot, acctTot, regTot, catTot, catN, rndN, matched,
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
     catN |-> catN, rndN |-> rndN, matched |-> matched, unmatched |-> unmatched,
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
    /\ rndN \in [Currencies -> Nat]
    /\ snap \subseteq KeyPool /\ db \subseteq KeyPool

Folded == {l \in lines : l.id \in taken}
Settled == phase \in {"emit", "done"}

\* Only rows of the requested billing period are ever accepted.
OnlyTargetPeriod == \A l \in lines : l.period = Target

\* Every accepted amount is Conv of its double.
ExactAmounts == \A l \in lines : Conv(l.cost).ok /\ l.amt = Conv(l.cost).v

\* Only parts the manifest lists are read.
OnlyListedParts == \A l \in lines : l.part \in listed

\* Row numbers are global and dense in read order, so no two parts can
\* produce the same ledger fingerprint (bill/source_identity.rs) and no row
\* number repeats inside a part.
GlobalRowNumbers == {l.row : l \in lines} = 1..Cardinality(lines)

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

\* Rounding is never silent: the report counts the rounded lines per
\* currency ...
RoundingDisclosed ==
    \A c \in Currencies : rndN[c] = Cardinality({l \in Folded : l.cur = c /\ Rounded(l.cost)})

\* ... and each currency total is within half a unit of MONEY_SCALE per
\* rounded line of the exact sum of the shortest decimals.
RoundingBounded ==
    \A c \in Currencies :
        2 * Abs(curTot[c] * Pow10(ExactScale - MaxFrac)
                - SumExact({l \in Folded : l.cur = c}))
            <= rndN[c] * Pow10(ExactScale - MaxFrac)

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

\* Output only on success.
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

\* A report with two currencies, an unknown region, an unallocated account,
\* a rounded line and both matched and unmatched candidates.
NotReachedRichReport ==
    ~(/\ phase = "done" /\ useDb
      /\ \E l1, l2 \in lines : l1.cur # l2.cur
      /\ \E l \in lines : l.region = "unknown"
      /\ \E l \in lines : l.acct = "unallocated"
      /\ \E c \in Currencies : rndN[c] > 0
      /\ matched > 0 /\ unmatched > 0)

\* A report with a commitment line, an unclassified line and a region that
\* RegionId rejects.
NotReachedCategoryReport ==
    ~(/\ phase = "done"
      /\ catN["commitment"] > 0 /\ catN["unclassified"] > 0
      /\ \E l \in lines : l.region = "unallocated")

\* A database change after the snapshot that the report does not see.
NotReachedSnapshotIsolation ==
    ~(phase = "done" /\ useDb /\ db # snap /\ matched > 0)

\* A report without --database-env.
NotReachedReportWithoutDb == ~(phase = "done" /\ ~useDb)

=============================================================================
