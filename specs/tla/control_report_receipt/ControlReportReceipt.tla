------------------------- MODULE ControlReportReceipt -------------------------
EXTENDS Naturals

CONSTANT Mode
VARIABLES stage, read, written, verified, flushed
vars == <<stage, read, written, verified, flushed>>

\* Two declared bytes, one byte per abstract frame. Written counts bytes
\* accepted by the caller-owned sink; it makes no filesystem durability claim.
Init == /\ stage = "header"
        /\ read = 0 /\ written = 0
        /\ verified = FALSE /\ flushed = FALSE

Header == /\ stage = "header"
          /\ stage' = "frame"
          /\ UNCHANGED <<read, written, verified, flushed>>

ReadData == /\ stage = "frame" /\ read < 2
            /\ read' = read + 1
            /\ stage' = "write"
            /\ UNCHANGED <<written, verified, flushed>>

AcceptWrite == /\ stage = "write"
               /\ written' = written + 1
               /\ stage' = IF read < 2 THEN "frame"
                            ELSE IF Mode = "early" THEN "success" ELSE "end"
               /\ UNCHANGED <<read, verified, flushed>>

VerifyEnd == /\ stage = "end"
             /\ verified' = TRUE
             /\ stage' = IF Mode = "no-flush" THEN "success" ELSE "flush"
             /\ UNCHANGED <<read, written, flushed>>

AcceptFlush == /\ stage = "flush"
               /\ stage' = "success" /\ flushed' = TRUE
               /\ UNCHANGED <<read, written, verified>>

\* Invalid header/data/terminator, digest or I/O failure, interruption and
\* deadline all collapse to failure. In-flight write may leave its byte.
Fail == /\ stage \notin {"success", "failure"}
        /\ stage' = "failure"
        /\ (written' = written \/ (stage = "write" /\ written' = written + 1))
        /\ UNCHANGED <<read, verified, flushed>>

Next == Header \/ ReadData \/ AcceptWrite \/ VerifyEnd \/ AcceptFlush \/ Fail
Terminal == /\ stage \in {"success", "failure"} /\ UNCHANGED vars
Spec == Init /\ [][Next \/ Terminal]_vars

TypeOK == /\ stage \in {"header","frame","write","end","flush","success","failure"}
          /\ read \in 0..2 /\ written \in 0..2
          /\ verified \in BOOLEAN /\ flushed \in BOOLEAN
SinkPrefix == written <= read
ReceiptVerified == stage = "success" => written = 2 /\ verified /\ flushed
NoFailurePrefix == stage = "failure" => written = 0
NoSuccessfulReceipt == stage # "success"
=============================================================================
