---- MODULE AssessmentAiv25 ----
EXTENDS Naturals, Sequences
CONSTANTS Input1, Input2, Input3, Limits1, Limits2, Limits3,
          Expected1, Expected2, Expected3, ImplementationMode
VARIABLES calls, consumed, apiResult, firstResult, secondResult, observed
vars == <<calls, consumed, apiResult, firstResult, secondResult, observed>>

CorrectImplementation == "Correct"
IgnoreNodeLimitImplementation == "IgnoreNodeLimit"

LimbMax == 65535
LimbBase == 65536
Zero64 == <<0, 0, 0, 0>>
One64 == <<1, 0, 0, 0>>
Max64 == <<65535, 65535, 65535, 65535>>
SmallGraph == [nodes |-> One64, edges |-> One64, labels |-> Zero64]
OneNode == [nodes |-> One64, edges |-> Zero64, labels |-> Zero64]
FirstAddOverflowGraph == [nodes |-> Max64, edges |-> One64, labels |-> Zero64]
SecondAddOverflowGraph == [nodes |-> Max64, edges |-> Zero64, labels |-> One64]
CarryGraph == [nodes |-> <<65535, 65535, 65535, 0>>,
               edges |-> One64, labels |-> Zero64]
MaxExactGraph == [nodes |-> Max64, edges |-> Zero64, labels |-> Zero64]
EdgeLimitGraph == [nodes |-> Zero64, edges |-> One64, labels |-> Zero64]
LabelLimitGraph == [nodes |-> Zero64, edges |-> Zero64, labels |-> One64]
OutputLimitGraph == OneNode

SmallLimits == [max_nodes |-> One64, max_edges |-> One64,
                max_labels |-> Zero64, max_output_items |-> <<2, 0, 0, 0>>]
MaxLimits == [max_nodes |-> Max64, max_edges |-> Max64,
              max_labels |-> Max64, max_output_items |-> Max64]
ZeroLimits == [max_nodes |-> Zero64, max_edges |-> Zero64,
               max_labels |-> Zero64, max_output_items |-> Zero64]
NodeLimitMutationLimits == [max_nodes |-> Zero64, max_edges |-> Max64,
                            max_labels |-> Max64, max_output_items |-> Max64]
EdgeLimitLimits == [max_nodes |-> Max64, max_edges |-> Zero64,
                    max_labels |-> Max64, max_output_items |-> Max64]
LabelLimitLimits == [max_nodes |-> Max64, max_edges |-> Max64,
                     max_labels |-> Zero64, max_output_items |-> Max64]
OutputLimitLimits == [max_nodes |-> Max64, max_edges |-> Max64,
                      max_labels |-> Max64, max_output_items |-> Zero64]

NotCalled == [variant |-> "NotCalled"]
ApiOk(input, outputItems) ==
    [variant |-> "Ok",
     estimate |-> [nodes |-> input.nodes, edges |-> input.edges,
                   labels |-> input.labels, output_items |-> outputItems]]
ApiLimitError(resource, estimate, limit) ==
    [variant |-> "Err",
     error |-> [variant |-> "LimitExceeded", resource |-> resource,
                 estimate |-> estimate, limit |-> limit]]
ApiOverflowError ==
    [variant |-> "Err", error |-> [variant |-> "ArithmeticOverflow"]]
SmallSuccess ==
    [variant |-> "Ok",
     estimate |-> [nodes |-> One64, edges |-> One64,
                   labels |-> Zero64, output_items |-> <<2, 0, 0, 0>>]]
CarrySuccess ==
    [variant |-> "Ok",
     estimate |-> [nodes |-> <<65535, 65535, 65535, 0>>,
                   edges |-> One64, labels |-> Zero64,
                   output_items |-> <<0, 0, 0, 1>>]]
MaxExactSuccess ==
    [variant |-> "Ok",
     estimate |-> [nodes |-> Max64, edges |-> Zero64,
                   labels |-> Zero64, output_items |-> Max64]]
