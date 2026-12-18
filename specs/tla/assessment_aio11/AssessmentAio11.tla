------------------------- MODULE AssessmentAio11 -------------------------
EXTENDS Naturals, Integers, Sequences

CONSTANTS Scenario, NowMillis, HorizonMillis

MaximumHorizonClass == 2147483647
InvalidMillis == -1
MaximumScenarioExpiry == 7
CertificateRecordLimit == 4096

ASSUME Scenario \in {"happy", "failure", "edge", "boundary", "incomplete_clear", "maximum_horizon", "invalid_horizon", "input_limit"}
ASSUME (Scenario = "maximum_horizon" => NowMillis = 0)
ASSUME (Scenario # "maximum_horizon" => NowMillis \in 1..10)
ASSUME (Scenario = "maximum_horizon" => HorizonMillis = MaximumHorizonClass)
ASSUME (Scenario = "invalid_horizon" => HorizonMillis = -1)
ASSUME (Scenario \notin {"maximum_horizon", "invalid_horizon"} => HorizonMillis \in 0..4)

NoExpiry == -1
NoDuration == -NowMillis - 1

ExpectedCertificateIds ==
    IF Scenario = "happy" THEN {"cert-aio11-happy"}
    ELSE IF Scenario = "failure" THEN {"cert-aio11-recheck"}
    ELSE IF Scenario = "edge" THEN {"cert-aio11-edge", "cert-aio11-expired", "cert-aio11-missing"}
    ELSE IF Scenario = "boundary" THEN {"cert-aio11-boundary"}
    ELSE IF Scenario = "incomplete_clear" THEN {"cert-aio11-incomplete-clear", "cert-aio11-missing"}
    ELSE IF Scenario = "maximum_horizon" THEN {"cert-aio11-maximum"}
    ELSE IF Scenario = "invalid_horizon" THEN {"cert-aio11-invalid"}
    ELSE IF Scenario = "input_limit" THEN 1..(CertificateRecordLimit + 1)
    ELSE {"cert-aio11-limit"}

CertificateIds == ExpectedCertificateIds

InputRows(run) ==
    IF Scenario = "input_limit" THEN
        [i \in 1..(CertificateRecordLimit + 1) |->
            [id |-> i, known |-> TRUE, expiresAt |-> NowMillis]]
    ELSE IF Scenario = "happy" THEN
        <<[id |-> "cert-aio11-happy", known |-> TRUE, expiresAt |-> NowMillis + 2]>>
    ELSE IF Scenario = "failure" THEN
        IF run = 1 THEN
            <<[id |-> "cert-aio11-recheck", known |-> TRUE, expiresAt |-> NowMillis + 2]>>
        ELSE
            <<[id |-> "cert-aio11-recheck", known |-> FALSE, expiresAt |-> NoExpiry]>>
    ELSE IF Scenario = "edge" THEN
        <<[id |-> "cert-aio11-edge", known |-> TRUE, expiresAt |-> NowMillis + 1],
          [id |-> "cert-aio11-expired", known |-> TRUE, expiresAt |-> NowMillis - 1]>>
    ELSE IF Scenario = "boundary" THEN
        <<[id |-> "cert-aio11-boundary", known |-> TRUE, expiresAt |-> NowMillis + HorizonMillis]>>
    ELSE IF Scenario = "incomplete_clear" THEN
        <<[id |-> "cert-aio11-incomplete-clear", known |-> TRUE, expiresAt |-> NowMillis - 1]>>
    ELSE IF Scenario = "maximum_horizon" THEN
        <<[id |-> "cert-aio11-maximum", known |-> TRUE, expiresAt |-> MaximumScenarioExpiry]>>
    ELSE IF Scenario = "invalid_horizon" THEN
        <<[id |-> "cert-aio11-invalid", known |-> TRUE, expiresAt |-> NowMillis]>>
    ELSE
        <<[id |-> "cert-aio11-limit", known |-> TRUE, expiresAt |-> NowMillis]>>

RecordCount(run) == Len(InputRows(run))
RunLimit == IF Scenario = "failure" THEN 2 ELSE 1

Coverage(run) ==
    [observedIds |-> {InputRows(run)[i].id : i \in DOMAIN InputRows(run)},
     expectedIds |-> ExpectedCertificateIds]

CoverageComplete(coverage) == coverage.observedIds = coverage.expectedIds

WithinHorizon(input) ==
    input.known
        /\ 0 <= input.expiresAt - NowMillis
        /\ input.expiresAt - NowMillis <= HorizonMillis

Classify(input) ==
    [id |-> input.id,
     state |-> IF ~input.known THEN "unknown"
               ELSE IF WithinHorizon(input) THEN "flagged" ELSE "clear",
     remaining |-> IF input.known THEN input.expiresAt - NowMillis ELSE NoDuration]

ExpectedResults(run) ==
    [i \in DOMAIN InputRows(run) |-> Classify(InputRows(run)[i])]

HasState(results, state) ==
    \E i \in DOMAIN results : results[i].state = state

Conclusion(results, coverage) ==
    IF ~CoverageComplete(coverage) THEN "unknown"
    ELSE IF HasState(results, "unknown") THEN "unknown"
    ELSE IF HasState(results, "flagged") THEN "at_risk"
    ELSE "clear"

Report(run, results) ==
    [run |-> run,
     coverage |-> Coverage(run),
     results |-> results,
     conclusion |-> Conclusion(results, Coverage(run))]

InputExpiryValues ==
    {NoExpiry, NowMillis, NowMillis - 1, NowMillis + 1, NowMillis + 2, MaximumScenarioExpiry}
    \cup (IF Scenario = "boundary" THEN {NowMillis + HorizonMillis} ELSE {})
RemainingValues ==
    {NoDuration} \cup {expiry - NowMillis : expiry \in InputExpiryValues}
ClassificationStates == {"flagged", "clear", "unknown"}
Conclusions == {"at_risk", "unknown", "clear"}
InputType == [id : CertificateIds, known : BOOLEAN, expiresAt : InputExpiryValues]
ResultType == [id : CertificateIds, state : ClassificationStates, remaining : RemainingValues]
CoverageType == [observedIds : SUBSET CertificateIds, expectedIds : SUBSET CertificateIds]
ReportType ==
    [run : 1..2,
     coverage : CoverageType,
     results : Seq(ResultType),
     conclusion : Conclusions]

PublicReport(report) ==
    LET flags == SelectSeq(report.results, LAMBDA row : row.state = "flagged")
        unknowns == SelectSeq(report.results, LAMBDA row : row.state = "unknown")
    IN [flagged |-> [i \in DOMAIN flags |-> [id |-> flags[i].id, remaining |-> flags[i].remaining]],
        unknown |-> [i \in DOMAIN unknowns |-> unknowns[i].id],
        coverage |-> IF CoverageComplete(report.coverage) THEN "complete" ELSE "partial",
        conclusion |-> report.conclusion]

VARIABLES run, phase, cursor, rows, published, history
vars == <<run, phase, cursor, rows, published, history>>

Init ==
    /\ Scenario \in {"happy", "failure", "edge", "boundary", "incomplete_clear", "maximum_horizon", "invalid_horizon", "input_limit"}
    /\ (Scenario = "maximum_horizon" => NowMillis = 0)
    /\ (Scenario # "maximum_horizon" => NowMillis \in 1..10)
    /\ (Scenario = "maximum_horizon" => HorizonMillis = MaximumHorizonClass)
    /\ (Scenario = "invalid_horizon" => HorizonMillis = -1)
    /\ (Scenario \notin {"maximum_horizon", "invalid_horizon"} => HorizonMillis \in 0..4)
    /\ run = 1
    /\ phase = "evaluating"
    /\ cursor = 1
    /\ rows = <<>>
    /\ published = "no_publication"
    /\ history = <<>>

EvaluateNext ==
    /\ phase = "evaluating"
    /\ HorizonMillis >= 0
    /\ RecordCount(run) <= CertificateRecordLimit
    /\ cursor <= Len(InputRows(run))
    /\ rows' = Append(rows, Classify(InputRows(run)[cursor]))
    /\ cursor' = cursor + 1
    /\ UNCHANGED <<run, phase, published, history>>

Publish ==
    /\ phase = "evaluating"
    /\ HorizonMillis >= 0
    /\ RecordCount(run) <= CertificateRecordLimit
    /\ cursor = Len(InputRows(run)) + 1
    /\ phase' = "settled"
    /\ published' = PublicReport(Report(run, rows))
    /\ history' = Append(history, Report(run, rows))
    /\ UNCHANGED <<run, cursor, rows>>

RejectInvalidHorizon ==
    /\ phase = "evaluating"
    /\ HorizonMillis < 0
    /\ phase' = "InvalidHorizon"
    /\ published' = "InvalidHorizon"
    /\ UNCHANGED <<run, cursor, rows, history>>

RejectInputLimit ==
    /\ phase = "evaluating"
    /\ HorizonMillis >= 0
    /\ RecordCount(run) > CertificateRecordLimit
    /\ phase' = "InputLimitExceeded"
    /\ published' = "InputLimitExceeded"
    /\ UNCHANGED <<run, cursor, rows, history>>

StartNextRun ==
    /\ phase = "settled"
    /\ run < RunLimit
    /\ run' = run + 1
    /\ phase' = "evaluating"
    /\ cursor' = 1
    /\ rows' = <<>>
    /\ published' = "no_publication"
    /\ UNCHANGED history

TerminalStutter ==
    /\ phase \in {"settled", "InvalidHorizon", "InputLimitExceeded"}
    /\ run = RunLimit
    /\ UNCHANGED vars

Next == EvaluateNext \/ Publish \/ RejectInvalidHorizon \/ RejectInputLimit \/ StartNextRun \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in {"happy", "failure", "edge", "boundary", "incomplete_clear", "maximum_horizon", "invalid_horizon", "input_limit"}
    /\ (Scenario = "maximum_horizon" => NowMillis = 0)
    /\ (Scenario # "maximum_horizon" => NowMillis \in 1..10)
    /\ (Scenario = "maximum_horizon" => HorizonMillis = MaximumHorizonClass)
    /\ (Scenario = "invalid_horizon" => HorizonMillis = -1)
    /\ (Scenario \notin {"maximum_horizon", "invalid_horizon"} => HorizonMillis \in 0..4)
    /\ run \in 1..RunLimit
    /\ phase \in {"evaluating", "settled", "InvalidHorizon", "InputLimitExceeded"}
    /\ cursor \in 1..(Len(InputRows(run)) + 1)
    /\ rows \in Seq(ResultType)
    /\ Len(rows) <= Len(InputRows(run))
    /\ IF phase = "evaluating" THEN published = "no_publication"
       ELSE IF phase = "settled" THEN published = PublicReport(history[run])
       ELSE published = phase
    /\ history \in Seq(ReportType)
    /\ Len(history) = IF phase = "evaluating" THEN run - 1
                      ELSE IF phase = "settled" THEN run ELSE run - 1

CurrentEvidenceIsWellFormed ==
    LET input == InputRows(run)
    IN /\ input \in Seq(InputType)
       /\ \A i \in DOMAIN input : input[i].known = (input[i].expiresAt # NoExpiry)

CoverageMatchesInputRows ==
    /\ Coverage(run).observedIds =
        {InputRows(run)[i].id : i \in DOMAIN InputRows(run)}
    /\ Coverage(run).expectedIds = ExpectedCertificateIds

RowsAreExactInputPrefix ==
    rows = SubSeq(ExpectedResults(run), 1, Len(rows))

ProgressMatchesProcessedRows == Len(rows) = cursor - 1

ProcessedResultsPreserveCertificateIds ==
    \A i \in DOMAIN rows: rows[i].id = InputRows(run)[i].id

KnownExpiryPreservesDurationAndHorizonClassification ==
    \A i \in DOMAIN rows:
        InputRows(run)[i].known =>
            /\ rows[i].remaining = InputRows(run)[i].expiresAt - NowMillis
            /\ rows[i].state =
                IF 0 <= InputRows(run)[i].expiresAt - NowMillis
                    /\ InputRows(run)[i].expiresAt - NowMillis <= HorizonMillis
                THEN "flagged" ELSE "clear"

ExpiredKnownExpiryRemainsOutside ==
    Scenario = "edge" =>
        \A i \in DOMAIN rows:
            (InputRows(run)[i].known
             /\ InputRows(run)[i].expiresAt < NowMillis) =>
                /\ rows[i].state = "clear"
                /\ rows[i].remaining = InputRows(run)[i].expiresAt - NowMillis

HorizonBoundaryPreservesInclusiveClassification ==
    Scenario = "boundary" =>
        \A i \in DOMAIN rows:
            (InputRows(run)[i].known
             /\ InputRows(run)[i].expiresAt = NowMillis + HorizonMillis) =>
                /\ rows[i].state = "flagged"
                /\ rows[i].remaining = HorizonMillis

UnknownExpiryRemainsUnknown ==
    \A i \in DOMAIN rows:
        ~InputRows(run)[i].known =>
            rows[i].state = "unknown" /\ rows[i].remaining = NoDuration

UnknownExpiryRemainsObservedEvidence ==
    \A i \in DOMAIN rows:
        ~InputRows(run)[i].known =>
            InputRows(run)[i].id \in Coverage(run).observedIds

PublicationIsAtomicAndCurrent ==
    /\ (phase = "evaluating" => published = "no_publication")
    /\ (phase = "settled" => published = PublicReport(history[Len(history)]))
    /\ (phase = "settled" => published = PublicReport(Report(run, rows)))
    /\ (phase = "InvalidHorizon" => published = "InvalidHorizon")
    /\ (phase = "InputLimitExceeded" => published = "InputLimitExceeded")

HistoryMatchesEachRunsEvidence ==
    \A i \in DOMAIN history:
        history[i] = Report(i, ExpectedResults(i))

IncompleteCoverageCannotConcludeClear ==
    \A i \in DOMAIN history:
        ~CoverageComplete(history[i].coverage) =>
            history[i].conclusion # "clear"

IncompleteCoverageOverridesFindings ==
    \A i \in DOMAIN history:
        (~CoverageComplete(history[i].coverage)
         /\ HasState(history[i].results, "flagged")) =>
            history[i].conclusion = "unknown"

IncompleteCoverageWithoutFindingsRemainsUnknown ==
    \A i \in DOMAIN history:
        (~CoverageComplete(history[i].coverage)
         /\ ~HasState(history[i].results, "flagged")) =>
            history[i].conclusion = "unknown"

MaximumHorizonIncludesKnownExpiry ==
    Scenario = "maximum_horizon" /\ phase = "settled" =>
        /\ HorizonMillis = MaximumHorizonClass
        /\ NowMillis = 0
        /\ InputRows(1)[1].expiresAt = MaximumScenarioExpiry
        /\ history[1].results[1].state = "flagged"
        /\ history[1].results[1].remaining = MaximumScenarioExpiry
        /\ history[1].conclusion = "at_risk"

InvalidHorizonIsRejectedBeforePublication ==
    Scenario = "invalid_horizon" =>
        /\ HorizonMillis = -1
        /\ phase \in {"evaluating", "InvalidHorizon"}
        /\ (phase = "evaluating" =>
            /\ published = "no_publication"
            /\ cursor = 1
            /\ rows = <<>>
            /\ history = <<>>)
        /\ (phase = "InvalidHorizon" =>
            /\ published = "InvalidHorizon"
            /\ rows = <<>>
            /\ history = <<>>)

InputLimitIsRejectedBeforePublication ==
    Scenario = "input_limit" =>
        /\ RecordCount(run) = CertificateRecordLimit + 1
        /\ phase \in {"evaluating", "InputLimitExceeded"}
        /\ (phase = "evaluating" =>
            /\ published = "no_publication"
            /\ cursor = 1
            /\ rows = <<>>
            /\ history = <<>>)
        /\ (phase = "InputLimitExceeded" =>
            /\ published = "InputLimitExceeded"
            /\ rows = <<>>
            /\ history = <<>>)

UnknownExpiryCannotConcludeClear ==
    \A i \in DOMAIN history:
        HasState(history[i].results, "unknown") => history[i].conclusion # "clear"

FailureRetestSupersedesPriorRun ==
    Scenario = "failure" /\ run = 2 /\ phase = "settled" =>
        /\ history[1].results =
            <<[id |-> "cert-aio11-recheck", state |-> "flagged", remaining |-> 2]>>
        /\ history[2].results =
            <<[id |-> "cert-aio11-recheck", state |-> "unknown", remaining |-> NoDuration]>>
        /\ history[1].conclusion = "at_risk"
        /\ history[2].conclusion = "unknown"
        /\ published = PublicReport(history[2])

EdgeIncompleteCoverageHasNoAllClear ==
    Scenario = "edge" /\ phase = "settled" =>
        /\ published.coverage = "partial"
        /\ published.flagged = <<[id |-> "cert-aio11-edge", remaining |-> 1]>>
        /\ published.unknown = <<>>
        /\ published.conclusion = "unknown"

ReachedIncompleteClear ==
    /\ Scenario = "incomplete_clear"
    /\ phase = "settled"
    /\ Len(history) = 1
    /\ history[1].coverage.observedIds = {"cert-aio11-incomplete-clear"}
    /\ history[1].coverage.expectedIds = {"cert-aio11-incomplete-clear", "cert-aio11-missing"}
    /\ history[1].results =
        <<[id |-> "cert-aio11-incomplete-clear", state |-> "clear", remaining |-> -1]>>
    /\ published.flagged = <<>>
    /\ published.unknown = <<>>
    /\ published.coverage = "partial"
    /\ published.conclusion = "unknown"
    /\ ~HasState(history[1].results, "flagged")
    /\ history[1].conclusion = "unknown"

ReachedMaximumHorizon ==
    /\ Scenario = "maximum_horizon"
    /\ phase = "settled"
    /\ HorizonMillis = MaximumHorizonClass
    /\ NowMillis = 0
    /\ InputRows(1)[1].expiresAt = MaximumScenarioExpiry
    /\ Len(history) = 1
    /\ history[1].results =
        <<[id |-> "cert-aio11-maximum", state |-> "flagged", remaining |-> MaximumScenarioExpiry]>>
    /\ history[1].conclusion = "at_risk"
    /\ published = PublicReport(history[1])

ReachedInvalidHorizon ==
    /\ Scenario = "invalid_horizon"
    /\ HorizonMillis = -1
    /\ phase = "InvalidHorizon"
    /\ published = "InvalidHorizon"
    /\ rows = <<>>
    /\ history = <<>>

ReachedInputLimit ==
    /\ Scenario = "input_limit"
    /\ RecordCount(1) = CertificateRecordLimit + 1
    /\ phase = "InputLimitExceeded"
    /\ published = "InputLimitExceeded"
    /\ rows = <<>>
    /\ history = <<>>

ReachedHappy ==
    /\ Scenario = "happy"
    /\ phase = "settled"
    /\ Len(history) = 1
    /\ history[1].results =
        <<[id |-> "cert-aio11-happy", state |-> "flagged", remaining |-> 2]>>
    /\ history[1].conclusion = "at_risk"

ReachedFailure ==
    /\ Scenario = "failure"
    /\ phase = "settled"
    /\ Len(history) = 2
    /\ history[1].results =
        <<[id |-> "cert-aio11-recheck", state |-> "flagged", remaining |-> 2]>>
    /\ history[2].results =
        <<[id |-> "cert-aio11-recheck", state |-> "unknown", remaining |-> NoDuration]>>
    /\ history[1].conclusion = "at_risk"
    /\ history[2].conclusion = "unknown"
    /\ published = PublicReport(history[2])

ReachedEdge ==
    /\ Scenario = "edge"
    /\ phase = "settled"
    /\ Len(history) = 1
    /\ history[1].coverage.observedIds = {"cert-aio11-edge", "cert-aio11-expired"}
    /\ history[1].coverage.expectedIds = {"cert-aio11-edge", "cert-aio11-expired", "cert-aio11-missing"}
    /\ history[1].results =
        <<[id |-> "cert-aio11-edge", state |-> "flagged", remaining |-> 1],
          [id |-> "cert-aio11-expired", state |-> "clear", remaining |-> -1]>>
    /\ history[1].conclusion = "unknown"

ReachedBoundary ==
    /\ Scenario = "boundary"
    /\ phase = "settled"
    /\ Len(history) = 1
    /\ history[1].coverage.observedIds = {"cert-aio11-boundary"}
    /\ history[1].coverage.expectedIds = {"cert-aio11-boundary"}
    /\ history[1].results =
        <<[id |-> "cert-aio11-boundary", state |-> "flagged", remaining |-> HorizonMillis]>>
    /\ history[1].conclusion = "at_risk"
    /\ published = PublicReport(history[1])

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedBoundary == ~ReachedBoundary
NotReachedZeroHorizon == ~(ReachedBoundary /\ HorizonMillis = 0
    /\ published.flagged = <<[id |-> "cert-aio11-boundary", remaining |-> 0]>>
    /\ published.unknown = <<>> /\ published.conclusion = "at_risk")
NotReachedIncompleteClear == ~ReachedIncompleteClear
NotReachedMaximumHorizon == ~ReachedMaximumHorizon
NotReachedInvalidHorizon == ~ReachedInvalidHorizon
NotReachedInputLimit == ~ReachedInputLimit

=============================================================================
