---- MODULE AssessmentAii01 ----
EXTENDS Naturals, Sequences

CONSTANT Scenario
ASSUME Scenario \in {"happy", "failure", "edge"}

NoToken == "none"
ValidLocations ==
    {<<"aws", "us-east-1">>, <<"aws", "eu-west-1">>,
     <<"aws-cn", "cn-north-1">>, <<"aws-us-gov", "us-gov-west-1">>}

ValidCaptureRegion(region) == \E location \in ValidLocations : location[2] = region

StackArn(key, partition, region) ==
    [kind |-> "arn", key |-> key, partition |-> partition, region |-> region]

BadId(kind) == [kind |-> kind, key |-> "none", partition |-> "none", region |-> "none"]

Row(id, status) == [id |-> id, status |-> status, name |-> "stack-name"]

Page(region, rows, token) == [region |-> region, rows |-> rows, token |-> token]
NoCapture == Page("none", <<>>, NoToken)

EastRow == Row(StackArn("stack-a", "aws", "us-east-1"), "CREATE_COMPLETE")
EastPeer == Row(StackArn("stack-peer", "aws", "us-east-1"), "CREATE_COMPLETE")
EuropeRow(status) == Row(StackArn("stack-b", "aws", "eu-west-1"), status)
ChinaRow == Row(StackArn("stack-cn", "aws-cn", "cn-north-1"), "CREATE_COMPLETE")
GovRow == Row(StackArn("stack-gov", "aws-us-gov", "us-gov-west-1"), "CREATE_COMPLETE")

EastPage == Page("us-east-1", <<EastRow, EastPeer>>, "east-next")
EuropePage == Page("eu-west-1", <<EuropeRow("CREATE_COMPLETE")>>, NoToken)
ChinaPage == Page("cn-north-1", <<ChinaRow>>, "china-next")
GovPage == Page("us-gov-west-1", <<GovRow>>, "gov-next")

BadIdPage(kind, status) ==
    Page("us-east-1", <<EastRow, Row(BadId(kind), status)>>, "discard-next")

BadStatusPage ==
    Page("us-east-1", <<EastRow, Row(EastPeer.id, "")>>, "discard-next")

WrongPartitionPage(region, prefix, partition) ==
    Page(region, <<prefix, Row(StackArn("stack-wrong", partition, region), "CREATE_COMPLETE")>>,
         "discard-next")

InvalidRegionPage(partition, region) ==
    Page(region, <<Row(StackArn("stack-wrong", partition, region), "CREATE_COMPLETE")>>,
         "discard-next")

InvalidEmptyPage(region) == Page(region, <<>>, "discard-next")

WrongRegionPage ==
    Page("us-east-1", <<EastRow, EuropeRow("CREATE_COMPLETE")>>, "discard-next")

EdgePage(status) == Page("eu-west-1", <<EuropeRow(status)>>, NoToken)

HappyCalls == <<EastPage, EuropePage, EastPage>>

Calls ==
    CASE Scenario = "happy" -> HappyCalls
      [] Scenario = "failure" ->
           <<EastPage, BadIdPage("missing", "CREATE_COMPLETE"),
             EastPage, BadIdPage("malformed", "CREATE_COMPLETE"),
             GovPage, WrongPartitionPage("us-gov-west-1", GovRow, "aws"),
             EastPage, WrongPartitionPage("us-east-1", EastRow, "aws-us-gov"),
             EastPage, InvalidRegionPage("aws", "zz-east-1"),
             EastPage, InvalidRegionPage("aws", "zz-north-1"),
             EastPage, InvalidRegionPage("aws", "us--east-1"),
             EastPage, WrongRegionPage,
             EastPage, BadIdPage("missing", ""),
             EastPage, BadIdPage("malformed", ""),
             EastPage, BadStatusPage,
             ChinaPage, InvalidRegionPage("aws-cn", "cn-south-1"),
             GovPage, InvalidRegionPage("aws-us-gov", "us-gov-north-1"),
             EastPage, InvalidEmptyPage("global"),
             ChinaPage, InvalidEmptyPage("cn-south-1"),
             GovPage, InvalidEmptyPage("us-gov-north-1"),
             Page("us-gov-west-1", <<>>, NoToken), EuropePage>>
      [] Scenario = "edge" ->
           HappyCalls \o <<EdgePage("DELETE_COMPLETE"), EdgePage("DELETE_IN_PROGRESS"),
                            EdgePage("DELETE_FAILED"), EdgePage("FUTURE_STATUS")>>