ArithmeticOverflowExpected ==
    [variant |-> "Err", error |-> [variant |-> "ArithmeticOverflow"]]
NodeLimitExpected ==
    [variant |-> "Err",
     error |-> [variant |-> "LimitExceeded", resource |-> "Nodes",
                 estimate |-> One64, limit |-> Zero64]]
EdgeLimitExpected ==
    [variant |-> "Err",
     error |-> [variant |-> "LimitExceeded", resource |-> "Edges",
                 estimate |-> One64, limit |-> Zero64]]
LabelLimitExpected ==
    [variant |-> "Err",
     error |-> [variant |-> "LimitExceeded", resource |-> "Labels",
                 estimate |-> One64, limit |-> Zero64]]
OutputLimitExpected ==
    [variant |-> "Err",
     error |-> [variant |-> "LimitExceeded", resource |-> "OutputItems",
                 estimate |-> One64, limit |-> Zero64]]

Add64(left, right) ==
    LET sum0 == left[1] + right[1]
        digit0 == sum0 % LimbBase
        carry1 == sum0 \div LimbBase
        sum1 == left[2] + right[2] + carry1
        digit1 == sum1 % LimbBase
        carry2 == sum1 \div LimbBase
        sum2 == left[3] + right[3] + carry2
        digit2 == sum2 % LimbBase
        carry3 == sum2 \div LimbBase
        sum3 == left[4] + right[4] + carry3
        digit3 == sum3 % LimbBase
        carry4 == sum3 \div LimbBase
    IN [value |-> <<digit0, digit1, digit2, digit3>>,
        overflow |-> carry4 = 1]

Le64(left, right) ==
    \/ left[4] < right[4]
    \/ left[4] = right[4] /\ left[3] < right[3]
    \/ left[4] = right[4] /\ left[3] = right[3] /\ left[2] < right[2]
    \/ left[4] = right[4] /\ left[3] = right[3] /\ left[2] = right[2]
       /\ left[1] <= right[1]

BudgetResult(input, limits) ==
    IF ~Le64(input.nodes, limits.max_nodes)
    THEN ApiLimitError("Nodes", input.nodes, limits.max_nodes)
    ELSE IF ~Le64(input.edges, limits.max_edges)
    THEN ApiLimitError("Edges", input.edges, limits.max_edges)
    ELSE IF ~Le64(input.labels, limits.max_labels)
    THEN ApiLimitError("Labels", input.labels, limits.max_labels)
    ELSE
        LET nodeEdge == Add64(input.nodes, input.edges)
        IN IF nodeEdge.overflow THEN ApiOverflowError
           ELSE LET outputItems == Add64(nodeEdge.value, input.labels)
                IN IF outputItems.overflow THEN ApiOverflowError
                   ELSE IF ~Le64(outputItems.value, limits.max_output_items)
                        THEN ApiLimitError("OutputItems", outputItems.value,
                                           limits.max_output_items)
                        ELSE ApiOk(input, outputItems.value)
BudgetApiResult(input, limits) ==
    IF ImplementationMode = IgnoreNodeLimitImplementation
    THEN BudgetResult(input, [limits EXCEPT !.max_nodes = Max64])
    ELSE BudgetResult(input, limits)

Init ==
    /\ calls = 0
    /\ consumed = 0
    /\ apiResult = NotCalled
    /\ firstResult = NotCalled
    /\ secondResult = NotCalled
    /\ observed = NotCalled
EvaluateFirst ==
    /\ calls = 0
    /\ consumed = 0
    /\ calls' = 1
    /\ apiResult' = BudgetApiResult(Input1, Limits1)
    /\ firstResult' = BudgetApiResult(Input1, Limits1)
    /\ UNCHANGED <<consumed, secondResult, observed>>
ConsumeFirst ==
    /\ calls = 1
    /\ consumed = 0
    /\ consumed' = 1
    /\ observed' = apiResult
    /\ UNCHANGED <<calls, apiResult, firstResult, secondResult>>
