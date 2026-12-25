---- MODULE RecordBuilder ----
\* Record builder node stack: map/list frames accumulated under a byte, node and
\* operation budget. Every builder operation either succeeds or fails; a failure
\* is recorded cumulatively and marks the builder terminal, unless
\* BUG_NO_TERMINAL suppresses the terminal mark (the bug: a builder that already
\* failed can still report a successful Finish).

EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS
    MaxOps,          \* bound on operations the builder may run
    MaxNodes,        \* bound on accumulated nodes
    MaxDepth,        \* bound on frame stack depth
    MaxBytes,        \* bound on root byte size
    BufferLimit,     \* bound on buffered bytes
    BUG_NO_TERMINAL  \* TRUE: a failure does not mark the builder terminal

ASSUME MaxOps \in 1..8
ASSUME MaxNodes \in 1..MaxOps
ASSUME MaxDepth \in 1..4
ASSUME MaxBytes \in 2..8
ASSUME BufferLimit \in 1..MaxOps
ASSUME BUG_NO_TERMINAL \in BOOLEAN

Keys == {"k1", "k2"}
KeyVals == Keys \cup {"none"}

Frame == [kind: {"map", "list"}, key: KeyVals, keys: SUBSET Keys]

VARIABLES
    failed,      \* builder is terminal-failed
    any_failure, \* a failure operation has occurred (cumulative)
    finished,    \* Finish has run
    finish_ok,   \* Finish reported success
    root,        \* "none" | "done"
    frames,      \* stack of open map/list frames
    buffered,    \* bytes buffered so far
    nodes,       \* nodes accumulated so far
    op_count     \* operations run so far

vars == <<failed, any_failure, finished, finish_ok, root, frames, buffered,
          nodes, op_count>>

\* Safe accessors: defined for an empty stack too, so guards never touch an
\* out-of-domain sequence element.
TopKind == IF Len(frames) >= 1 THEN frames[Len(frames)].kind ELSE "map"
TopKey == IF Len(frames) >= 1 THEN frames[Len(frames)].key ELSE "none"
TopKeys == IF Len(frames) >= 1 THEN frames[Len(frames)].keys ELSE {}
ParentKind == IF Len(frames) >= 2 THEN frames[Len(frames) - 1].kind ELSE "map"
ParentKey == IF Len(frames) >= 2 THEN frames[Len(frames) - 1].key ELSE "none"
ParentKeys == IF Len(frames) >= 2 THEN frames[Len(frames) - 1].keys ELSE {}

KeySize(k) == IF k = "none" THEN 0 ELSE 1
RootSize ==
    IF Len(frames) >= 1 THEN 1 + 2 * Cardinality(frames[Len(frames)].keys) ELSE 0

