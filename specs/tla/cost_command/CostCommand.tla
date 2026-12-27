---------------------------- MODULE CostCommand ----------------------------
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS
    Target,
    Parts,
    MaxPartRows,
    RowPool,
    ListedChoices,
    Faults,
    FaultParts,
    KeyPool,
    ValidRegions,
    Currencies, AccountBuckets, RegionBuckets, Categories,
    MaxRows,
    MaxParts,
    MaxLine,
    MaxMoney,
    MaxFrac,
    ExactScale,
    FaultDropLine, FaultMixCurrency, FaultAcceptWrongPeriod, FaultTruncate,
    FaultTruncateDigits, FaultHideRounding, FaultPerLineDbRead,
    FaultReadUnlisted, FaultSkipCountCheck, FaultNoLineBound,
    FaultLocalRowNumbers,
    WitnessReason

ASSUME MaxRows * MaxLine <= MaxMoney
ASSUME MaxFrac \in Nat /\ MaxRows \in Nat \ {0} /\ ExactScale >= MaxFrac
ASSUME \A r \in RowPool : r.cost.f <= ExactScale

VARIABLES
    listed,
    content,
    fault,
    faultPart,
    useDb,
    db,
    snap,
    phase,
    reason,
    todo,
    curPart, pos, count,
    lines,
    pending,
    curTot, acctTot, regTot, catTot, catN, rndN,
    matched, unmatched,
    verdicts,
    taken,
    out

vars == <<listed, content, fault, faultPart, useDb, db, snap, phase, reason,
          todo, curPart, pos, count, lines, pending, curTot, acctTot, regTot,
          catTot, catN, rndN, matched, unmatched, verdicts, taken, out>>

NoOutput == [written |-> FALSE, report |-> "none"]

ManifestFaults == {"no_manifest", "ambiguous_manifest", "bad_manifest",
                   "unsupported_format", "bad_data_file", "duplicate_part"}
PartFaults == {"part_missing", "unreadable_part", "missing_column", "bad_column_type"}

---------------------------------------------------------------------------

Dbl(u, f) == [k |-> "fin", u |-> u, f |-> f]
NaN       == [k |-> "nan", u |-> 0, f |-> 0]
PosInf    == [k |-> "inf", u |-> 0, f |-> 0]

Row(period, cur, acct, region, lit, res, cost, usage, key, bad) ==
    [period |-> period, cur |-> cur, acct |-> acct, region |-> region,
     lit |-> lit, res |-> res, cost |-> cost, usage |-> usage, key |-> key,
     bad |-> bad]

RowsConservation == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(2, 0), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "EUR", "222", "", "Tax", FALSE, Dbl(-5, 1), Dbl(1, 0), "none", FALSE),
    Row("2026-01", "USD", "222", "us-east-1", "Credit", FALSE, Dbl(-17, 2), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "", "global", "SavingsPlanNegation", FALSE, Dbl(0, 0), Dbl(1, 0), "none", FALSE),
    Row("2026-01", "USD", "111", "edge", "Fee", TRUE, Dbl(25, 2), Dbl(1, 0), "none", FALSE),
    Row("2026-01", "EUR", "111", "us-east-1", "NewLineItemType", FALSE, Dbl(35, 2), Dbl(1, 0), "k1", FALSE)}

RowsRefusal == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(15, 1), Dbl(1, 0), "k1", FALSE),
    Row("2026-02", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(1, 0), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, NaN, Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, PosInf, Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(3, 0), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(1, 0), Dbl(1, 0), "k1", TRUE)}

RowsFaults == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(15, 1), Dbl(1, 0), "k1", FALSE),
    Row("2026-02", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(1, 0), Dbl(1, 0), "k1", FALSE),
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(1, 0), Dbl(1, 0), "k1", TRUE)}

RowsUsageNan == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(2, 0), NaN, "k1", FALSE)}
RowsUsageInf == {
    Row("2026-01", "USD", "111", "us-east-1", "Usage", FALSE, Dbl(2, 0), PosInf, "k1", FALSE)}