EvaluateSecond ==
    /\ calls = 1
    /\ consumed = 1
    /\ calls' = 2
    /\ apiResult' = BudgetApiResult(Input2, Limits2)
    /\ secondResult' = BudgetApiResult(Input2, Limits2)
    /\ observed' = NotCalled
    /\ UNCHANGED <<consumed, firstResult>>
ConsumeSecond ==
    /\ calls = 2
    /\ consumed = 1
    /\ consumed' = 2
    /\ observed' = apiResult
    /\ UNCHANGED <<calls, apiResult, firstResult, secondResult>>
EvaluateThird ==
    /\ calls = 2
    /\ consumed = 2
    /\ calls' = 3
    /\ apiResult' = BudgetApiResult(Input3, Limits3)
    /\ observed' = NotCalled
    /\ UNCHANGED <<consumed, firstResult, secondResult>>
ConsumeThird ==
    /\ calls = 3
    /\ consumed = 2
    /\ consumed' = 3
    /\ observed' = apiResult
    /\ UNCHANGED <<calls, apiResult, firstResult, secondResult>>
Done == calls = 3 /\ UNCHANGED vars
Next == EvaluateFirst \/ ConsumeFirst \/ EvaluateSecond \/ ConsumeSecond
        \/ EvaluateThird \/ ConsumeThird \/ Done
Spec == Init /\ [][Next]_vars
        /\ WF_vars(EvaluateFirst) /\ WF_vars(ConsumeFirst)
        /\ WF_vars(EvaluateSecond) /\ WF_vars(ConsumeSecond)
        /\ WF_vars(EvaluateThird) /\ WF_vars(ConsumeThird)

LimbOK(value) ==
    /\ Len(value) = 4
    /\ value[1] \in 0..LimbMax
    /\ value[2] \in 0..LimbMax
    /\ value[3] \in 0..LimbMax
    /\ value[4] \in 0..LimbMax
GraphOK(input) ==
    /\ DOMAIN input = {"nodes", "edges", "labels"}
    /\ LimbOK(input.nodes) /\ LimbOK(input.edges) /\ LimbOK(input.labels)
LimitsOK(limits) ==
    /\ DOMAIN limits = {"max_nodes", "max_edges", "max_labels", "max_output_items"}
    /\ LimbOK(limits.max_nodes) /\ LimbOK(limits.max_edges)
    /\ LimbOK(limits.max_labels) /\ LimbOK(limits.max_output_items)
EstimateOK(estimate) ==
    /\ DOMAIN estimate = {"nodes", "edges", "labels", "output_items"}
    /\ LimbOK(estimate.nodes) /\ LimbOK(estimate.edges)
    /\ LimbOK(estimate.labels) /\ LimbOK(estimate.output_items)
ApiResultOK(result) ==
    IF result = NotCalled THEN TRUE
    ELSE IF result.variant = "Ok" THEN
        /\ DOMAIN result = {"variant", "estimate"}
        /\ EstimateOK(result.estimate)
    ELSE IF result.variant = "Err" THEN
        /\ DOMAIN result = {"variant", "error"}
        /\ IF result.error.variant = "LimitExceeded" THEN
            /\ DOMAIN result.error = {"variant", "resource", "estimate", "limit"}
            /\ result.error.resource \in {"Nodes", "Edges", "Labels", "OutputItems"}
            /\ LimbOK(result.error.estimate) /\ LimbOK(result.error.limit)
          ELSE IF result.error.variant = "ArithmeticOverflow" THEN
            DOMAIN result.error = {"variant"}
          ELSE FALSE
    ELSE FALSE
TypeOK ==
    /\ GraphOK(Input1) /\ GraphOK(Input2) /\ GraphOK(Input3)
    /\ LimitsOK(Limits1) /\ LimitsOK(Limits2) /\ LimitsOK(Limits3)
    /\ ImplementationMode \in {CorrectImplementation, IgnoreNodeLimitImplementation}
    /\ ApiResultOK(Expected1) /\ ApiResultOK(Expected2) /\ ApiResultOK(Expected3)
    /\ calls \in 0..3 /\ consumed \in 0..calls
    /\ ApiResultOK(apiResult) /\ ApiResultOK(firstResult)
    /\ ApiResultOK(secondResult) /\ ApiResultOK(observed)

