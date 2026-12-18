---- MODULE AssessmentAio06 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario

AsOfDate == [value |-> "2026-12-17", rank |-> 1]
InsideHorizonDate == [value |-> "2027-06-30", rank |-> 2]
HorizonEndDate == [value |-> "2027-12-17", rank |-> 3]
OutsideHorizonDate == [value |-> "2028-01-01", rank |-> 5]
BeforeAsOfDate == [value |-> "2026-12-16", rank |-> 0]
AfterHorizonDate == [value |-> "2027-12-18", rank |-> 4]
DateValues == {AsOfDate, InsideHorizonDate, HorizonEndDate, AfterHorizonDate, OutsideHorizonDate, BeforeAsOfDate}
DateRank(date) == date.rank
SeqSet(rows) == {rows[i] : i \in DOMAIN rows}

ResourceKey(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]

RdsResource(key, engine, version) ==
    [key |-> key, engine |-> engine, version |-> version]

InstanceResource ==
    RdsResource(ResourceKey("123456789012", "us-east-1", "AWS::RDS::DBInstance", "db-instance-prod"),
                "postgres", "17.2")
ClusterResource ==
    RdsResource(ResourceKey("123456789012", "us-east-1", "AWS::RDS::DBCluster", "db-cluster-prod"),
                "aurora-postgresql", "16.4")
ResourceValues == {InstanceResource, ClusterResource}

LifecycleMilestone(engine, version, kind, date, sourceId) ==
    [engine |-> engine, version |-> version, kind |-> kind,
     date |-> date, sourceId |-> sourceId]

InstanceMilestone ==
    LifecycleMilestone("postgres", "17.2", "StandardSupportEnd", AsOfDate,
                       "rds:postgres:17.2:standard")
ClusterStandardMilestone ==
    LifecycleMilestone("aurora-postgresql", "16.4", "StandardSupportEnd", BeforeAsOfDate,
                       "rds:aurora-postgresql:16.4:standard")
ClusterMilestone ==
    LifecycleMilestone("aurora-postgresql", "16.4", "ExtendedSupportEnd", HorizonEndDate,
                       "rds:aurora-postgresql:16.4:extended")
FailureClusterStandardMilestone ==
    LifecycleMilestone("aurora-postgresql", "16.4", "StandardSupportEnd", HorizonEndDate,
                       "rds:aurora-postgresql:16.4:standard-failure")
FailureClusterExtendedMilestone ==
    LifecycleMilestone("aurora-postgresql", "16.4", "ExtendedSupportEnd", InsideHorizonDate,
                       "rds:aurora-postgresql:16.4:extended-failure")
EdgeClusterStandardMilestone ==
    LifecycleMilestone("aurora-postgresql", "16.4", "StandardSupportEnd", InsideHorizonDate,
                       "rds:aurora-postgresql:16.4:standard-edge")
EdgeClusterExtendedMilestone ==
    LifecycleMilestone("aurora-postgresql", "16.4", "ExtendedSupportEnd", AfterHorizonDate,
                       "rds:aurora-postgresql:16.4:extended-after-horizon")
InstanceExtendedMilestone ==
    LifecycleMilestone("postgres", "17.2", "ExtendedSupportEnd", InsideHorizonDate,
                       "rds:postgres:17.2:extended")
InstanceVersionNeighbor ==
    LifecycleMilestone("postgres", "17.2.0", "StandardSupportEnd", InsideHorizonDate,
                       "rds:postgres:17.2.0:standard")
ClusterVersionNeighbor ==
    LifecycleMilestone("aurora-postgresql", "16.5", "StandardSupportEnd", InsideHorizonDate,
                       "rds:aurora-postgresql:16.5:standard")
MilestoneValues == {InstanceMilestone, ClusterStandardMilestone, ClusterMilestone,
                    FailureClusterStandardMilestone, FailureClusterExtendedMilestone,
                    EdgeClusterStandardMilestone, EdgeClusterExtendedMilestone,
                    InstanceExtendedMilestone, InstanceVersionNeighbor,
                    ClusterVersionNeighbor}