---------------------------------------------------------------------------

RECURSIVE Pow10(_)
Pow10(n) == IF n = 0 THEN 1 ELSE 10 * Pow10(n - 1)

Abs(x) == IF x < 0 THEN -x ELSE x
Sign(x, m) == IF x < 0 THEN -m ELSE m

RoundHalfEven(u, f, s) ==
    IF f <= s THEN u * Pow10(s - f)
    ELSE LET m == Pow10(f - s)
             q == Abs(u) \div m
             r == Abs(u) % m
         IN  Sign(u, IF 2 * r > m \/ (2 * r = m /\ q % 2 = 1) THEN q + 1 ELSE q)

Truncate(u, f, s) ==
    IF f <= s THEN u * Pow10(s - f) ELSE Sign(u, Abs(u) \div Pow10(f - s))

Conv(d) ==
    IF d.k # "fin" THEN [ok |-> FALSE, v |-> 0, why |-> "nonfinite"]
    ELSE LET v == RoundHalfEven(d.u, d.f, MaxFrac) IN
         IF Abs(v) > MaxLine THEN [ok |-> FALSE, v |-> 0, why |-> "out_of_range"]
         ELSE [ok |-> TRUE, v |-> v, why |-> "ok"]

ConvUsage(d) ==
    IF d.k # "fin" THEN [ok |-> FALSE, v |-> 0, why |-> "nonfinite"]
    ELSE [ok |-> TRUE, v |-> RoundHalfEven(d.u, d.f, MaxFrac), why |-> "ok"]

Rounded(d) == d.k = "fin" /\ d.f > MaxFrac

ReaderConv(d) ==
    LET v == IF FaultTruncateDigits THEN Truncate(d.u, d.f, MaxFrac)
             ELSE RoundHalfEven(d.u, d.f, MaxFrac)
    IN  IF d.k # "fin" THEN [ok |-> FALSE, v |-> 0, why |-> "nonfinite"]
        ELSE IF Abs(v) > MaxLine /\ ~FaultNoLineBound
             THEN [ok |-> FALSE, v |-> 0, why |-> "out_of_range"]
        ELSE [ok |-> TRUE, v |-> v, why |-> "ok"]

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

RegionBucket(r) ==
    CASE r = "global" -> "global"
      [] r = "" -> "unknown"
      [] r \in ValidRegions -> r
      [] OTHER -> "unallocated"
AccountBucket(a) == IF a = "" THEN "unallocated" ELSE a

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

MkLine(p, i, v, row) ==
    LET r == content[p][i] IN
    [id |-> <<p, i>>, row |-> row, part |-> p, period |-> r.period, cur |-> r.cur,
     acct |-> AccountBucket(r.acct), region |-> RegionBucket(r.region),
     cat |-> Classify(r.lit, r.res), cost |-> r.cost, key |-> r.key,
     bad |-> r.bad, amt |-> v]

LineOf(id) == CHOOSE l \in lines : l.id = id

---------------------------------------------------------------------------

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

ReadManifest ==
    /\ phase = "start"
    /\ CASE fault \in ManifestFaults -> Refuse(fault)
         [] Cardinality(listed) > MaxParts -> Refuse("too_many_parts")
         [] Claimed > MaxRows /\ ~FaultTruncate -> Refuse("too_many_rows")
         [] OTHER -> /\ phase' = "open"
                     /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos,
                                    count, lines, pending, Acc, out>>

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
                 THEN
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

Validate ==
    /\ phase = "validate"
    /\ CASE count # Claimed /\ ~FaultSkipCountCheck -> Refuse("row_count_mismatch")
         [] lines = {} -> Refuse("empty_period")
         [] \E l \in lines : l.bad -> Refuse("invalid_line")
         [] OTHER -> /\ phase' = IF useDb THEN "db" ELSE "fold"
                     /\ pending' = {l.id : l \in lines}
                     /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos,
                                    count, lines, Acc, out>>