ResultMatchesCallHistory ==
    /\ (calls = 0 => apiResult = NotCalled /\ firstResult = NotCalled
                       /\ secondResult = NotCalled /\ observed = NotCalled)
    /\ (calls = 1 => apiResult = Expected1 /\ firstResult = Expected1
                       /\ secondResult = NotCalled
                       /\ (consumed = 0 => observed = NotCalled)
                       /\ (consumed = 1 => observed = Expected1))
    /\ (calls = 2 => apiResult = Expected2 /\ firstResult = Expected1
                       /\ secondResult = Expected2
                       /\ (consumed = 1 => observed = NotCalled)
                       /\ (consumed = 2 => observed = Expected2))
    /\ (calls = 3 => apiResult = Expected3 /\ firstResult = Expected1
                       /\ secondResult = Expected2
                       /\ (consumed = 2 => observed = NotCalled)
                       /\ (consumed = 3 => observed = Expected3))
CallResultsMatchOracle ==
    LET results == <<Expected1, Expected2, Expected3>>
    IN /\ consumed <= calls
       /\ calls <= consumed + 1
       /\ apiResult = (IF calls = 0 THEN NotCalled ELSE results[calls])
       /\ observed = (IF consumed = 0 \/ consumed < calls
                      THEN NotCalled ELSE results[consumed])

ResultsMatchIndependentOracles ==
    /\ Expected1 = BudgetResult(Input1, Limits1)
    /\ Expected2 = BudgetResult(Input2, Limits2)
    /\ Expected3 = BudgetResult(Input3, Limits3)
    /\ (calls >= 1 => firstResult = Expected1)
    /\ (calls >= 2 => secondResult = Expected2)
    /\ (calls >= 3 => apiResult = Expected3)
ApiResultsMatchCorrectOracle ==
    /\ Expected1 = BudgetResult(Input1, Limits1)
    /\ Expected2 = BudgetResult(Input2, Limits2)
    /\ Expected3 = BudgetResult(Input3, Limits3)
    /\ (calls = 0 => apiResult = NotCalled)
    /\ (calls = 1 => apiResult = Expected1 /\ firstResult = Expected1)
    /\ (calls = 2 => apiResult = Expected2 /\ firstResult = Expected1
                      /\ secondResult = Expected2)
    /\ (calls = 3 => apiResult = Expected3 /\ firstResult = Expected1
                      /\ secondResult = Expected2)

AcceptedMatches(result, input, limits) ==
    IF result.variant # "Ok" THEN TRUE
    ELSE LET nodeEdge == Add64(input.nodes, input.edges)
         IN LET outputItems == Add64(nodeEdge.value, input.labels)
            IN /\ result.estimate.nodes = input.nodes
               /\ result.estimate.edges = input.edges
               /\ result.estimate.labels = input.labels
               /\ result.estimate.output_items = outputItems.value
               /\ ~nodeEdge.overflow /\ ~outputItems.overflow
               /\ Le64(input.nodes, limits.max_nodes)
               /\ Le64(input.edges, limits.max_edges)
               /\ Le64(input.labels, limits.max_labels)
               /\ Le64(outputItems.value, limits.max_output_items)

PositiveDomainWitnesses ==
    /\ (Expected1.variant = "Ok" => AcceptedMatches(Expected1, Input1, Limits1))
    /\ (Expected2.variant = "Ok" => AcceptedMatches(Expected2, Input2, Limits2))
    /\ (Expected3.variant = "Ok" => AcceptedMatches(Expected3, Input3, Limits3))
    /\ (calls = 3 => Expected1.variant = "Ok" \/ Expected2.variant = "Ok"
                         \/ Expected3.variant = "Ok")

