---- MODULE AssessmentAio05AuroraMysqlTie ----
EXTENDS Naturals, Sequences, FiniteSets

Base == INSTANCE AssessmentAio05Grammar

CONSTANT Order

TieSource == Base!AsciiSource("aurora:8.4:tied")
TiePatchSeven == [Base!AuroraMysql84Row EXCEPT !.source = TieSource]
TiePatchEight == [TiePatchSeven EXCEPT !.parts[6] = "8"]
TiePaddedPatch == [Base!AuroraMysql84PaddedPatchFixture.input EXCEPT
                    !.source = Base!AsciiSource("aurora:8.4:padded-patch")]
TieInputPair ==
    IF Order = "forward" THEN <<TiePatchSeven, TiePatchEight>>
    ELSE <<TiePatchEight, TiePatchSeven>>
TieMalformedBatch == <<TieInputPair[1], TiePaddedPatch, TieInputPair[2]>>
TieRecoveryPair == <<TieInputPair[2], TieInputPair[1]>>
TieTargetSeven ==
    [engine |-> "aurora-mysql", version |-> <<"8", "4", "mysql_aurora", "8", "4", "7">>,
     kind |-> "StandardSupportEnd", date |-> Base!D20310405, sourceId |-> "aurora:8.4:tied"]
TieTargetEight == [TieTargetSeven EXCEPT !.version[6] = "8"]
ExpectedConsumerPair == <<TieTargetSeven, TieTargetEight>>

D20320405 == [Base!D20310405 EXCEPT !.text = "2032-04-05", !.y = 2032]
EarlyRow == [TiePatchSeven EXCEPT !.source = Base!AsciiSource("aurora:z:early")]
SourceFirstRow ==
    [TiePatchEight EXCEPT !.date = Base!D20311005, !.kind = "ExtendedSupportEnd",
                         !.source = Base!AsciiSource("aurora:a:tie")]
SourceLastRow ==
    Base!Row("aurora-mysql", Base!AuroraMysqlHotfixParts, "StandardSupportEnd",
             Base!D20311005, Base!AsciiSource("aurora:z:tie"))
LateRow ==
    Base!Row("aurora-mysql", <<"5", "7", "mysql_aurora", "2", "12", "4">>,
             "StandardSupportEnd", D20320405, Base!AsciiSource("aurora:a:late"))
DateSourceInput ==
    IF Order = "forward" THEN <<LateRow, SourceFirstRow, EarlyRow, SourceLastRow>>
    ELSE <<SourceLastRow, EarlyRow, SourceFirstRow, LateRow>>
ExpectedDateSourceCalendar ==
    <<[TieTargetSeven EXCEPT !.sourceId = "aurora:z:early"],
      [TieTargetEight EXCEPT !.date = Base!D20311005, !.kind = "ExtendedSupportEnd",
                            !.sourceId = "aurora:a:tie"],
      [TieTargetSeven EXCEPT !.date = Base!D20311005, !.version = <<"3", "05", "0", "1">>,
                            !.sourceId = "aurora:z:tie"],
      [TieTargetSeven EXCEPT !.date = D20320405, !.sourceId = "aurora:a:late",
                            !.version = <<"5", "7", "mysql_aurora", "2", "12", "4">>]>>

FixtureDateRank(date) == date.y * 10000 + date.m * 100 + date.d
FixtureSourceRank(id) ==
    CASE id = "aurora:8.4:tied" -> 0
      [] id = "aurora:a:late" -> 1
      [] id = "aurora:a:tie" -> 2
      [] id = "aurora:z:early" -> 3
      [] id = "aurora:z:tie" -> 4
FixtureVersionRank(parts) ==
    CASE parts = SourceLastRow.parts -> 0
      [] parts = LateRow.parts -> 1
      [] parts = TiePatchSeven.parts -> 2
      [] parts = TiePatchEight.parts -> 3
FixtureBefore(left, right) ==
    LET leftDate == FixtureDateRank(left.date)
        rightDate == FixtureDateRank(right.date)
    IN IF leftDate # rightDate THEN leftDate < rightDate
       ELSE IF left.source.id # right.source.id THEN
           FixtureSourceRank(left.source.id) < FixtureSourceRank(right.source.id)
       ELSE IF left.kind # right.kind THEN left.kind = "StandardSupportEnd"
       ELSE FixtureVersionRank(left.parts) < FixtureVersionRank(right.parts)

