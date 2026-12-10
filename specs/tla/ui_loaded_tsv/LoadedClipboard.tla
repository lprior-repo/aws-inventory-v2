---- MODULE LoadedClipboard ----
EXTENDS Naturals, Sequences, TLC
CONSTANT SkipOversize, CopyEmpty, CountBeforeBytes, StopEarly, ByteCap, TraceByteGuard
VARIABLES requested, loaded, rows, refreshing, sampled, copied, count, clipboard, status, copiedOld
vars == <<requested, loaded, rows, refreshing, sampled, copied, count, clipboard, status, copiedOld>>
Filters == {"a", "b"}
PossibleRows == {<<>>, <<1>>, <<2>>, <<1,2>>, <<2,1>>, <<1,2,3>>, <<1,3>>, <<3,1>>, <<1,3,4>>}
RowCap == 2
HeaderBytes == 1
Bytes(r) == IF r = 2 THEN 6 ELSE 2
RECURSIVE Size(_), Prefix(_, _, _)
Size(s) == IF s = <<>> THEN 0 ELSE Bytes(Head(s)) + Size(Tail(s))
RejectLine(left, lineBytes) == lineBytes > left
Prefix(s, left, skip) ==
    IF s = <<>> THEN <<>>
    ELSE LET lineBytes == Bytes(Head(s))
             stop == RejectLine(left, lineBytes)
             observe == IF TraceByteGuard
                        THEN PrintT(<<"TSV_BYTE_GUARD", ByteCap-left, lineBytes, ByteCap, stop>>)
                        ELSE TRUE
         IN IF observe /\ ~stop
            THEN <<Head(s)>> \o Prefix(Tail(s), left - lineBytes, skip)
            ELSE IF skip THEN Prefix(Tail(s), left, skip)
            ELSE <<>>
Limit(s) == IF Len(s) <= RowCap THEN s ELSE SubSeq(s, 1, RowCap)
Init ==
    /\ requested = "a" /\ loaded = "a" /\ rows \in PossibleRows /\ refreshing = FALSE
    /\ sampled = <<>> /\ copied = <<>> /\ count = 0 /\ clipboard = "unchanged"
    /\ status = "none" /\ copiedOld = FALSE
Request(f) ==
    /\ requested' = f /\ refreshing' = TRUE
    /\ UNCHANGED <<loaded, rows, sampled, copied, count, clipboard, status, copiedOld>>
Deliver(replacement) ==
    /\ refreshing
    /\ loaded' = requested /\ rows' = replacement /\ refreshing' = FALSE
    /\ UNCHANGED <<requested, sampled, copied, count, clipboard, status, copiedOld>>
AppendPage ==
    /\ ~refreshing /\ rows = <<1>>
    /\ rows' = <<1,2,3>>
    /\ UNCHANGED <<requested, loaded, refreshing, sampled, copied, count, clipboard, status, copiedOld>>
Copy ==
    LET result == IF StopEarly THEN <<>> ELSE Prefix(Limit(rows), ByteCap - HeaderBytes, SkipOversize)
        n == IF CountBeforeBytes THEN Len(Limit(rows)) ELSE Len(result)
    IN /\ sampled' = rows /\ copied' = result /\ count' = n
       /\ clipboard' = IF n > 0 \/ CopyEmpty THEN "write" ELSE "unchanged"
       /\ status' = IF n = 0 THEN "empty" ELSE IF n = Len(rows) THEN "allLoaded" ELSE "prefix"
       /\ copiedOld' = (n > 0 /\ loaded # requested)
       /\ UNCHANGED <<requested, loaded, rows, refreshing>>
Next == (\E f \in Filters : Request(f)) \/ (\E page \in PossibleRows : Deliver(page)) \/ AppendPage \/ Copy
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ requested \in Filters /\ loaded \in Filters /\ rows \in PossibleRows /\ refreshing \in BOOLEAN
    /\ sampled \in PossibleRows /\ copied \in PossibleRows /\ count \in 0..RowCap
    /\ clipboard \in {"write", "unchanged"} /\ status \in {"none", "empty", "allLoaded", "prefix"}
    /\ copiedOld \in BOOLEAN
WholePrefix == (copied = SubSeq(sampled, 1, Len(copied))) /\ Len(copied) <= RowCap
ByteBudget == HeaderBytes + Size(copied) <= ByteCap
ReceiptMatches ==
    /\ count = Len(copied)
    /\ (clipboard = "write") = (count > 0)
    /\ status # "none" => status = (IF count = 0 THEN "empty"
        ELSE IF count = Len(sampled) THEN "allLoaded" ELSE "prefix")
LongestPrefix ==
    (status # "none" /\ Len(copied) < Len(Limit(sampled))) =>
        HeaderBytes + Size(copied) + Bytes(sampled[Len(copied)+1]) > ByteCap
NoByteTruncation == ~(status = "prefix" /\ count < Len(Limit(sampled)))
NoPendingOldCopy == ~copiedOld
NoNonemptyPageWithoutCopy == ~(status = "empty" /\ sampled # <<>>)
NoOnlyRowTruncation == ~(status = "prefix" /\ count = RowCap /\ Len(sampled) > RowCap)
====
