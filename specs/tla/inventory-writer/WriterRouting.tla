------------------------ MODULE WriterRouting ------------------------
EXTENDS Naturals, Sequences, FiniteSets

\* Producer::lane and WriterHandle::flush_scope. The two bulk commands
\* represent the two ordinary hash buckets. Two scopes share the third lane.
\* Peer is an independent operation, while page, terminal and flush use
\* one scope. Terminal represents either a final page or finish_scope.
\* Model commands after byte admission. A lane retains its head until the
\* backend settles it, abstracting batch size and transaction outcome.
CONSTANTS TokenOnly, HashAll
Bulk == {"bulk0", "bulk1"}
Chain == {"page", "terminal"}
Commands == Bulk \cup Chain \cup {"peer", "flush"}
Lanes == 0..2
Route(c) ==
    IF c \in Bulk
    THEN IF HashAll THEN 2 ELSE IF c = "bulk0" THEN 0 ELSE 1
    ELSE IF TokenOnly /\ c \in {"terminal", "flush"} THEN 0 ELSE 2

VARIABLES queues, submitted, settled, before
vars == <<queues, submitted, settled, before>>

Init ==
    /\ queues = [l \in Lanes |-> <<>>]
    /\ submitted = {}
    /\ settled = {}
    /\ before = {}

Submit(c) ==
    LET l == Route(c) IN
    /\ c \notin submitted
    /\ c = "terminal" => "page" \in settled
    /\ Len(queues[l]) < 2
    /\ queues' = [queues EXCEPT ![l] = Append(@, c)]
    /\ submitted' = submitted \cup {c}
    /\ before' = IF c = "flush" THEN submitted \cap Chain ELSE before
    /\ UNCHANGED settled

Settle(l) ==
    /\ queues[l] # <<>>
    /\ settled' = settled \cup {Head(queues[l])}
    /\ queues' = [queues EXCEPT ![l] = Tail(@)]
    /\ UNCHANGED <<submitted, before>>

Next == (\E c \in Commands : Submit(c)) \/ (\E l \in Lanes : Settle(l))
        \/ (settled = Commands /\ UNCHANGED vars)

\* Weak fairness applies to each nonempty lane independently. Admission
\* may stop at any point, but accepted commands still have to settle.
Spec == Init /\ [][Next]_vars /\ \A l \in Lanes : WF_vars(Settle(l))
Settles == \A c \in Commands : (c \in submitted) ~> (c \in settled)
FlushCoversPrior == "flush" \in settled => before \subseteq settled
RangeOf(q) == {q[i] : i \in DOMAIN q}
NoLostCommands == /\ settled \subseteq submitted
                  /\ submitted \ settled = UNION {RangeOf(queues[l]) : l \in Lanes}
                  /\ Cardinality(submitted \ settled) = Len(queues[0]) + Len(queues[1]) + Len(queues[2])
BulkPreserved == /\ "bulk0" \notin RangeOf(queues[1]) \cup RangeOf(queues[2])
                 /\ "bulk1" \notin RangeOf(queues[0]) \cup RangeOf(queues[2])
=====================================================================
