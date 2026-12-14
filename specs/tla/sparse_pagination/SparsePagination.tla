-------------------- MODULE SparsePagination --------------------
(***************************************************************************)
(* Rolling read-ahead for empty continuation pages.                         *)
(*                                                                         *)
(* One lease owns an ordered cursor chain. Successful empty responses may  *)
(* be staged while one durable write is stalled. Only the head stage may  *)
(* enter the single writer. A nonempty response is handed to the ordinary *)
(* page path and closes speculative reads. Final page and page budget also *)
(* close reads while already staged empty results may drain.                *)
(*                                                                         *)
(* Reads are abstracted at staging. An outstanding request can finish      *)
(* before cancellation is sampled. A data page or read failure goes to    *)
(* ordinary settlement in order. Durable counts ordered receipts including *)
(* final outcomes. Further work outside the sparse loop is omitted.       *)
(* A failed write or stale receipt drops unacknowledged stages. A stale   *)
(* receipt revokes the lease. Cancellation stops reads and drops buffered *)
(* tail, but permits the already submitted write and one retained         *)
(* successor to settle with keep=false. A locally observed token cycle   *)
(* stops reads until the store resolves it. Only response tokens enter    *)
(* the local set. The store also knows tokens from earlier claims. It      *)
(* is assumed that a failed receipt is definitive. Ambiguous COMMIT       *)
(* acknowledgements are outside this model.                                *)
(***************************************************************************)
EXTENDS Naturals, Sequences

CONSTANTS
  CursorSet,
  InitialCursor,
  NoCursor,
  PageBudget,
  ReadAheadLimit

ASSUME
  /\ CursorSet # {}
  /\ InitialCursor \in CursorSet
  /\ NoCursor \notin CursorSet
  /\ PageBudget \in Nat \ {0}
  /\ ReadAheadLimit \in Nat \ {0}

VARIABLES
  leaseAuthority,
  reading,
  cursor,
  seenCursors,
  lastWasEmpty,
  pagesRead,
  staged,
  durable,
  handoffPage,
  writeBusy,
  writePage,
  writeAttempts,
  renewals,
  halted,
  reason,
  writesAtHalt,
  renewalsAtHalt,
  attemptsAtRevoke,
  renewalsAtRevoke,
  cancelSuccessor

vars == <<
  leaseAuthority, reading, cursor, seenCursors, lastWasEmpty, pagesRead,
  staged, durable, handoffPage, writeBusy, writePage, writeAttempts,
  renewals, halted, reason, writesAtHalt, renewalsAtHalt,
  attemptsAtRevoke, renewalsAtRevoke, cancelSuccessor
>>

Reasons == {"running", "handoff", "final", "budget", "cancelled",
            "failure", "stale", "cyclePending", "cycle"}
CursorDomain == CursorSet \cup {NoCursor}

Init ==
  /\ leaseAuthority = TRUE
  /\ reading = TRUE
  /\ cursor = InitialCursor
  /\ seenCursors = {}
  /\ lastWasEmpty = TRUE
  /\ pagesRead = 0
  /\ staged = <<>>
  /\ durable = <<>>
  /\ handoffPage = 0
  /\ writeBusy = FALSE
  /\ writePage = 0
  /\ writeAttempts = 0
  /\ renewals = 0
  /\ halted = FALSE
  /\ reason = "running"
  /\ writesAtHalt = 0
  /\ renewalsAtHalt = 0
  /\ attemptsAtRevoke = 0
  /\ renewalsAtRevoke = 0
  /\ cancelSuccessor = FALSE

Capacity == ReadAheadLimit + (IF writeBusy THEN 1 ELSE 0)

CanRead ==
  /\ reading
  /\ leaseAuthority
  /\ ~halted
  /\ reason = "running"
  /\ lastWasEmpty
  /\ pagesRead < PageBudget
  /\ Len(staged) < Capacity

ReadEmpty(next) ==
  /\ CanRead
  /\ next \in CursorDomain
  /\ (next = NoCursor \/ next \notin seenCursors)
  /\ LET page == pagesRead + 1
     IN /\ pagesRead' = page
        /\ staged' = Append(staged, page)
        /\ seenCursors' = IF next = NoCursor THEN seenCursors ELSE seenCursors \cup {next}
        /\ cursor' = next
        /\ lastWasEmpty' = TRUE
        /\ IF next = NoCursor
              THEN /\ reading' = FALSE
                   /\ reason' = "final"
              ELSE IF page = PageBudget
                   THEN /\ reading' = FALSE
                        /\ reason' = "budget"
                   ELSE /\ reading' = TRUE
                        /\ reason' = "running"
  /\ UNCHANGED <<leaseAuthority, durable, handoffPage, writeBusy,
                  writePage, writeAttempts, renewals, halted, writesAtHalt,
                  renewalsAtHalt, attemptsAtRevoke, renewalsAtRevoke,
                  cancelSuccessor>>