AssessmentInput(resources, calendar, coverage) ==
    [resources |-> resources, calendar |-> calendar, coverage |-> coverage,
     asOf |-> AsOfDate, horizonEnd |-> HorizonEndDate]

HappyInput ==
    AssessmentInput(<<InstanceResource, ClusterResource>>,
                    <<InstanceMilestone, InstanceExtendedMilestone,
                      ClusterStandardMilestone, ClusterMilestone,
                      InstanceVersionNeighbor, ClusterVersionNeighbor>>, "complete")
FailureInput ==
    AssessmentInput(<<InstanceResource, ClusterResource>>,
                    <<FailureClusterStandardMilestone, FailureClusterExtendedMilestone,
                      InstanceVersionNeighbor, ClusterVersionNeighbor>>, "complete")
EdgeInput ==
    AssessmentInput(<<InstanceResource, ClusterResource>>,
                    <<InstanceMilestone, InstanceExtendedMilestone,
                      EdgeClusterStandardMilestone, EdgeClusterExtendedMilestone>>, "partial")
Inputs == {HappyInput, FailureInput, EdgeInput}

NoInput == AssessmentInput(<<>>, <<>>, "none")
CoverageOutcomes == {"complete", "partial", "inaccessible", "unsupported", "failed", "unobserved"}

NoReport == [status |-> "none", coverage |-> "none", exposures |-> {},
             unknowns |-> {}, absenceAsserted |-> FALSE]

Matches(resource, milestone) ==
    /\ resource.engine = milestone.engine
    /\ resource.version = milestone.version

WithinHorizon(input, milestone) ==
    /\ DateRank(input.asOf) <= DateRank(milestone.date)
    /\ DateRank(milestone.date) <= DateRank(input.horizonEnd)

MilestonesFor(resource, calendar) ==
    {milestone \in SeqSet(calendar) : Matches(resource, milestone)}

MilestoneCount(resource, calendar, kind) ==
    Cardinality({index \in 1..Len(calendar) :
        /\ Matches(resource, calendar[index])
        /\ calendar[index].kind = kind})

SupportWindowValid(resource, calendar) ==
    LET milestones == MilestonesFor(resource, calendar)
        standards == {milestone \in milestones : milestone.kind = "StandardSupportEnd"}
        extendeds == {milestone \in milestones : milestone.kind = "ExtendedSupportEnd"}
    IN /\ MilestoneCount(resource, calendar, "StandardSupportEnd") = 1
       /\ MilestoneCount(resource, calendar, "ExtendedSupportEnd") = 1
       /\ \E standard \in standards, extended \in extendeds:
              DateRank(standard.date) < DateRank(extended.date)

ExposureRecord(resource, milestone) ==
    [key |-> resource.key, engine |-> resource.engine, version |-> resource.version,
     milestoneKind |-> milestone.kind, milestoneDate |-> milestone.date.value,
     milestoneSourceId |-> milestone.sourceId]

UnknownRecord(resource) ==
    [key |-> resource.key, engine |-> resource.engine, version |-> resource.version,
     lifecycleState |-> "unknown"]

ExposuresForResource(resource, input) ==
    IF SupportWindowValid(resource, input.calendar)
    THEN LET eligible == {m \in MilestonesFor(resource, input.calendar) :
                             /\ m.kind \in {"StandardSupportEnd", "ExtendedSupportEnd"}
                             /\ WithinHorizon(input, m)}
         IN {ExposureRecord(resource, m) : m \in eligible}
    ELSE {}

ExposuresFor(input) ==
    UNION {ExposuresForResource(resource, input) : resource \in SeqSet(input.resources)}

UnknownsFor(input) ==
    LET unknown == {r \in SeqSet(input.resources) : ~SupportWindowValid(r, input.calendar)}
    IN {UnknownRecord(r) : r \in unknown}