ExpectedOk(n) == <<"ok", n>>
ExpectedMalformed(n) == <<"MalformedStackId", n>>
HappyOutcomes == <<ExpectedOk(2), ExpectedOk(1), ExpectedOk(2)>>

ExpectedOutcomes ==
    CASE Scenario = "happy" -> HappyOutcomes
      [] Scenario = "failure" ->
           <<ExpectedOk(2), <<"MissingStackId", 1>>,
             ExpectedOk(2), ExpectedMalformed(1),
             ExpectedOk(1), ExpectedMalformed(1),
             ExpectedOk(2), ExpectedMalformed(1),
             ExpectedOk(2), ExpectedMalformed(0),
             ExpectedOk(2), ExpectedMalformed(0),
             ExpectedOk(2), ExpectedMalformed(0),
             ExpectedOk(2), ExpectedMalformed(1),
             ExpectedOk(2), <<"MissingStackId", 1>>,
             ExpectedOk(2), ExpectedMalformed(1),
             ExpectedOk(2), <<"MissingOrInvalidStatus", 1>>,
             ExpectedOk(1), ExpectedMalformed(0),
             ExpectedOk(1), ExpectedMalformed(0),
             ExpectedOk(2), <<"InvalidCaptureRegion", 0>>,
             ExpectedOk(1), <<"InvalidCaptureRegion", 0>>,
             ExpectedOk(1), <<"InvalidCaptureRegion", 0>>,
             ExpectedOk(0), ExpectedOk(1)>>
      [] Scenario = "edge" -> HappyOutcomes \o <<ExpectedOk(1), ExpectedOk(1), ExpectedOk(1), ExpectedOk(1)>>

RowError(row, region) ==
    IF row.id.kind = "missing" THEN "MissingStackId"
    ELSE IF row.id.kind # "arn" \/ row.id.region # region
                \/ <<row.id.partition, row.id.region>> \notin ValidLocations
         THEN "MalformedStackId"
         ELSE IF row.status = "" THEN "MissingOrInvalidStatus"
         ELSE "none"

Evidence == [stackId |-> "present", status |-> "present"]

StackRecord(id, region, status) ==
    [stackId |-> id, region |-> region, status |-> status, evidence |-> Evidence]

Result(kind, records, token) == [kind |-> kind, records |-> records, token |-> token]

VARIABLES captured, staged, observations
vars == <<captured, staged, observations>>

Init ==
    /\ captured = NoCapture
    /\ staged = <<>>
    /\ observations = <<>>

Capture ==
    /\ captured = NoCapture
    /\ Len(observations) < Len(Calls)
    /\ captured' = Calls[Len(observations) + 1]
    /\ UNCHANGED <<staged, observations>>

HasNextRow == Len(staged) < Len(captured.rows)
NextRow == captured.rows[Len(staged) + 1]

StageRecord ==
    /\ HasNextRow
    /\ RowError(NextRow, captured.region) = "none"
    /\ staged' = Append(staged, StackRecord(NextRow.id, captured.region, NextRow.status))
    /\ UNCHANGED <<captured, observations>>

Return(result) ==
    /\ observations' = Append(observations, [input |-> captured, result |-> result,
                                              stagedCount |-> Len(staged)])
    /\ captured' = NoCapture
    /\ staged' = <<>>

RejectPage ==
    /\ HasNextRow
    /\ LET error == RowError(NextRow, captured.region) IN
           /\ error # "none"
           /\ Return(Result(error, <<>>, NoToken))

InvalidEmptyRegion == Len(captured.rows) = 0 /\ ~ValidCaptureRegion(captured.region)

RejectCapture ==
    /\ captured # NoCapture
    /\ InvalidEmptyRegion
    /\ Return(Result("InvalidCaptureRegion", <<>>, NoToken))

AcceptPage ==
    /\ captured # NoCapture
    /\ Len(staged) = Len(captured.rows)
    /\ ~InvalidEmptyRegion
    /\ Return(Result("ok", staged, captured.token))