RootOk(key) == root = "none" /\ key = "none"
NestedOk(key) ==
    (TopKind = "map" /\ key # "none") \/ (TopKind = "list" /\ key = "none")

Budget == op_count < MaxOps /\ ~finished

Init ==
    /\ failed = FALSE /\ any_failure = FALSE
    /\ finished = FALSE /\ finish_ok = FALSE
    /\ root = "none"
    /\ frames = <<>>
    /\ buffered = 0 /\ nodes = 0 /\ op_count = 0

\* A failed operation: recorded cumulatively; marks the builder terminal unless
\* the bug knob suppresses it. Nothing else changes.
Fail ==
    /\ Budget
    /\ any_failure' = TRUE
    /\ failed' = IF BUG_NO_TERMINAL THEN FALSE ELSE TRUE
    /\ op_count' = op_count + 1
    /\ UNCHANGED <<finished, finish_ok, root, frames, buffered, nodes>>

BeginMapOk(key) ==
    /\ Budget
    /\ (IF Len(frames) = 0 THEN RootOk(key) ELSE NestedOk(key))
    /\ Len(frames) + 1 <= MaxDepth
    /\ nodes + 1 <= MaxNodes
    /\ buffered + KeySize(key) <= BufferLimit
    /\ frames' = Append(frames, [kind |-> "map", key |-> key, keys |-> {}])
    /\ nodes' = nodes + 1
    /\ buffered' = buffered + KeySize(key)
    /\ op_count' = op_count + 1
    /\ UNCHANGED <<failed, any_failure, finished, finish_ok, root>>

BeginListOk(key) ==
    /\ Budget
    /\ Len(frames) >= 1
    /\ NestedOk(key)
    /\ Len(frames) + 1 <= MaxDepth
    /\ nodes + 1 <= MaxNodes
    /\ buffered + KeySize(key) <= BufferLimit
    /\ frames' = Append(frames, [kind |-> "list", key |-> key, keys |-> {}])
    /\ nodes' = nodes + 1
    /\ buffered' = buffered + KeySize(key)
    /\ op_count' = op_count + 1
    /\ UNCHANGED <<failed, any_failure, finished, finish_ok, root>>

ScalarOk(key, kind) ==
    /\ Budget
    /\ Len(frames) >= 1
    /\ NestedOk(key)
    /\ nodes + 1 <= MaxNodes
    /\ buffered + KeySize(key) + 1 <= BufferLimit
    /\ key = "none" \/ key \notin TopKeys
    /\ frames' =
        IF key = "none" THEN frames
        ELSE [i \in DOMAIN frames |->
                IF i = Len(frames)
                THEN [kind |-> frames[i].kind, key |-> frames[i].key,
                      keys |-> frames[i].keys \cup {key}]
                ELSE frames[i]]
    /\ nodes' = nodes + 1
    /\ buffered' = buffered + KeySize(key) + 1
    /\ op_count' = op_count + 1
    /\ UNCHANGED <<failed, any_failure, finished, finish_ok, root>>

EndOkRoot ==
    /\ Budget
    /\ ~failed
    /\ Len(frames) = 1
    /\ root = "none"
    /\ RootSize <= MaxBytes
    /\ frames' = <<>>
    /\ root' = "done"
    /\ op_count' = op_count + 1
    /\ UNCHANGED <<failed, any_failure, finished, finish_ok, buffered, nodes>>

EndOkNested ==
    /\ Budget
    /\ ~failed
    /\ Len(frames) >= 2
    /\ (ParentKind = "list" \/ TopKey \notin ParentKeys)
    /\ frames' = SubSeq(frames, 1, Len(frames) - 1)
    /\ op_count' = op_count + 1
    /\ UNCHANGED <<failed, any_failure, finished, finish_ok, root, buffered,
                   nodes>>

EndFail ==
    /\ Budget
    /\ failed \/ frames = <<>>
       \/ (Len(frames) = 1 /\ (root # "none" \/ (RootSize > MaxBytes)))
       \/ (Len(frames) >= 2 /\ ParentKind = "map" /\ TopKey # "none"
           /\ TopKey \in ParentKeys)
    /\ any_failure' = TRUE
    /\ failed' = IF BUG_NO_TERMINAL THEN FALSE ELSE TRUE
    /\ op_count' = op_count + 1
    /\ UNCHANGED <<finished, finish_ok, root, frames, buffered, nodes>>

Finish ==
    /\ Budget
    /\ finished' = TRUE
    /\ finish_ok' = (~failed /\ frames = <<>> /\ root = "done")
    /\ op_count' = op_count + 1
    /\ UNCHANGED <<failed, any_failure, root, frames, buffered, nodes>>

Stutter == (finished \/ op_count = MaxOps) /\ UNCHANGED vars

Next ==
    \/ Fail
    \/ \E key \in KeyVals:
        BeginMapOk(key) \/ BeginListOk(key)
        \/ ScalarOk(key, "s") \/ ScalarOk(key, "c")
    \/ EndOkRoot \/ EndOkNested \/ EndFail \/ Finish \/ Stutter

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ failed \in BOOLEAN /\ any_failure \in BOOLEAN
    /\ finished \in BOOLEAN /\ finish_ok \in BOOLEAN
    /\ root \in {"none", "done"}
    /\ frames \in Seq(Frame)
    /\ \A i \in DOMAIN frames: frames[i] \in Frame
    /\ Len(frames) <= MaxDepth
    /\ buffered \in 0..BufferLimit
    /\ nodes \in 0..MaxNodes
    /\ op_count \in 0..MaxOps

\* The root frame is the only keyless map; a nested frame's key matches its
\* parent: keyed under a map, keyless under a list.
StackConsistency ==
    /\ (IF Len(frames) = 0 THEN TRUE
        ELSE frames[1].kind = "map" /\ frames[1].key = "none")
    /\ \A i \in 2..Len(frames):
        (frames[i - 1].kind = "map" => frames[i].key # "none")
        /\ (frames[i - 1].kind = "list" => frames[i].key = "none")

RootImpliesEmptyFrames == root = "done" => frames = <<>>

\* A builder that failed cannot report a successful Finish.
NoFinishAfterFail == any_failure => ~finish_ok

NoFinishWithoutRoot == finish_ok => (root = "done" /\ frames = <<>>)

FailedIsTerminal == [](failed => [](failed))
RootOnce == [](root = "done" => [](root = "done"))
FinishOnce == [](finished => [](finished))

====