Assess(input) ==
    LET unknowns == UnknownsFor(input)
        status == IF unknowns # {} THEN "unknown"
                  ELSE IF input.coverage = "complete" THEN "complete" ELSE "incomplete"
        exposures == IF unknowns # {} THEN {} ELSE ExposuresFor(input)
    IN [status |-> status, coverage |-> input.coverage, exposures |-> exposures,
        unknowns |-> unknowns,
        absenceAsserted |-> status = "complete" /\ exposures = {}]

HappyResult == Assess(HappyInput)
FailureResult == Assess(FailureInput)
EdgeResult == Assess(EdgeInput)
ReportValues == {NoReport, HappyResult, FailureResult, EdgeResult}

ExpectedInstanceExposure == ExposureRecord(InstanceResource, InstanceMilestone)
ExpectedInstanceExtendedExposure == ExposureRecord(InstanceResource, InstanceExtendedMilestone)
ExpectedClusterExposure == ExposureRecord(ClusterResource, ClusterMilestone)
ExpectedEdgeClusterExposure == ExposureRecord(ClusterResource, EdgeClusterStandardMilestone)
ExpectedEdgeClusterExtendedExposure == ExposureRecord(ClusterResource, EdgeClusterExtendedMilestone)
ExpectedHappyExposures == {ExpectedInstanceExposure, ExpectedInstanceExtendedExposure,
                           ExpectedClusterExposure}
ExpectedMissingInstance == UnknownRecord(InstanceResource)
ExpectedInvalidWindowCluster == UnknownRecord(ClusterResource)

InputFor(scenario, attempt) ==
    CASE scenario = "happy" -> HappyInput
      [] scenario = "failure" /\ attempt = 1 -> HappyInput
      [] scenario = "failure" /\ attempt = 2 -> FailureInput
      [] scenario = "failure" /\ attempt = 3 -> HappyInput
      [] scenario = "edge" -> EdgeInput

VARIABLES phase, attempt, selectedInput, result, publication,
          history, firstResult, firstPublication
vars == <<phase, attempt, selectedInput, result, publication,
          history, firstResult, firstPublication>>

Init ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ selectedInput = NoInput
    /\ result = NoReport
    /\ publication = NoReport
    /\ history = <<>>
    /\ firstResult = NoReport
    /\ firstPublication = NoReport

BeginFirst ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ attempt' = 1
    /\ selectedInput' = InputFor(Scenario, 1)
    /\ phase' = "assessing"
    /\ result' = NoReport
    /\ publication' = NoReport
    /\ UNCHANGED <<history, firstResult, firstPublication>>

BeginHappyReplay ==
    /\ Scenario = "happy"
    /\ phase = "complete"
    /\ attempt = 1
    /\ result = HappyResult
    /\ publication = HappyResult
    /\ attempt' = 2
    /\ selectedInput' = InputFor(Scenario, 2)
    /\ phase' = "assessing"
    /\ result' = NoReport
    /\ publication' = NoReport
    /\ UNCHANGED <<history, firstResult, firstPublication>>

BeginFailureAfterSuccess ==
    /\ Scenario = "failure"
    /\ phase = "complete"
    /\ attempt = 1
    /\ result = HappyResult
    /\ publication = HappyResult
    /\ attempt' = 2
    /\ selectedInput' = InputFor(Scenario, 2)
    /\ phase' = "assessing"
    /\ result' = NoReport
    /\ publication' = NoReport
    /\ UNCHANGED <<history, firstResult, firstPublication>>

BeginFailureRecovery ==
    /\ Scenario = "failure"
    /\ phase = "unknown"
    /\ attempt = 2
    /\ result = FailureResult
    /\ publication = NoReport
    /\ history = <<HappyResult, FailureResult>>
    /\ attempt' = 3
    /\ selectedInput' = InputFor(Scenario, 3)
    /\ phase' = "assessing"
    /\ result' = NoReport
    /\ publication' = NoReport
    /\ UNCHANGED <<history, firstResult, firstPublication>>

