---- MODULE AssessmentAio04 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario
ASSUME Scenario \in {"happy", "failure", "edge"}

FunctionPayments ==
    [functionId |-> "arn:aws:lambda:us-west-2:123456789012:function:payment-api",
     functionName |-> "payment-api", runtime |-> "python3.13"]
FunctionWorker ==
    [functionId |-> "arn:aws:lambda:us-west-2:123456789012:function:queue-worker",
     functionName |-> "queue-worker", runtime |-> "nodejs22.x"]
FunctionUnknown ==
    [functionId |-> "arn:aws:lambda:us-west-2:123456789012:function:unmatched-runtime",
     functionName |-> "unmatched-runtime", runtime |-> "runtime.unknown"]

AssessmentDate == "2031-04-04"
HorizonEnd == "2032-02-29"
PythonDeprecationDate == "2031-04-05"
PythonBlockDate == "2032-03-01"
WorkerDeprecationDate == "2032-02-29"
WorkerBlockDate == "2032-03-01"
DateValues == {AssessmentDate, PythonDeprecationDate, HorizonEnd, PythonBlockDate}
DateRank(date) ==
    CASE date = AssessmentDate -> 1
      [] date = PythonDeprecationDate -> 2
      [] date = HorizonEnd -> 3
      [] date = PythonBlockDate -> 4

PythonDeprecation ==
    [runtime |-> "python3.13", kind |-> "Deprecation",
     date |-> PythonDeprecationDate, sourceId |-> "lambda:python3.13:deprecation"]
PythonAssessmentDay ==
    [runtime |-> "python3.13", kind |-> "Deprecation",
     date |-> AssessmentDate, sourceId |-> "lambda:python3.13:assessment-day"]
PythonBlock ==
    [runtime |-> "python3.13", kind |-> "Block",
     date |-> PythonBlockDate, sourceId |-> "lambda:python3.13:block"]
WorkerDeprecation ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation",
     date |-> WorkerDeprecationDate, sourceId |-> "lambda:nodejs22.x:deprecation"]
WorkerBlock ==
    [runtime |-> "nodejs22.x", kind |-> "Block",
     date |-> WorkerBlockDate, sourceId |-> "lambda:nodejs22.x:block"]
LifecycleRows == <<PythonDeprecation, PythonAssessmentDay, PythonBlock,
                   WorkerDeprecation, WorkerBlock>>
WorkerOutsideHorizon ==
    [runtime |-> "nodejs22.x", kind |-> "Deprecation",
     date |-> PythonBlockDate, sourceId |-> "lambda:nodejs22.x:deprecation"]

HappyInput ==
    [functions |-> <<FunctionPayments, FunctionWorker>>,
     lifecycle |-> LifecycleRows, coverage |-> "complete",
     horizonValid |-> TRUE]
FailureInput ==
    [functions |-> <<FunctionPayments, FunctionUnknown>>,
     lifecycle |-> LifecycleRows, coverage |-> "complete",
     horizonValid |-> TRUE]
EdgeInput ==
    [functions |-> <<FunctionWorker>>,
     lifecycle |-> <<WorkerOutsideHorizon>>, coverage |-> "partial",
     horizonValid |-> TRUE]
OverflowInput ==
    [functions |-> <<FunctionPayments>>,
     lifecycle |-> LifecycleRows, coverage |-> "complete",
     horizonValid |-> FALSE]
NoInput == [functions |-> <<>>, lifecycle |-> <<>>, coverage |-> "none",
            horizonValid |-> TRUE]
Inputs == {HappyInput, FailureInput, EdgeInput, OverflowInput}

NoDecision == [status |-> "none", coverage |-> "none", exposures |-> {},
               unknowns |-> {}, absenceAsserted |-> FALSE,
               horizonError |-> FALSE]
NoPublication == NoDecision

ExposureRecord(function, milestone) ==
    [functionId |-> function.functionId,
     functionName |-> function.functionName,
     runtime |-> function.runtime,
     milestoneKind |-> milestone.kind,
     milestoneDate |-> milestone.date,
     milestoneSourceId |-> milestone.sourceId]
