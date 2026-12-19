---- MODULE AssessmentAiv17 ----
EXTENDS Naturals, Sequences

MaxNodes == 2000
MaxEdges == 4000
MaxLabels == 1048576
MaxOutput == 8388608

Input(nodes, edges, labels, bytes, coverage, nodeLimit, edgeLimit, labelLimit, outputLimit) ==
    [nodes |-> nodes, edges |-> edges, labels |-> labels, bytes |-> bytes,
     coverage |-> coverage, nodeLimit |-> nodeLimit, edgeLimit |-> edgeLimit,
     labelLimit |-> labelLimit, outputLimit |-> outputLimit]
Inputs == <<
    Input(2, 1, 100, 512, "complete", 2000, 4000, 1048576, 8388608),
    Input(2001, 0, 10, 100, "complete", 2000, 4000, 1048576, 8388608),
    Input(2, 1, 120, 700, "complete", 2000, 4000, 1048576, 8388608),
    Input(2000, 0, 0, 0, "complete", 2000, 4000, 1048576, 8388608),
    Input(2, 4000, 0, 0, "complete", 2000, 4000, 1048576, 8388608),
    Input(2, 1, 1048576, 0, "complete", 2000, 4000, 1048576, 8388608),
    Input(2, 1, 0, 8388608, "complete", 2000, 4000, 1048576, 8388608),
    Input(2, 4001, 4, 901, "complete", 2000, 4000, 1048576, 8388608),
    Input(2, 1, 1048577, 0, "complete", 2000, 4000, 1048576, 8388608),
    Input(2, 1, 100, 8388608, "complete", 2000, 4000, 1048576, 8388608),
    Input(2, 1, 100, 8388609, "complete", 2000, 4000, 1048576, 8388608),
    Input(0, 0, 0, 0, "complete", 2000, 4000, 1048576, 8388608),
    Input(0, 0, 0, 0, "partial", 2000, 4000, 1048576, 8388608),
    Input(0, 0, 0, 0, "failed", 2000, 4000, 1048576, 8388608),
    Input(0, 0, 0, 0, "unobserved", 2000, 4000, 1048576, 8388608),
    Input(2, 1, 100, 512, "complete", 1, 4000, 1048576, 8388608),
    Input(2, 2, 4, 900, "complete", 2000, 1, 1048576, 8388608),
    Input(2, 1, 5, 900, "complete", 2000, 4000, 4, 8388608),
    Input(2, 1, 100, 901, "complete", 2000, 4000, 1048576, 900),
    Input(2001, 0, 10, 100, "complete", 2001, 4001, 1048577, 8388609),
    Input(2000, 0, 10, 100, "complete", 2001, 4001, 1048577, 8388609)
>>

BoundedLimit(requested, maximum) == IF requested < maximum THEN requested ELSE maximum
Decision(input) ==
    IF input.coverage # "complete" THEN "coverage-unavailable"
    ELSE IF input.nodes > BoundedLimit(input.nodeLimit, MaxNodes) THEN "node-limit"
    ELSE IF input.edges > BoundedLimit(input.edgeLimit, MaxEdges) THEN "edge-limit"
    ELSE IF input.labels > BoundedLimit(input.labelLimit, MaxLabels) THEN "label-limit"
    ELSE IF input.bytes > BoundedLimit(input.outputLimit, MaxOutput) THEN "output-limit"
    ELSE "ok"

Results == {"idle", "ok", "coverage-unavailable", "node-limit", "edge-limit", "label-limit", "output-limit"}
VARIABLES callNo, result, outputPresent, outputBytes, history
vars == <<callNo, result, outputPresent, outputBytes, history>>
Init ==
    /\ callNo = 0
    /\ result = "idle"
    /\ outputPresent = FALSE
    /\ outputBytes = 0
    /\ history = <<>>
RenderNext ==
    /\ callNo < Len(Inputs)
    /\ LET next == callNo + 1
           input == Inputs[next]
           decision == Decision(input)
       IN /\ callNo' = next
          /\ result' = decision
          /\ outputPresent' = (decision = "ok")
          /\ outputBytes' = IF decision = "ok" THEN input.bytes ELSE 0
          /\ history' = Append(history, decision)