AcceptedOnlyWithinLimits ==
    /\ AcceptedMatches(Expected1, Input1, Limits1)
    /\ AcceptedMatches(Expected2, Input2, Limits2)
    /\ AcceptedMatches(Expected3, Input3, Limits3)

ErrorPayloadMatches(result, input, limits) ==
    IF result.variant # "Err" THEN TRUE
    ELSE IF result.error.variant = "LimitExceeded" THEN
        /\ DOMAIN result = {"variant", "error"}
        /\ DOMAIN result.error = {"variant", "resource", "estimate", "limit"}
        /\ ((result.error.resource = "Nodes"
             /\ result.error.estimate = input.nodes
             /\ result.error.limit = limits.max_nodes
             /\ ~Le64(input.nodes, limits.max_nodes))
            \/ (result.error.resource = "Edges"
                /\ result.error.estimate = input.edges
                /\ result.error.limit = limits.max_edges
                /\ Le64(input.nodes, limits.max_nodes)
                /\ ~Le64(input.edges, limits.max_edges))
            \/ (result.error.resource = "Labels"
                /\ result.error.estimate = input.labels
                /\ result.error.limit = limits.max_labels
                /\ Le64(input.nodes, limits.max_nodes)
                /\ Le64(input.edges, limits.max_edges)
                /\ ~Le64(input.labels, limits.max_labels))
            \/ (result.error.resource = "OutputItems"
                /\ LET nodeEdge == Add64(input.nodes, input.edges)
                   IN LET outputItems == Add64(nodeEdge.value, input.labels)
                      IN /\ result.error.estimate = outputItems.value
                         /\ result.error.limit = limits.max_output_items
                         /\ Le64(input.nodes, limits.max_nodes)
                         /\ Le64(input.edges, limits.max_edges)
                         /\ Le64(input.labels, limits.max_labels)
                         /\ ~nodeEdge.overflow /\ ~outputItems.overflow
                         /\ ~Le64(outputItems.value, limits.max_output_items)))
    ELSE IF result.error.variant = "ArithmeticOverflow" THEN
        /\ DOMAIN result = {"variant", "error"}
        /\ DOMAIN result.error = {"variant"}
        /\ Le64(input.nodes, limits.max_nodes)
        /\ Le64(input.edges, limits.max_edges)
        /\ Le64(input.labels, limits.max_labels)
        /\ (Add64(input.nodes, input.edges).overflow
            \/ Add64(Add64(input.nodes, input.edges).value, input.labels).overflow)
    ELSE FALSE
ErrorPayloadsMatchInputs ==
    /\ ErrorPayloadMatches(Expected1, Input1, Limits1)
    /\ ErrorPayloadMatches(Expected2, Input2, Limits2)
    /\ ErrorPayloadMatches(Expected3, Input3, Limits3)
NoStaleSuccessfulResult ==
    /\ (calls = 1 /\ Expected1.variant = "Err" /\ consumed = 0 => observed = NotCalled)
    /\ (calls = 2 /\ Expected2.variant = "Err" /\ consumed = 1 => observed = NotCalled)
    /\ (calls = 3 /\ Expected3.variant = "Err" /\ consumed = 2 => observed = NotCalled)
    /\ (calls = consumed /\ apiResult.variant = "Err" => observed = apiResult)
RecoveryWitness ==
    \/ (calls = 2 /\ consumed = 2 /\ Expected1.variant = "Err"
        /\ Expected2.variant = "Ok" /\ firstResult = Expected1
        /\ apiResult = Expected2 /\ observed = Expected2)
    \/ (calls = 3 /\ consumed = 3 /\ Expected2.variant = "Err"
        /\ Expected3.variant = "Ok" /\ secondResult = Expected2
        /\ apiResult = Expected3 /\ observed = Expected3)