ReadHandoff ==
  /\ CanRead
  /\ pagesRead < PageBudget
  /\ pagesRead' = pagesRead + 1
  /\ handoffPage' = pagesRead + 1
  /\ staged' = Append(staged, pagesRead + 1)
  /\ reading' = FALSE
  /\ cursor' = NoCursor
  /\ UNCHANGED seenCursors
  /\ lastWasEmpty' = FALSE
  /\ reason' = "handoff"
  /\ UNCHANGED <<leaseAuthority, durable, writeBusy, writePage,
                  writeAttempts, renewals, halted, writesAtHalt,
                  renewalsAtHalt, attemptsAtRevoke, renewalsAtRevoke,
                  cancelSuccessor>>

ReadCycle(next) ==
  /\ CanRead
  /\ next \in CursorSet
  /\ next \in seenCursors
  /\ pagesRead < PageBudget
  /\ pagesRead' = pagesRead + 1
  /\ UNCHANGED seenCursors
  /\ cursor' = next
  /\ reading' = FALSE
  /\ lastWasEmpty' = FALSE
  /\ staged' = Append(staged, pagesRead + 1)
  /\ reason' = "cyclePending"
  /\ UNCHANGED <<leaseAuthority, durable, handoffPage, writeBusy,
                  writePage, writeAttempts,
                  renewals, halted, writesAtHalt, renewalsAtHalt,
                  attemptsAtRevoke, renewalsAtRevoke, cancelSuccessor>>