UnknownLifecycleRecord(function) ==
    [functionId |-> function.functionId,
     functionName |-> function.functionName,
     runtime |-> function.runtime,
     lifecycleState |-> "unknown"]

MatchingMilestones(function, milestones) ==
    {milestone \in SeqSet(milestones) : milestone.runtime = function.runtime}
WithinHorizon(milestone) ==
    DateRank(AssessmentDate) <= DateRank(milestone.date)
        /\ DateRank(milestone.date) <= DateRank(HorizonEnd)
ExposureSetForFunction(function, milestones) ==
    {ExposureRecord(function, milestone) :
        milestone \in {row \in MatchingMilestones(function, milestones) : WithinHorizon(row)}}
ExposuresFor(functions, milestones) ==
    UNION {ExposureSetForFunction(function, milestones) : function \in SeqSet(functions)}
UnknownsFor(functions, milestones) ==
    UNION {IF MatchingMilestones(function, milestones) = {}
           THEN {UnknownLifecycleRecord(function)} ELSE {}
           : function \in SeqSet(functions)}

Assess(input) ==
    LET unknowns == UnknownsFor(input.functions, input.lifecycle)
        status == IF ~input.horizonValid THEN "unknown"
                  ELSE IF unknowns # {} THEN "unknown"
                  ELSE IF input.coverage = "complete" THEN "complete"
                  ELSE "incomplete"
        exposures == IF input.horizonValid /\ unknowns = {}
                     THEN ExposuresFor(input.functions, input.lifecycle) ELSE {}
    IN [status |-> status,
        coverage |-> input.coverage,
        exposures |-> exposures,
        unknowns |-> unknowns,
        absenceAsserted |-> status = "complete" /\ exposures = {},
        horizonError |-> ~input.horizonValid]

HappyResult == Assess(HappyInput)
FailureResult == Assess(FailureInput)
EdgeResult == Assess(EdgeInput)
OverflowResult == Assess(OverflowInput)

VARIABLES phase, requestNo, selectedInput, decision, publication,
          firstDecision, firstPublication, secondDecision, secondPublication,
          horizonOverflowObserved
vars == <<phase, requestNo, selectedInput, decision, publication,
          firstDecision, firstPublication, secondDecision, secondPublication,
          horizonOverflowObserved>>

Init ==
    /\ phase = "ready"
    /\ requestNo = 0
    /\ selectedInput = NoInput
    /\ decision = NoDecision
    /\ publication = NoPublication
    /\ firstDecision = NoDecision
    /\ firstPublication = NoPublication
    /\ secondDecision = NoDecision
    /\ secondPublication = NoPublication
    /\ horizonOverflowObserved = FALSE

InputFor(scenario, request) ==
    IF request = 1
    THEN IF scenario = "edge" THEN EdgeInput ELSE HappyInput
    ELSE FailureInput

SubmitFirst ==
    /\ phase = "ready"
    /\ requestNo = 0
    /\ requestNo' = 1
    /\ selectedInput' = InputFor(Scenario, 1)
    /\ phase' = "evaluating"
    /\ decision' = NoDecision
    /\ publication' = NoPublication
    /\ UNCHANGED <<firstDecision, firstPublication, secondDecision, secondPublication,
                    horizonOverflowObserved>>

SubmitRepeat ==
    /\ Scenario = "happy"
    /\ phase = "complete"
    /\ requestNo = 1
    /\ decision = HappyResult
    /\ publication = HappyResult
    /\ requestNo' = 2
    /\ selectedInput' = HappyInput
    /\ phase' = "evaluating"
    /\ decision' = NoDecision
    /\ publication' = NoPublication
    /\ UNCHANGED <<firstDecision, firstPublication, secondDecision, secondPublication,
                    horizonOverflowObserved>>

SubmitFailure ==
    /\ Scenario = "failure"
    /\ phase = "complete"
    /\ requestNo = 1
    /\ decision = HappyResult
    /\ publication = HappyResult
    /\ requestNo' = 2
    /\ selectedInput' = FailureInput
    /\ phase' = "evaluating"
    /\ decision' = NoDecision
    /\ publication' = NoPublication
    /\ UNCHANGED <<firstDecision, firstPublication, secondDecision, secondPublication,
                    horizonOverflowObserved>>