RejectedAfterValidWitness ==
    /\ calls = 2 /\ consumed = 2
    /\ Expected1.variant = "Ok" /\ Expected2.variant = "Err"
    /\ firstResult = Expected1 /\ observed = Expected2
ReachedHappy ==
    /\ calls = 3 /\ consumed = 3
    /\ Input1 = SmallGraph /\ Input2 = SmallGraph /\ Input3 = SmallGraph
    /\ Limits1 = SmallLimits /\ Limits2 = SmallLimits /\ Limits3 = SmallLimits
    /\ Expected1 = SmallSuccess /\ Expected2 = SmallSuccess /\ Expected3 = SmallSuccess
    /\ firstResult = SmallSuccess /\ secondResult = SmallSuccess
    /\ apiResult = SmallSuccess /\ observed = SmallSuccess
ReachedFirstAddOverflow ==
    /\ calls = 3 /\ consumed = 3
    /\ Input1 = SmallGraph /\ Limits1 = SmallLimits
    /\ Input2 = FirstAddOverflowGraph /\ Limits2 = MaxLimits
    /\ Input3 = SmallGraph /\ Limits3 = SmallLimits
    /\ Expected1 = SmallSuccess /\ Expected2 = ArithmeticOverflowExpected
    /\ Expected3 = SmallSuccess /\ firstResult = SmallSuccess
    /\ secondResult = ArithmeticOverflowExpected /\ apiResult = SmallSuccess
    /\ observed = SmallSuccess /\ Add64(Input2.nodes, Input2.edges).overflow
ReachedSecondAddOverflow ==
    /\ calls = 3 /\ consumed = 3
    /\ Input1 = SmallGraph /\ Limits1 = SmallLimits
    /\ Input2 = SecondAddOverflowGraph /\ Limits2 = MaxLimits
    /\ Input3 = SmallGraph /\ Limits3 = SmallLimits
    /\ Expected1 = SmallSuccess /\ Expected2 = ArithmeticOverflowExpected
    /\ Expected3 = SmallSuccess /\ firstResult = SmallSuccess
    /\ secondResult = ArithmeticOverflowExpected /\ apiResult = SmallSuccess
    /\ observed = SmallSuccess
    /\ ~Add64(Input2.nodes, Input2.edges).overflow
    /\ Add64(Add64(Input2.nodes, Input2.edges).value, Input2.labels).overflow
ReachedNodeLimit ==
    /\ calls = 3 /\ consumed = 3
    /\ Input1 = OneNode /\ Limits1 = ZeroLimits
    /\ Input2 = SmallGraph /\ Limits2 = SmallLimits
    /\ Input3 = SmallGraph /\ Limits3 = SmallLimits
    /\ Expected1 = NodeLimitExpected /\ Expected2 = SmallSuccess
    /\ Expected3 = SmallSuccess /\ firstResult = NodeLimitExpected
    /\ firstResult.error.variant = "LimitExceeded"
    /\ firstResult.error.resource = "Nodes"
    /\ firstResult.error.estimate = One64 /\ firstResult.error.limit = Zero64
    /\ secondResult = SmallSuccess /\ apiResult = SmallSuccess /\ observed = SmallSuccess
ReachedEdgeLimit ==
    /\ calls = 3 /\ consumed = 3
    /\ Input1 = EdgeLimitGraph /\ Limits1 = EdgeLimitLimits
    /\ Input2 = SmallGraph /\ Limits2 = SmallLimits
    /\ Input3 = SmallGraph /\ Limits3 = SmallLimits
    /\ Expected1 = EdgeLimitExpected /\ Expected2 = SmallSuccess
    /\ Expected3 = SmallSuccess /\ firstResult = EdgeLimitExpected
    /\ firstResult.error.variant = "LimitExceeded"
    /\ firstResult.error.resource = "Edges"
    /\ firstResult.error.estimate = One64 /\ firstResult.error.limit = Zero64
    /\ secondResult = SmallSuccess /\ apiResult = SmallSuccess /\ observed = SmallSuccess