Evaluate ==
    /\ phase = "assessing"
    /\ result' = Assess(selectedInput)
    /\ phase' = "ready"
    /\ firstResult' = IF attempt = 1 THEN Assess(selectedInput) ELSE firstResult
    /\ UNCHANGED <<attempt, selectedInput, publication, history, firstPublication>>

ConsumeKnown ==
    /\ phase = "ready"
    /\ result.status \in {"complete", "incomplete"}
    /\ publication' = result
    /\ phase' = result.status
    /\ history' = Append(history, result)
    /\ firstPublication' = IF attempt = 1 THEN result ELSE firstPublication
    /\ UNCHANGED <<attempt, selectedInput, result, firstResult>>

ConsumeUnknown ==
    /\ phase = "ready"
    /\ result.status = "unknown"
    /\ publication' = NoReport
    /\ phase' = "unknown"
    /\ history' = Append(history, result)
    /\ UNCHANGED <<attempt, selectedInput, result, firstResult, firstPublication>>

TerminalStutter ==
    /\ phase \in {"complete", "incomplete", "unknown"}
    /\ UNCHANGED vars

Next == BeginFirst \/ BeginHappyReplay \/ BeginFailureAfterSuccess \/ BeginFailureRecovery
        \/ Evaluate \/ ConsumeKnown \/ ConsumeUnknown \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in {"happy", "failure", "edge"}
    /\ phase \in {"idle", "assessing", "ready", "complete", "incomplete", "unknown"}
    /\ attempt \in 0..3
    /\ selectedInput \in Inputs \cup {NoInput}
    /\ result \in ReportValues
    /\ publication \in ReportValues
    /\ history \in Seq(ReportValues)
    /\ Len(history) <= 3
    /\ firstResult \in ReportValues
    /\ firstPublication \in ReportValues

InputEvidenceWellFormed ==
    /\ HappyInput.resources = <<InstanceResource, ClusterResource>>
    /\ HappyInput.coverage \in CoverageOutcomes
    /\ FailureInput.coverage \in CoverageOutcomes
    /\ EdgeInput.coverage \in CoverageOutcomes
    /\ HappyInput.resources \in Seq(ResourceValues)
    /\ HappyInput.calendar \in Seq(MilestoneValues)
    /\ HappyInput.coverage = "complete"
    /\ FailureInput.resources = HappyInput.resources
    /\ FailureInput.calendar \in Seq(MilestoneValues)
    /\ FailureInput.coverage = "complete"
    /\ MilestonesFor(InstanceResource, FailureInput.calendar) = {}
    /\ MilestoneCount(ClusterResource, FailureInput.calendar, "StandardSupportEnd") = 1
    /\ MilestoneCount(ClusterResource, FailureInput.calendar, "ExtendedSupportEnd") = 1
    /\ FailureClusterExtendedMilestone.date.rank < FailureClusterStandardMilestone.date.rank
    /\ ~SupportWindowValid(InstanceResource, FailureInput.calendar)
    /\ ~SupportWindowValid(ClusterResource, FailureInput.calendar)
    /\ EdgeInput.resources = HappyInput.resources
    /\ EdgeInput.calendar \in Seq(MilestoneValues)
    /\ EdgeInput.coverage = "partial"
    /\ SupportWindowValid(InstanceResource, HappyInput.calendar)
    /\ SupportWindowValid(ClusterResource, HappyInput.calendar)
    /\ SupportWindowValid(InstanceResource, EdgeInput.calendar)
    /\ SupportWindowValid(ClusterResource, EdgeInput.calendar)
    /\ EdgeClusterStandardMilestone.date = InsideHorizonDate
    /\ EdgeClusterExtendedMilestone.date = AfterHorizonDate
    /\ HappyInput.asOf = AsOfDate
    /\ HappyInput.horizonEnd = HorizonEndDate
    /\ FailureInput.asOf = AsOfDate
    /\ FailureInput.horizonEnd = HorizonEndDate
    /\ EdgeInput.asOf = AsOfDate
    /\ EdgeInput.horizonEnd = HorizonEndDate
    /\ InstanceResource.key.kind = "AWS::RDS::DBInstance"
    /\ ClusterResource.key.kind = "AWS::RDS::DBCluster"
    /\ InstanceResource.engine = "postgres"
    /\ InstanceResource.version = "17.2"
    /\ ClusterResource.engine = "aurora-postgresql"
    /\ ClusterResource.version = "16.4"