OverflowReady ==
    IF Scenario = "happy"
    THEN phase = "complete" /\ requestNo = 2
         /\ decision = HappyResult /\ publication = HappyResult
    ELSE phase = "incomplete" /\ requestNo = 1
         /\ decision = EdgeResult /\ publication = EdgeResult

SubmitOverflow ==
    /\ Scenario \in {"happy", "edge"}
    /\ OverflowReady
    /\ requestNo' = requestNo + 1
    /\ selectedInput' = OverflowInput
    /\ phase' = "evaluating"
    /\ decision' = NoDecision
    /\ publication' = NoPublication
    /\ UNCHANGED <<firstDecision, firstPublication, secondDecision, secondPublication,
                    horizonOverflowObserved>>

RecoveryReady ==
    IF Scenario \in {"edge", "failure"}
    THEN requestNo = 2
    ELSE requestNo = 3

SubmitRecovery ==
    /\ phase = "unknown"
    /\ RecoveryReady
    /\ (Scenario = "failure" => decision = FailureResult)
    /\ (Scenario # "failure" => decision = OverflowResult)
    /\ publication = NoPublication
    /\ requestNo' = requestNo + 1
    /\ selectedInput' = HappyInput
    /\ phase' = "evaluating"
    /\ decision' = NoDecision
    /\ publication' = NoPublication
    /\ UNCHANGED <<firstDecision, firstPublication, secondDecision, secondPublication>>

Evaluate ==
    /\ phase = "evaluating"
    /\ decision' = Assess(selectedInput)
    /\ publication' = IF Assess(selectedInput).status = "unknown"
                      THEN NoPublication ELSE Assess(selectedInput)
    /\ phase' = CASE Assess(selectedInput).status = "complete" -> "complete"
                  [] Assess(selectedInput).status = "incomplete" -> "incomplete"
                  [] OTHER -> "unknown"
    /\ firstDecision' = IF requestNo = 1 THEN Assess(selectedInput) ELSE firstDecision
    /\ firstPublication' =
          IF requestNo = 1 /\ Assess(selectedInput).status # "unknown"
          THEN Assess(selectedInput) ELSE firstPublication
    /\ secondDecision' =
          IF requestNo = 2 THEN Assess(selectedInput) ELSE secondDecision
    /\ secondPublication' =
          IF requestNo = 2 /\ Assess(selectedInput).status # "unknown"
          THEN Assess(selectedInput)
          ELSE IF requestNo = 2 THEN NoPublication ELSE secondPublication
    /\ horizonOverflowObserved' =
          horizonOverflowObserved \/ ~selectedInput.horizonValid
    /\ UNCHANGED <<requestNo, selectedInput>>

Next == SubmitFirst \/ SubmitRepeat \/ SubmitFailure \/ SubmitOverflow \/ SubmitRecovery \/ Evaluate
Spec == Init /\ [][Next]_vars

ResultSet == {NoDecision, HappyResult, FailureResult, EdgeResult, OverflowResult}
TypeOK ==
    /\ Scenario \in {"happy", "failure", "edge"}
    /\ phase \in {"ready", "evaluating", "complete", "incomplete", "unknown"}
    /\ requestNo \in 0..4
    /\ selectedInput \in Inputs \cup {NoInput}
    /\ decision \in ResultSet
    /\ publication \in ResultSet
    /\ firstDecision \in ResultSet
    /\ firstPublication \in ResultSet
    /\ secondDecision \in ResultSet
    /\ secondPublication \in ResultSet
    /\ horizonOverflowObserved \in BOOLEAN

PhaseResultConsistency ==
    /\ (phase = "ready" => decision = NoDecision /\ publication = NoPublication)
    /\ (phase = "evaluating" => decision = NoDecision /\ publication = NoPublication)
    /\ (phase \in {"complete", "incomplete"} => publication = decision)
    /\ (phase = "unknown" => decision.status = "unknown" /\ publication = NoPublication)
PublishedMatchesInput ==
    publication # NoPublication =>
        /\ publication = decision
        /\ decision = Assess(selectedInput)
        /\ decision.status \in {"complete", "incomplete"}
NoPartialPublication ==
    /\ (phase = "evaluating" => publication = NoPublication)
    /\ (decision.status = "unknown" => publication = NoPublication)
ExposureIdentityAndMilestoneRetained ==
    \A exposure \in decision.exposures:
        \E function \in SeqSet(selectedInput.functions), milestone \in SeqSet(selectedInput.lifecycle):
            /\ exposure = ExposureRecord(function, milestone)
            /\ function.runtime = milestone.runtime
            /\ WithinHorizon(milestone)
OnlyDatedMilestonesWithinHorizon ==
    \A exposure \in decision.exposures:
        /\ DateRank(AssessmentDate) <= DateRank(exposure.milestoneDate)
        /\ DateRank(exposure.milestoneDate) <= DateRank(HorizonEnd)
AllEligiblePairsAreExposed ==
    /\ phase \in {"complete", "incomplete"}
    /\ decision.status # "unknown"
    /\ ~decision.horizonError
    => decision.exposures = ExposuresFor(selectedInput.functions, selectedInput.lifecycle)
HorizonOverflowIsIndeterminate ==
    decision.horizonError =>
        /\ selectedInput = OverflowInput
        /\ decision.status = "unknown"
        /\ decision.exposures = {}
        /\ decision.absenceAsserted = FALSE
        /\ publication = NoPublication

HorizonRecoveryPreservesCandidateExposure ==
    horizonOverflowObserved /\ phase = "complete" /\ selectedInput = HappyInput =>
        /\ decision = HappyResult
        /\ publication = HappyResult
        /\ decision.exposures = {AssessmentStartExposure, PaymentExposure, WorkerExposure}
        /\ decision.absenceAsserted = FALSE

UnknownLifecycleIsNotSuccessful ==
    decision.status = "unknown" =>
        /\ (decision.unknowns # {} \/ decision.horizonError)
        /\ decision.exposures = {}
        /\ decision.absenceAsserted = FALSE
        /\ publication = NoPublication
    /\ (decision.horizonError =>
           /\ selectedInput = OverflowInput
           /\ decision.status = "unknown"
           /\ decision.exposures = {}
           /\ decision.absenceAsserted = FALSE
           /\ publication = NoPublication)
    /\ \A unknown \in decision.unknowns: unknown.lifecycleState = "unknown"
NoMissingLifecyclePresentedAsNegative ==
    phase \in {"complete", "incomplete", "unknown"} =>
        \A function \in SeqSet(selectedInput.functions):
            MatchingMilestones(function, selectedInput.lifecycle) = {} =>
                /\ decision.status = "unknown"
                /\ UnknownLifecycleRecord(function) \in decision.unknowns
                /\ decision.absenceAsserted = FALSE
AbsenceRequiresCompleteCoverage ==
    decision.absenceAsserted =>
        /\ decision.status = "complete"
        /\ decision.coverage = "complete"
        /\ decision.exposures = {}
        /\ decision.unknowns = {}
PartialCoverageDoesNotAssertAbsence ==
    decision.coverage = "partial" =>
        /\ decision.status \in {"incomplete", "unknown"}
        /\ decision.absenceAsserted = FALSE
    /\ phase = "incomplete" => decision.coverage = "partial"
HorizonEndIsIncluded ==
    decision = HappyResult => WorkerExposure \in decision.exposures
AssessmentStartIsIncluded ==
    decision = HappyResult => AssessmentStartExposure \in decision.exposures
HorizonPlusOneIsExcluded ==
    decision = HappyResult =>
        /\ PythonBlockExposure \notin decision.exposures
        /\ WorkerBlockExposure \notin decision.exposures
WorkerExposure == ExposureRecord(FunctionWorker, WorkerDeprecation)
AssessmentStartExposure == ExposureRecord(FunctionPayments, PythonAssessmentDay)
PythonAssessmentExposure == AssessmentStartExposure
PythonBlockExposure == ExposureRecord(FunctionPayments, PythonBlock)
WorkerBlockExposure == ExposureRecord(FunctionWorker, WorkerBlock)
PaymentExposure == ExposureRecord(FunctionPayments, PythonDeprecation)
ExactHappyExposures ==
    decision = HappyResult =>
        decision.exposures = {AssessmentStartExposure, PaymentExposure, WorkerExposure}
FailureAfterSuccessClearsPublication ==
    Scenario = "failure" /\ phase = "unknown" /\ requestNo = 2 =>
        /\ firstDecision = HappyResult
        /\ firstPublication = HappyResult
        /\ decision = FailureResult
        /\ publication = NoPublication
        /\ decision.unknowns = {UnknownLifecycleRecord(FunctionUnknown)}
        /\ decision.exposures = {}
FailureRecoveryPreservesExposure ==
    Scenario = "failure" /\ phase = "complete" /\ requestNo = 3 =>
        /\ selectedInput = HappyInput
        /\ secondDecision = FailureResult
        /\ secondPublication = NoPublication
        /\ decision = HappyResult
        /\ publication = HappyResult
        /\ AssessmentStartExposure \in decision.exposures
        /\ PaymentExposure \in decision.exposures
        /\ WorkerExposure \in decision.exposures
EdgeDoesNotClaimAbsence ==
    Scenario = "edge" /\ phase = "incomplete" =>
        /\ decision = EdgeResult
        /\ decision.coverage = "partial"
        /\ decision.exposures = {}
        /\ decision.absenceAsserted = FALSE

HappyWitnessReached ==
    /\ Scenario = "happy"
    /\ AssessmentStartExposure \in decision.exposures
    /\ PythonBlockExposure \notin decision.exposures
    /\ WorkerBlockExposure \notin decision.exposures
    /\ phase = "complete"
    /\ requestNo = 4
    /\ firstDecision = HappyResult
    /\ firstPublication = HappyResult
    /\ secondDecision = HappyResult
    /\ secondPublication = HappyResult
    /\ horizonOverflowObserved
    /\ decision = HappyResult
    /\ publication = HappyResult
    /\ decision.exposures = {AssessmentStartExposure, PaymentExposure, WorkerExposure}
    /\ AssessmentStartExposure.functionId = FunctionPayments.functionId
    /\ AssessmentStartExposure.functionName = FunctionPayments.functionName
    /\ AssessmentStartExposure.runtime = "python3.13"
    /\ AssessmentStartExposure.milestoneKind = "Deprecation"
    /\ AssessmentStartExposure.milestoneDate = AssessmentDate
    /\ AssessmentStartExposure.milestoneSourceId = "lambda:python3.13:assessment-day"
    /\ PaymentExposure.functionId = FunctionPayments.functionId
    /\ PaymentExposure.functionName = FunctionPayments.functionName
    /\ PaymentExposure.runtime = "python3.13"
    /\ PaymentExposure.milestoneKind = "Deprecation"
    /\ PaymentExposure.milestoneDate = "2031-04-05"
    /\ PaymentExposure.milestoneSourceId = "lambda:python3.13:deprecation"
    /\ WorkerExposure.functionId = FunctionWorker.functionId
    /\ WorkerExposure.functionName = FunctionWorker.functionName
    /\ WorkerExposure.runtime = "nodejs22.x"
    /\ WorkerExposure.milestoneKind = "Deprecation"
    /\ WorkerExposure.milestoneDate = "2032-02-29"
    /\ WorkerExposure.milestoneSourceId = "lambda:nodejs22.x:deprecation"

FailureWitnessReached ==
    /\ Scenario = "failure"
    /\ phase = "complete"
    /\ requestNo = 3
    /\ firstDecision = HappyResult
    /\ firstPublication = HappyResult
    /\ secondDecision = FailureResult
    /\ secondPublication = NoPublication
    /\ ~horizonOverflowObserved
    /\ decision = HappyResult
    /\ publication = HappyResult
    /\ decision.exposures = {AssessmentStartExposure, PaymentExposure, WorkerExposure}
    /\ AssessmentStartExposure.functionId = FunctionPayments.functionId
    /\ AssessmentStartExposure.functionName = FunctionPayments.functionName
    /\ AssessmentStartExposure.runtime = "python3.13"
    /\ AssessmentStartExposure.milestoneKind = "Deprecation"
    /\ AssessmentStartExposure.milestoneDate = AssessmentDate
    /\ AssessmentStartExposure.milestoneSourceId = "lambda:python3.13:assessment-day"
    /\ WorkerExposure.functionId = FunctionWorker.functionId
    /\ WorkerExposure.functionName = FunctionWorker.functionName
    /\ WorkerExposure.runtime = "nodejs22.x"
    /\ WorkerExposure.milestoneKind = "Deprecation"
    /\ WorkerExposure.milestoneDate = HorizonEnd
    /\ WorkerExposure.milestoneSourceId = "lambda:nodejs22.x:deprecation"
    /\ PythonBlockExposure \notin decision.exposures
    /\ WorkerBlockExposure \notin decision.exposures
    /\ AssessmentStartExposure.functionId = FunctionPayments.functionId
    /\ AssessmentStartExposure.functionName = FunctionPayments.functionName
    /\ AssessmentStartExposure.milestoneKind = "Deprecation"
    /\ AssessmentStartExposure.milestoneDate = AssessmentDate
    /\ AssessmentStartExposure.milestoneSourceId = "lambda:python3.13:assessment-day"

EdgeWitnessReached ==
    /\ Scenario = "edge"
    /\ AssessmentStartExposure \in decision.exposures
    /\ PythonBlockExposure \notin decision.exposures
    /\ WorkerBlockExposure \notin decision.exposures
    /\ phase = "complete"
    /\ requestNo = 3
    /\ firstDecision = EdgeResult
    /\ AssessmentStartExposure.functionId = FunctionPayments.functionId
    /\ AssessmentStartExposure.functionName = FunctionPayments.functionName
    /\ AssessmentStartExposure.runtime = "python3.13"
    /\ AssessmentStartExposure.milestoneKind = "Deprecation"
    /\ AssessmentStartExposure.milestoneDate = AssessmentDate
    /\ AssessmentStartExposure.milestoneSourceId = "lambda:python3.13:assessment-day"
    /\ firstPublication = EdgeResult
    /\ secondDecision = OverflowResult
    /\ secondPublication = NoPublication
    /\ horizonOverflowObserved
    /\ decision = HappyResult
    /\ decision.status = "complete"
    /\ decision.coverage = "complete"
    /\ decision.exposures = {AssessmentStartExposure, PaymentExposure, WorkerExposure}
    /\ AssessmentStartExposure.functionId = FunctionPayments.functionId
    /\ AssessmentStartExposure.functionName = FunctionPayments.functionName
    /\ AssessmentStartExposure.milestoneKind = "Deprecation"
    /\ AssessmentStartExposure.milestoneDate = AssessmentDate
    /\ AssessmentStartExposure.milestoneSourceId = "lambda:python3.13:assessment-day"
    /\ WorkerExposure.functionId = FunctionWorker.functionId
    /\ WorkerExposure.functionName = FunctionWorker.functionName
    /\ WorkerExposure.runtime = "nodejs22.x"
    /\ WorkerExposure.milestoneKind = "Deprecation"
    /\ WorkerExposure.milestoneDate = HorizonEnd
    /\ WorkerExposure.milestoneSourceId = "lambda:nodejs22.x:deprecation"
    /\ AssessmentStartExposure \in decision.exposures
    /\ PythonBlockExposure \notin decision.exposures
    /\ WorkerBlockExposure \notin decision.exposures
    /\ decision.unknowns = {}
    /\ decision.absenceAsserted = FALSE
    /\ publication = HappyResult

NotReachedHappy == ~HappyWitnessReached
NotReachedFailure == ~FailureWitnessReached
NotReachedEdge == ~EdgeWitnessReached

====