ReachedLabelLimit ==
    /\ calls = 3 /\ consumed = 3
    /\ Input1 = LabelLimitGraph /\ Limits1 = LabelLimitLimits
    /\ Input2 = SmallGraph /\ Limits2 = SmallLimits
    /\ Input3 = SmallGraph /\ Limits3 = SmallLimits
    /\ Expected1 = LabelLimitExpected /\ Expected2 = SmallSuccess
    /\ Expected3 = SmallSuccess /\ firstResult = LabelLimitExpected
    /\ firstResult.error.variant = "LimitExceeded"
    /\ firstResult.error.resource = "Labels"
    /\ firstResult.error.estimate = One64 /\ firstResult.error.limit = Zero64
    /\ secondResult = SmallSuccess /\ apiResult = SmallSuccess /\ observed = SmallSuccess
ReachedOutputLimit ==
    /\ calls = 3 /\ consumed = 3
    /\ Input1 = OutputLimitGraph /\ Limits1 = OutputLimitLimits
    /\ Input2 = SmallGraph /\ Limits2 = SmallLimits
    /\ Input3 = SmallGraph /\ Limits3 = SmallLimits
    /\ Expected1 = OutputLimitExpected /\ Expected2 = SmallSuccess
    /\ Expected3 = SmallSuccess /\ firstResult = OutputLimitExpected
    /\ firstResult.error.variant = "LimitExceeded"
    /\ firstResult.error.resource = "OutputItems"
    /\ firstResult.error.estimate = One64 /\ firstResult.error.limit = Zero64
    /\ secondResult = SmallSuccess /\ apiResult = SmallSuccess /\ observed = SmallSuccess
ReachedCarry ==
    /\ calls = 1 /\ consumed = 1
    /\ Input1 = CarryGraph /\ Limits1 = MaxLimits
    /\ Expected1 = CarrySuccess /\ firstResult = CarrySuccess
    /\ firstResult.estimate.nodes = <<65535, 65535, 65535, 0>>
    /\ firstResult.estimate.edges = One64
    /\ firstResult.estimate.output_items = <<0, 0, 0, 1>>
    /\ Add64(Input1.nodes, Input1.edges).value = <<0, 0, 0, 1>>
    /\ ~Add64(Input1.nodes, Input1.edges).overflow
NotReachedCarry == ~ReachedCarry
ReachedMaxExact ==
    /\ calls = 1 /\ consumed = 1
    /\ Input1 = MaxExactGraph /\ Limits1 = MaxLimits
    /\ Expected1 = MaxExactSuccess /\ firstResult = MaxExactSuccess
    /\ firstResult.estimate.output_items = Max64
    /\ ~Add64(Input1.nodes, Input1.edges).overflow
    /\ ~Add64(Add64(Input1.nodes, Input1.edges).value, Input1.labels).overflow
NotReachedMaxExact == ~ReachedMaxExact

EventuallyHappy == <>ReachedHappy
EventuallyRecovery == <>RecoveryWitness
EventuallyFirstAddOverflow == <>ReachedFirstAddOverflow
EventuallySecondAddOverflow == <>ReachedSecondAddOverflow
EventuallyNodeLimit == <>ReachedNodeLimit
EventuallyEdgeLimit == <>ReachedEdgeLimit
EventuallyLabelLimit == <>ReachedLabelLimit
EventuallyOutputLimit == <>ReachedOutputLimit
EventuallyCarry == <>ReachedCarry
EventuallyMaxExact == <>ReachedMaxExact
EventuallyRejectedAfterValid == <>RejectedAfterValidWitness
NotReachedRejectedAfterValid == ~RejectedAfterValidWitness
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFirstAddOverflow
NotReachedSecondAddOverflow == ~ReachedSecondAddOverflow
NotReachedNodeLimit == ~ReachedNodeLimit
NotReachedEdgeLimit == ~ReachedEdgeLimit
NotReachedLabelLimit == ~ReachedLabelLimit
NotReachedOutputLimit == ~ReachedOutputLimit
====