StartWrite ==
  /\ leaseAuthority
  /\ ~halted
  /\ ~writeBusy
  /\ Len(staged) > 0
  /\ (reason # "cancelled" \/ cancelSuccessor)
  /\ Head(staged) = Len(durable) + 1
  /\ writeBusy' = TRUE
  /\ writePage' = Head(staged)
  /\ writeAttempts' = writeAttempts + 1
  /\ cancelSuccessor' = IF reason = "cancelled" THEN FALSE ELSE cancelSuccessor
  /\ UNCHANGED <<leaseAuthority, reading, cursor, seenCursors,
                  lastWasEmpty, pagesRead, staged, durable, handoffPage,
                  renewals, halted, reason, writesAtHalt, renewalsAtHalt,
                  attemptsAtRevoke, renewalsAtRevoke>>

WriteAck ==
  /\ writeBusy
  /\ leaseAuthority
  /\ ~halted
  /\ writePage = Head(staged)
  /\ writePage = Len(durable) + 1
  /\ durable' = Append(durable, writePage)
  /\ staged' = Tail(staged)
  /\ writeBusy' = FALSE
  /\ writePage' = 0
  /\ IF reason = "cyclePending" /\ writePage = pagesRead
        THEN reason' = "cycle"
        ELSE UNCHANGED reason
  /\ UNCHANGED <<leaseAuthority, reading, cursor, seenCursors,
                  lastWasEmpty, pagesRead, handoffPage, writeAttempts,
                  renewals, halted, writesAtHalt, renewalsAtHalt,
                  attemptsAtRevoke, renewalsAtRevoke, cancelSuccessor>>

WriteFailure ==
  /\ writeBusy
  /\ halted' = TRUE
  /\ reading' = FALSE
  /\ reason' = "failure"
  /\ staged' = <<>>
  /\ writeBusy' = FALSE
  /\ writePage' = 0
  /\ writesAtHalt' = writeAttempts
  /\ renewalsAtHalt' = renewals
  /\ UNCHANGED <<leaseAuthority, cursor, seenCursors, lastWasEmpty,
                  pagesRead, durable, handoffPage, writeAttempts, renewals,
                  attemptsAtRevoke, renewalsAtRevoke, cancelSuccessor>>

StaleReceipt ==
  /\ writeBusy
  /\ halted' = TRUE
  /\ leaseAuthority' = FALSE
  /\ reading' = FALSE
  /\ reason' = "stale"
  /\ staged' = <<>>
  /\ writeBusy' = FALSE
  /\ writePage' = 0
  /\ writesAtHalt' = writeAttempts
  /\ renewalsAtHalt' = renewals
  /\ attemptsAtRevoke' = writeAttempts
  /\ renewalsAtRevoke' = renewals
  /\ UNCHANGED <<cursor, seenCursors, lastWasEmpty, pagesRead, durable,
                  handoffPage, writeAttempts, renewals, cancelSuccessor>>

Cancel ==
  /\ ~halted
  /\ reason # "cancelled"
  /\ reading' = FALSE
  /\ reason' = "cancelled"
  /\ staged' = IF writeBusy
                  THEN IF Len(staged) > 1
                         THEN <<Head(staged), staged[2]>>
                         ELSE staged
                  ELSE IF Len(staged) > 0 THEN <<Head(staged)>> ELSE <<>>
  /\ cancelSuccessor' = (Len(staged) > (IF writeBusy THEN 1 ELSE 0))
  /\ UNCHANGED <<leaseAuthority, cursor, seenCursors, lastWasEmpty,
                  pagesRead, durable, handoffPage, writeBusy, writePage,
                  writeAttempts, renewals, halted, writesAtHalt,
                  renewalsAtHalt, attemptsAtRevoke, renewalsAtRevoke>>

Renew ==
  /\ ~writeBusy
  /\ reading
  /\ Len(staged) = 0
  /\ leaseAuthority
  /\ ~halted
  /\ reason # "cancelled"
  /\ renewals = 0
  /\ renewals' = 1
  /\ UNCHANGED <<leaseAuthority, reading, cursor, seenCursors,
                  lastWasEmpty, pagesRead, staged, durable, handoffPage,
                  writeBusy, writePage, writeAttempts, halted, reason,
                  writesAtHalt, renewalsAtHalt, attemptsAtRevoke,
                  renewalsAtRevoke, cancelSuccessor>>

ReadResponse ==
  \/ (\E next \in CursorDomain : ReadEmpty(next))
  \/ (\E next \in CursorSet : ReadCycle(next))
  \/ ReadHandoff

WriterStep == StartWrite \/ WriteAck \/ WriteFailure \/ StaleReceipt

TerminalStutter ==
  /\ ~reading
  /\ ~writeBusy
  /\ Len(staged) = 0
  /\ UNCHANGED vars

Next ==
  \/ ReadResponse
  \/ WriterStep
  \/ Cancel
  \/ Renew
  \/ TerminalStutter

TypeOK ==
  /\ leaseAuthority \in BOOLEAN
  /\ reading \in BOOLEAN
  /\ cursor \in CursorDomain
  /\ seenCursors \subseteq CursorSet
  /\ lastWasEmpty \in BOOLEAN
  /\ pagesRead \in 0..PageBudget
  /\ staged \in Seq(1..PageBudget)
  /\ Len(staged) <= PageBudget
  /\ durable \in Seq(1..PageBudget)
  /\ Len(durable) <= PageBudget
  /\ handoffPage \in 0..PageBudget
  /\ writeBusy \in BOOLEAN
  /\ writePage \in 0..PageBudget
  /\ writeAttempts \in 0..PageBudget
  /\ renewals \in 0..1
  /\ halted \in BOOLEAN
  /\ reason \in Reasons
  /\ writesAtHalt \in 0..PageBudget
  /\ renewalsAtHalt \in 0..1
  /\ attemptsAtRevoke \in 0..PageBudget
  /\ renewalsAtRevoke \in 0..1
  /\ cancelSuccessor \in BOOLEAN

DurablePrefix ==
  /\ durable = [i \in 1..Len(durable) |-> i]
  /\ Len(durable) <= pagesRead

StagedOrdered ==
  /\ staged = [i \in 1..Len(staged) |-> Len(durable) + i]
  /\ Len(durable) + Len(staged) <= pagesRead

SingleWriterOrder ==
  IF writeBusy
    THEN /\ writePage = Head(staged)
         /\ writePage = Len(durable) + 1
    ELSE writePage = 0

ReadAheadBound == Len(staged) <= (ReadAheadLimit + IF writeBusy THEN 1 ELSE 0)

ReadOnlyAfterEmpty == reading => lastWasEmpty

StopBound ==
  reason = "cancelled" =>
    /\ ~reading
    /\ Len(staged) <= (IF writeBusy THEN 2 ELSE 1)

CycleBound ==
  reason \in {"cyclePending", "cycle"} => ~reading

HandoffStopsReads == handoffPage > 0 => /\ ~reading
                                      /\ handoffPage = pagesRead

DiscardOnHalt ==
  halted => /\ staged = <<>>
            /\ ~writeBusy
            /\ ~reading

NoEffectsAfterHalt ==
  halted => /\ writeAttempts = writesAtHalt
            /\ renewals = renewalsAtHalt

NoEffectsAfterRevoke ==
  ~leaseAuthority => /\ writeAttempts = attemptsAtRevoke
                      /\ renewals = renewalsAtRevoke

WriteCountBound == writeAttempts <= Len(durable) + 1

EventuallySettles ==
  <> (halted \/ (~reading /\ Len(staged) = 0 /\ ~writeBusy))

Spec ==
  /\ Init
  /\ [][Next]_vars
  /\ WF_vars(ReadResponse)
  /\ WF_vars(WriterStep)

=======================================================================