Complete == /\ Len(observations) = Len(Calls)
            /\ captured = NoCapture

Finished == Complete /\ UNCHANGED vars

Next == Capture \/ StageRecord \/ RejectPage \/ RejectCapture \/ AcceptPage \/ Finished
Spec == Init /\ [][Next]_vars

Inputs == {Calls[i] : i \in 1..Len(Calls)}
InputRows == UNION {{page.rows[i] : i \in 1..Len(page.rows)} : page \in Inputs}

RecordSet ==
    [stackId : {row.id : row \in InputRows},
     region : {page.region : page \in Inputs},
     status : {row.status : row \in InputRows},
     evidence : {Evidence}]

BoundedRecords(records) ==
    /\ Len(records) <= 2
    /\ \A i \in 1..Len(records) : records[i] \in RecordSet

TypeOK ==
    /\ captured \in Inputs \cup {NoCapture}
    /\ BoundedRecords(staged)
    /\ Len(observations) <= Len(Calls)
    /\ \A i \in 1..Len(observations) :
         LET call == observations[i] IN
           /\ call.input \in Inputs
           /\ call.stagedCount \in 0..2
           /\ call.result.kind \in {"ok", "MissingStackId", "MalformedStackId",
                                    "MissingOrInvalidStatus", "InvalidCaptureRegion"}
           /\ call.result.token \in {NoToken} \cup {page.token : page \in Inputs}
           /\ BoundedRecords(call.result.records)

HistoryShape ==
    /\ Len(observations) <= Len(Calls)
    /\ \A i \in 1..Len(observations) : observations[i].input = Calls[i]
    /\ IF captured = NoCapture THEN staged = <<>>
       ELSE /\ Len(observations) < Len(Calls)
            /\ captured = Calls[Len(observations) + 1]

ObservationIntegrity ==
    \A i \in 1..Len(observations) :
        <<observations[i].result.kind, observations[i].stagedCount>> = ExpectedOutcomes[i]

PreservesPrefix(page, records) ==
    /\ Len(records) <= Len(page.rows)
    /\ \A i \in 1..Len(records) :
         /\ records[i].stackId = page.rows[i].id
         /\ records[i].region = page.region
         /\ records[i].status = page.rows[i].status
         /\ records[i].evidence = Evidence

StagedPrefix == PreservesPrefix(captured, staged)

PageAtomicity ==
    \A i \in 1..Len(observations) :
        LET call == observations[i] IN
            IF call.result.kind = "ok" THEN
                /\ Len(call.result.records) = Len(call.input.rows)
                /\ PreservesPrefix(call.input, call.result.records)
                /\ call.result.token = call.input.token
            ELSE
                /\ call.result.records = <<>>
                /\ call.result.token = NoToken

WitnessHappy ==
    /\ Scenario = "happy"
    /\ Complete
    /\ ObservationIntegrity
    /\ PageAtomicity
    /\ observations[1].input = observations[3].input
    /\ observations[1].result = observations[3].result
    /\ observations[1].result # observations[2].result

WitnessFailure ==
    /\ Scenario = "failure"
    /\ Complete
    /\ ObservationIntegrity
    /\ PageAtomicity
    /\ \A i \in 1..Len(observations) :
         observations[i].result.kind # "ok" =>
           /\ i \in 2..(Len(observations) - 1)
           /\ observations[i - 1].result.kind = "ok"
           /\ observations[i - 1].result.token # NoToken
           /\ observations[i].input.token # NoToken
           /\ observations[i + 1].result.kind = "ok"
    /\ observations[Len(observations)].result.token = NoToken

WitnessEdge ==
    /\ Scenario = "edge"
    /\ Complete
    /\ ObservationIntegrity
    /\ PageAtomicity
    /\ observations[4].result.records[1].status = "DELETE_COMPLETE"
    /\ observations[5].result.records[1].status = "DELETE_IN_PROGRESS"
    /\ observations[6].result.records[1].status = "DELETE_FAILED"
    /\ observations[7].result.records[1].status = "FUTURE_STATUS"

NotReachedHappy == ~WitnessHappy
NotReachedFailure == ~WitnessFailure
NotReachedEdge == ~WitnessEdge
====