ModelBounds ==
    /\ Len(HappyInput.resources) = 2
    /\ Len(HappyInput.calendar) <= 6
    /\ Len(FailureInput.calendar) <= 4
    /\ Len(EdgeInput.calendar) <= 4
    /\ attempt <= 3
    /\ Len(history) <= 3


SelectedInputMatchesAttempt ==
    /\ (attempt = 0 => selectedInput = NoInput)
    /\ (attempt > 0 => selectedInput = InputFor(Scenario, attempt))

HistoryMatchesAttempts ==
    /\ (attempt = 0 => history = <<>>)
    /\ (attempt = 1 /\ phase \in {"assessing", "ready"} => history = <<>>)
    /\ (attempt = 1 /\ phase \in {"complete", "incomplete", "unknown"} => history = <<result>>)
    /\ (attempt = 2 /\ phase = "assessing" => history = <<firstResult>>)
    /\ (attempt = 2 /\ phase = "ready" => history = <<firstResult>>)
    /\ (attempt = 2 /\ phase \in {"complete", "incomplete", "unknown"} =>
          history = <<firstResult, result>>)
    /\ (attempt = 3 /\ phase \in {"assessing", "ready"} =>
          history = <<firstResult, FailureResult>>)
    /\ (attempt = 3 /\ phase \in {"complete", "incomplete", "unknown"} =>
          history = <<firstResult, FailureResult, result>>)

PhaseResultConsistency ==
    /\ (phase \in {"idle", "assessing"} => result = NoReport /\ publication = NoReport)
    /\ (phase = "ready" => result = Assess(selectedInput) /\ publication = NoReport)
    /\ (phase \in {"complete", "incomplete"} => publication = result)
    /\ (phase = "unknown" => result.status = "unknown" /\ publication = NoReport)

CurrentResultMatchesInput ==
    phase \in {"ready", "complete", "incomplete", "unknown"} => result = Assess(selectedInput)

PublicationMatchesCurrentResult ==
    publication # NoReport =>
        /\ publication = result
        /\ result.status \in {"complete", "incomplete"}
        /\ result = Assess(selectedInput)