ReadSnapshot ==
    /\ phase = "db"
    /\ IF fault = "db_fail"
       THEN Refuse("db_unavailable")
       ELSE /\ snap' = db /\ phase' = "fold"
            /\ UNCHANGED <<Inputs, db, reason, todo, curPart, pos, count, lines,
                           pending, Acc, out>>

InRange(x) == Abs(x) <= MaxMoney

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

DropLine(id) ==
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

Emit ==
    /\ phase = "emit"
    /\ out' = [written |-> TRUE, report |-> Render] /\ phase' = "done"
    /\ UNCHANGED <<Inputs, db, snap, reason, todo, curPart, pos, count, lines,
                   pending, Acc>>

DbChanges ==
    /\ phase \notin {"done", "refused"}
    /\ db' \in SUBSET KeyPool /\ db' # db
    /\ UNCHANGED <<Inputs, snap, phase, reason, todo, curPart, pos, count, lines,
                   pending, Acc, out>>

Next == ReadManifest \/ OpenPart \/ ReadRow \/ Validate \/ ReadSnapshot
        \/ Fold \/ Emit \/ DbChanges

Spec == Init /\ [][Next]_vars

---------------------------------------------------------------------------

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

OnlyTargetPeriod == \A l \in lines : l.period = Target

ExactAmounts == \A l \in lines : Conv(l.cost).ok /\ l.amt = Conv(l.cost).v

OnlyListedParts == \A l \in lines : l.part \in listed

GlobalRowNumbers == {l.row : l \in lines} = 1..Cardinality(lines)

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

CategoryPartition ==
    /\ \A g \in Categories : catN[g] = Cardinality({l \in Folded : l.cat = g})
    /\ \A l \in lines : l.cat \in Categories

RoundingDisclosed ==
    \A c \in Currencies : rndN[c] = Cardinality({l \in Folded : l.cur = c /\ Rounded(l.cost)})

RoundingBounded ==
    \A c \in Currencies :
        2 * Abs(curTot[c] * Pow10(ExactScale - MaxFrac)
                - SumExact({l \in Folded : l.cur = c}))
            <= rndN[c] * Pow10(ExactScale - MaxFrac)

CandidatePartition ==
    /\ useDb => matched + unmatched = Cardinality({v[1] : v \in verdicts})
    /\ Settled /\ useDb => matched + unmatched = Cardinality(lines)
    /\ ~useDb => matched = 0 /\ unmatched = 0

OneSnapshot ==
    \A v \in verdicts : useDb => v[2] = Verdict(LineOf(v[1]), snap)

NoTruncation == phase = "done" => Cardinality(lines) = TotalListedRows

ManifestRowCountAgrees == phase = "done" => count = Claimed

OverflowUnreachable == reason # "overflow"

OutputOnlyWhenDone ==
    /\ out.written <=> (phase = "done")
    /\ phase = "refused" => out = NoOutput

AcceptanceExact ==
    /\ phase = "refused" => reason = ExpectedReason
    /\ phase = "done" => ExpectedReason = "none" /\ out.report = Expected

---------------------------------------------------------------------------

NotReachedRefusal == ~(phase = "refused" /\ reason = WitnessReason)

NotReachedRichReport ==
    ~(/\ phase = "done" /\ useDb
      /\ \E l1, l2 \in lines : l1.cur # l2.cur
      /\ \E l \in lines : l.region = "unknown"
      /\ \E l \in lines : l.acct = "unallocated"
      /\ \E c \in Currencies : rndN[c] > 0
      /\ matched > 0 /\ unmatched > 0)

NotReachedCategoryReport ==
    ~(/\ phase = "done"
      /\ catN["commitment"] > 0 /\ catN["unclassified"] > 0
      /\ \E l \in lines : l.region = "unallocated")

NotReachedSnapshotIsolation ==
    ~(phase = "done" /\ useDb /\ db # snap /\ matched > 0)

NotReachedReportWithoutDb == ~(phase = "done" /\ ~useDb)

=============================================================================