Next == RenderNext \/ (callNo = Len(Inputs) /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ callNo \in 0..Len(Inputs)
    /\ result \in Results
    /\ outputPresent \in {TRUE, FALSE}
    /\ outputBytes \in 0..MaxOutput
    /\ Len(history) <= Len(Inputs)
    /\ \A n \in 1..Len(history) : history[n] \in Results
    /\ Len(history) = callNo
HistoryFaithful == \A n \in 1..callNo : history[n] = Decision(Inputs[n])
LatestResultMatchesInput ==
    IF callNo = 0
    THEN result = "idle" /\ ~outputPresent /\ outputBytes = 0
    ELSE /\ result = Decision(Inputs[callNo])
         /\ outputPresent = (result = "ok")
         /\ outputBytes = IF result = "ok" THEN Inputs[callNo].bytes ELSE 0
FailuresReturnNoDocument ==
    result \in {"coverage-unavailable", "node-limit", "edge-limit", "label-limit", "output-limit"}
        => ~outputPresent /\ outputBytes = 0
ReturnedDocumentWasPreflighted ==
    outputPresent =>
        /\ result = "ok"
        /\ outputBytes <= BoundedLimit(Inputs[callNo].outputLimit, MaxOutput)
        /\ Inputs[callNo].nodes <= BoundedLimit(Inputs[callNo].nodeLimit, MaxNodes)
        /\ Inputs[callNo].edges <= BoundedLimit(Inputs[callNo].edgeLimit, MaxEdges)
        /\ Inputs[callNo].labels <= BoundedLimit(Inputs[callNo].labelLimit, MaxLabels)
ReachedEmpty == \E n \in 1..callNo : Inputs[n].nodes = 0 /\ Inputs[n].edges = 0 /\ history[n] = "ok"
ReachedUnsupportedCoverage == \E n \in 1..callNo : Inputs[n].coverage = "partial" /\ history[n] = "coverage-unavailable"
ReachedFailedCoverage == \E n \in 1..callNo : Inputs[n].coverage = "failed" /\ history[n] = "coverage-unavailable"
ReachedHappy == \E n \in 1..callNo : history[n] = "ok"
ReachedFailure == \E n \in 1..callNo : history[n] \in {"coverage-unavailable", "node-limit", "edge-limit", "label-limit", "output-limit"}
ReachedNodeCap == \E n \in 1..callNo : Inputs[n].nodes = MaxNodes /\ history[n] = "ok"
ReachedEdgeCap == \E n \in 1..callNo : Inputs[n].edges = MaxEdges /\ history[n] = "ok"
ReachedLabelCap == \E n \in 1..callNo : Inputs[n].labels = MaxLabels /\ history[n] = "ok"
ReachedOutputCap == \E n \in 1..callNo : Inputs[n].bytes = MaxOutput /\ history[n] = "ok"
ReachedNodeOverflow == \E n \in 1..callNo : Inputs[n].nodes > MaxNodes /\ history[n] = "node-limit"
ReachedEdgeOverflow == \E n \in 1..callNo : Inputs[n].edges > MaxEdges /\ history[n] = "edge-limit"
ReachedLabelOverflow == \E n \in 1..callNo : Inputs[n].labels > MaxLabels /\ history[n] = "label-limit"
ReachedOutputOverflow == \E n \in 1..callNo : Inputs[n].bytes > MaxOutput /\ history[n] = "output-limit"
ReachedAnyOverflow == ReachedNodeOverflow \/ ReachedEdgeOverflow \/ ReachedLabelOverflow \/ ReachedOutputOverflow
NotReachedAnyOverflow == ~ReachedAnyOverflow
ReachedNodeClamp == \E n \in 1..callNo : Inputs[n].nodeLimit < MaxNodes /\ Inputs[n].nodes > Inputs[n].nodeLimit /\ history[n] = "node-limit"
ReachedEdgeClamp == \E n \in 1..callNo : Inputs[n].edgeLimit < MaxEdges /\ Inputs[n].edges > Inputs[n].edgeLimit /\ history[n] = "edge-limit"
ReachedLabelClamp == \E n \in 1..callNo : Inputs[n].labelLimit < MaxLabels /\ Inputs[n].labels > Inputs[n].labelLimit /\ history[n] = "label-limit"
ReachedOutputClamp == \E n \in 1..callNo : Inputs[n].outputLimit < MaxOutput /\ Inputs[n].bytes > Inputs[n].outputLimit /\ history[n] = "output-limit"
ReachedNodeOverLimitRequest == \E n \in 1..callNo : Inputs[n].nodeLimit > MaxNodes /\ Inputs[n].nodes = MaxNodes /\ history[n] = "ok"
ReachedRecovery == IF callNo >= 3 THEN /\ history[2] = "node-limit" /\ history[3] = "ok" /\ result = "ok" ELSE FALSE
ReachedSuccessFailureRecovery == IF callNo >= 3 THEN /\ history[1] = "ok" /\ history[2] = "node-limit" /\ history[3] = "ok" /\ result = "ok" ELSE FALSE
NotReachedEmpty == ~ReachedEmpty
NotReachedUnsupportedCoverage == ~ReachedUnsupportedCoverage
NotReachedFailedCoverage == ~ReachedFailedCoverage
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedNodeCap == ~ReachedNodeCap
NotReachedEdgeCap == ~ReachedEdgeCap
NotReachedLabelCap == ~ReachedLabelCap
NotReachedOutputCap == ~ReachedOutputCap
NotReachedNodeOverflow == ~ReachedNodeOverflow
NotReachedEdgeOverflow == ~ReachedEdgeOverflow
NotReachedLabelOverflow == ~ReachedLabelOverflow
NotReachedOutputOverflow == ~ReachedOutputOverflow
NotReachedNodeClamp == ~ReachedNodeClamp
NotReachedEdgeClamp == ~ReachedEdgeClamp
NotReachedLabelClamp == ~ReachedLabelClamp
NotReachedOutputClamp == ~ReachedOutputClamp
NotReachedNodeOverLimitRequest == ~ReachedNodeOverLimitRequest
NotReachedRecovery == ~ReachedRecovery
NotReachedSuccessFailureRecovery == ~ReachedSuccessFailureRecovery
====