FirstBatchError(batch) ==
    LET errors == [i \in 1..Len(batch) |-> Base!ErrorFor(batch[i])]
        failed == {i \in DOMAIN errors : errors[i] # "none"}
    IN IF failed = {} THEN "none"
       ELSE errors[CHOOSE i \in failed : \A j \in failed : i <= j]

ConsumerFixtureCalendar(batch) ==
    LET indices == 1..Len(batch)
        rank == [i \in indices |-> 1 + Cardinality({j \in indices : FixtureBefore(batch[j], batch[i])})]
    IN [position \in indices |->
        LET i == CHOOSE j \in indices : rank[j] = position IN Base!CalendarTarget(batch[i])]

OutputSequences == {<<>>, <<TieTargetSeven>>, <<TieTargetEight>>,
                    <<TieTargetSeven, TieTargetEight>>, <<TieTargetEight, TieTargetSeven>>}

VARIABLES tiePhase, tiePublished, tieFirstPublication, tieError
tieVars == <<tiePhase, tiePublished, tieFirstPublication, tieError>>

TieInit ==
    /\ tiePhase = "ready"
    /\ tiePublished = <<>>
    /\ tieFirstPublication = <<>>
    /\ tieError = "none"

ConsumeFixtureBatch(batch, nextPhase) ==
    LET decisionError == FirstBatchError(batch)
        publication == IF decisionError = "none" THEN ConsumerFixtureCalendar(batch) ELSE <<>>
    IN /\ tiePhase' = nextPhase
       /\ tiePublished' = publication
       /\ tieFirstPublication' = IF tiePhase = "ready" THEN publication ELSE tieFirstPublication
       /\ tieError' = decisionError

InitialConsumer ==
    /\ tiePhase = "ready"
    /\ ConsumeFixtureBatch(TieInputPair, "retained")

RejectMalformedPatch ==
    /\ tiePhase = "retained"
    /\ ConsumeFixtureBatch(TieMalformedBatch, "rejected")

RecoveryConsumer ==
    /\ tiePhase = "rejected"
    /\ ConsumeFixtureBatch(TieRecoveryPair, "recovered")

Terminal ==
    /\ tiePhase = "recovered"
    /\ UNCHANGED tieVars

TieNext == InitialConsumer \/ RejectMalformedPatch \/ RecoveryConsumer \/ Terminal
TieSpec == TieInit /\ [][TieNext]_tieVars
       /\ WF_tieVars(InitialConsumer)
       /\ WF_tieVars(RejectMalformedPatch)
       /\ WF_tieVars(RecoveryConsumer)

TieTypeOK ==
    /\ Order \in {"forward", "reverse"}
    /\ tiePhase \in {"ready", "retained", "rejected", "recovered"}
    /\ tiePublished \in OutputSequences
    /\ tieFirstPublication \in OutputSequences
    /\ tieError \in Base!Errors

TieInputsAreExactAndAccepted ==
    /\ TiePatchSeven.engine = "aurora-mysql"
    /\ TiePatchSeven.parts = <<"8", "4", "mysql_aurora", "8", "4", "7">>
    /\ TiePatchEight.engine = "aurora-mysql"
    /\ TiePatchEight.parts = <<"8", "4", "mysql_aurora", "8", "4", "8">>
    /\ TiePatchSeven.kind = "StandardSupportEnd"
    /\ TiePatchEight.kind = "StandardSupportEnd"
    /\ TiePatchSeven.date.text = "2031-04-05"
    /\ TiePatchEight.date.text = "2031-04-05"
    /\ TiePatchSeven.source.id = "aurora:8.4:tied"
    /\ TiePatchEight.source.id = "aurora:8.4:tied"
    /\ TiePaddedPatch.parts = <<"8", "4", "mysql_aurora", "8", "4", "07">>
    /\ Base!ErrorFor(TiePatchSeven) = "none"
    /\ Base!ErrorFor(TiePatchEight) = "none"
    /\ Base!ErrorFor(TiePaddedPatch) = "InvalidEngineVersion"
    /\ FirstBatchError(DateSourceInput) = "none"

ConsumerRetainsBothPatches ==
    (tiePhase \in {"retained", "rejected", "recovered"}) =>
        /\ tieFirstPublication = ExpectedConsumerPair
        /\ Len(tieFirstPublication) = 2
        /\ tieFirstPublication[1] # tieFirstPublication[2]
        /\ tieFirstPublication[1].version = TiePatchSeven.parts
        /\ tieFirstPublication[2].version = TiePatchEight.parts

ConsumerPreservesExactFields ==
    (tiePhase \in {"retained", "recovered"}) =>
        /\ tiePublished = ExpectedConsumerPair
        /\ tieError = "none"
        /\ ConsumerFixtureCalendar(DateSourceInput) = ExpectedDateSourceCalendar

MalformedRejectionClearsPublication ==
    (tiePhase = "rejected") =>
        /\ tiePublished = <<>>
        /\ tieError = "InvalidEngineVersion"
        /\ tieFirstPublication = ExpectedConsumerPair

RecoveryRestoresBothPatches ==
    (tiePhase = "recovered") =>
        /\ tiePublished = ExpectedConsumerPair
        /\ tieFirstPublication = ExpectedConsumerPair
        /\ tieError = "none"

InitialConsumerRetainsBoth ==
    <> (tiePhase = "retained" /\ tiePublished = ExpectedConsumerPair)
MalformedAttemptClearsBoth ==
    <> (tiePhase = "rejected" /\ tiePublished = <<>>
        /\ tieError = "InvalidEngineVersion")
RecoveryEventuallyCompletes ==
    <> (tiePhase = "recovered" /\ tiePublished = ExpectedConsumerPair)
====