NoPartialPublication ==
    /\ (phase = "assessing" => publication = NoReport)
    /\ (result.status = "unknown" => publication = NoReport)
    /\ (publication # NoReport => publication.exposures = result.exposures)

ExposureIdentityAndMilestoneRetained ==
    \A exposure \in result.exposures:
        \E resource \in SeqSet(selectedInput.resources), milestone \in SeqSet(selectedInput.calendar):
            /\ exposure = ExposureRecord(resource, milestone)
            /\ Matches(resource, milestone)
            /\ WithinHorizon(selectedInput, milestone)

NoDateOutsideHorizon ==
    \A exposure \in result.exposures:
        \E milestone \in SeqSet(selectedInput.calendar):
            /\ exposure.milestoneDate = milestone.date.value
            /\ DateRank(selectedInput.asOf) <= DateRank(milestone.date)
            /\ DateRank(milestone.date) <= DateRank(selectedInput.horizonEnd)

NoMissingLifecyclePresentedAsSuccessful ==
    phase \in {"ready", "complete", "incomplete", "unknown"} =>
        \A resource \in SeqSet(selectedInput.resources):
            MilestonesFor(resource, selectedInput.calendar) = {} =>
                /\ result.status = "unknown"
                /\ UnknownRecord(resource) \in result.unknowns
                /\ \A exposure \in result.exposures: exposure.key # resource.key
                /\ result.absenceAsserted = FALSE
                /\ publication = NoReport

UnknownLifecycleIsNotSuccessful ==
    result.status = "unknown" =>
        /\ result.unknowns # {}
        /\ result.absenceAsserted = FALSE
        /\ publication = NoReport
    /\ \A unknown \in result.unknowns: unknown.lifecycleState = "unknown"

CoverageDoesNotProveAbsence ==
    phase \in {"ready", "complete", "incomplete", "unknown"} =>
        /\ result.coverage \in CoverageOutcomes
        /\ (result.coverage # "complete" => result.absenceAsserted = FALSE)
        /\ (result.absenceAsserted =>
              result.status = "complete" /\ result.coverage = "complete"
                  /\ result.exposures = {} /\ result.unknowns = {})

ExactHappyExposures ==
    result = HappyResult =>
        /\ result.status = "complete"
        /\ result.coverage = "complete"
        /\ result.exposures = ExpectedHappyExposures
        /\ ExpectedInstanceExtendedExposure \in result.exposures
        /\ ExpectedInstanceExtendedExposure.milestoneKind = "ExtendedSupportEnd"
        /\ ExpectedInstanceExtendedExposure.milestoneDate = "2027-06-30"
        /\ result.unknowns = {}
        /\ result.absenceAsserted = FALSE

HorizonEndIsIncluded ==
    result = HappyResult =>
        /\ ExpectedClusterExposure \in result.exposures
        /\ ExpectedClusterExposure.milestoneDate = "2027-12-17"
        /\ ExpectedClusterExposure.milestoneKind = "ExtendedSupportEnd"

AsOfDateIsIncluded ==
    result = HappyResult =>
        /\ ExpectedInstanceExposure \in result.exposures
        /\ ExpectedInstanceExposure.milestoneDate = "2026-12-17"

EngineVersionIdentityIsExact ==
    /\ InstanceVersionNeighbor \in SeqSet(HappyInput.calendar)
    /\ ClusterVersionNeighbor \in SeqSet(HappyInput.calendar)
    /\ ExpectedInstanceExposure \in ExpectedHappyExposures
    /\ ExpectedClusterExposure \in ExpectedHappyExposures
    /\ \A exposure \in HappyResult.exposures:
          exposure \in ExpectedHappyExposures

FailureAfterSuccessClearsPublication ==
    Scenario = "failure" /\ attempt = 2 /\ phase = "unknown" =>
        /\ firstResult = HappyResult
        /\ firstPublication = HappyResult
        /\ result = FailureResult
        /\ result.status = "unknown"
        /\ result.coverage = "complete"
        /\ result.unknowns = {ExpectedMissingInstance, ExpectedInvalidWindowCluster}
        /\ result.exposures = {}
        /\ result.absenceAsserted = FALSE
        /\ publication = NoReport
        /\ history = <<HappyResult, FailureResult>>

IncompleteRdsCoverageCannotConcludeClear ==
    phase = "incomplete" =>
        /\ result = EdgeResult
        /\ result.status = "incomplete"
        /\ result.coverage = "partial"
        /\ result.exposures = {ExpectedInstanceExposure, ExpectedInstanceExtendedExposure,
                               ExpectedEdgeClusterExposure}
        /\ ExpectedEdgeClusterExtendedExposure \notin result.exposures
        /\ result.unknowns = {}
        /\ result.absenceAsserted = FALSE
        /\ publication = EdgeResult
        /\ InstanceMilestone \in SeqSet(EdgeInput.calendar)
        /\ EdgeClusterStandardMilestone \in SeqSet(EdgeInput.calendar)
        /\ EdgeClusterExtendedMilestone \in SeqSet(EdgeInput.calendar)
        /\ EdgeClusterExtendedMilestone.date.rank = EdgeInput.horizonEnd.rank + 1

AcceptedReplayIsDeterministic ==
    Scenario = "happy" /\ attempt = 2 /\ phase = "complete" =>
        /\ firstResult = HappyResult
        /\ firstPublication = HappyResult
        /\ result = HappyResult
        /\ publication = HappyResult
        /\ history = <<HappyResult, HappyResult>>

HappyWitnessReached ==
    /\ Scenario = "happy"
    /\ phase = "complete"
    /\ attempt = 2
    /\ history = <<HappyResult, HappyResult>>
    /\ firstResult = HappyResult
    /\ firstPublication = HappyResult
    /\ result = HappyResult
    /\ publication = HappyResult
    /\ result.exposures = {ExpectedInstanceExposure, ExpectedInstanceExtendedExposure,
                           ExpectedClusterExposure}
     /\ ExpectedInstanceExposure.key = InstanceResource.key
     /\ ExpectedInstanceExposure.engine = "postgres"
     /\ ExpectedInstanceExposure.version = "17.2"
     /\ ExpectedInstanceExposure.milestoneDate = "2026-12-17"
    /\ ExpectedInstanceExtendedExposure.key = InstanceResource.key
    /\ ExpectedInstanceExtendedExposure.engine = "postgres"
    /\ ExpectedInstanceExtendedExposure.version = "17.2"
    /\ ExpectedInstanceExtendedExposure.milestoneKind = "ExtendedSupportEnd"
    /\ ExpectedInstanceExtendedExposure.milestoneDate = "2027-06-30"
    /\ ExpectedClusterExposure.key = ClusterResource.key
    /\ ExpectedClusterExposure.engine = "aurora-postgresql"
    /\ ExpectedClusterExposure.version = "16.4"
    /\ ExpectedClusterExposure.milestoneDate = "2027-12-17"

FailureWitnessReached ==
    /\ Scenario = "failure"
    /\ phase = "complete"
    /\ attempt = 3
    /\ history = <<HappyResult, FailureResult, HappyResult>>
    /\ firstResult = HappyResult
    /\ firstPublication = HappyResult
    /\ result = HappyResult
    /\ FailureResult.status = "unknown"
    /\ FailureResult.coverage = "complete"
    /\ FailureResult.unknowns = {ExpectedMissingInstance, ExpectedInvalidWindowCluster}
    /\ FailureResult.exposures = {}
    /\ FailureResult.absenceAsserted = FALSE
    /\ result.status = "complete"
    /\ result.exposures = ExpectedHappyExposures
    /\ result.unknowns = {}
    /\ result.absenceAsserted = FALSE
    /\ publication = HappyResult

EdgeWitnessReached ==
    /\ Scenario = "edge"
    /\ phase = "incomplete"
    /\ attempt = 1
    /\ history = <<EdgeResult>>
    /\ result = EdgeResult
    /\ result.status = "incomplete"
    /\ result.coverage = "partial"
    /\ result.exposures = {ExpectedInstanceExposure, ExpectedInstanceExtendedExposure,
                           ExpectedEdgeClusterExposure}
    /\ ExpectedInstanceExposure.milestoneDate = "2026-12-17"
    /\ ExpectedEdgeClusterExposure.milestoneDate = "2027-06-30"
    /\ ExpectedEdgeClusterExtendedExposure.milestoneDate = "2027-12-18"
    /\ ExpectedEdgeClusterExtendedExposure \notin result.exposures
    /\ result.unknowns = {}
    /\ result.absenceAsserted = FALSE
    /\ publication = EdgeResult

NotReachedHappy == ~HappyWitnessReached
NotReachedFailure == ~FailureWitnessReached
NotReachedEdge == ~EdgeWitnessReached

====
