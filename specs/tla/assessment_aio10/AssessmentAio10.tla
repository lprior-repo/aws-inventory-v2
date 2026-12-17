---------------- MODULE AssessmentAio10 ----------------
EXTENDS Integers, Sequences

CONSTANT MaxHistory
ASSUME MaxHistory \in {1, 2, 3, 4}

Records == <<
    [certificate |-> "cert-1", identityValid |-> TRUE, source |-> "acm:certificate:cert-1", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> TRUE, precisionOK |-> TRUE, localMillis |-> 3600125, offsetMinutes |-> 60],
    [certificate |-> "cert-1", identityValid |-> TRUE, source |-> "acm:certificate:cert-1", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> TRUE, precisionOK |-> TRUE, localMillis |-> 125, offsetMinutes |-> 0],
    [certificate |-> "cert-1", identityValid |-> TRUE, source |-> "acm:certificate:cert-1", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> TRUE, precisionOK |-> TRUE, localMillis |-> 3660125, offsetMinutes |-> 61],
    [certificate |-> "cert-1", identityValid |-> TRUE, source |-> "acm:certificate:cert-1", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> FALSE, precisionOK |-> TRUE, localMillis |-> 3600250, offsetMinutes |-> 60],
    [certificate |-> "cert-1", identityValid |-> TRUE, source |-> "acm:certificate:cert-1", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> TRUE, precisionOK |-> FALSE, localMillis |-> 3600125, offsetMinutes |-> 60],
    [certificate |-> "cert-1", identityValid |-> TRUE, source |-> "acm:certificate:cert-1", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> FALSE, precisionOK |-> FALSE, localMillis |-> 3600125, offsetMinutes |-> 60],
    [certificate |-> "cert-2", identityValid |-> TRUE, source |-> "acm:certificate:cert-2", sourceValid |-> TRUE, region |-> "eu-west-1", expiryPresent |-> TRUE, timestampValid |-> TRUE, precisionOK |-> TRUE, localMillis |-> 125, offsetMinutes |-> -60],
    [certificate |-> "cert-leap", identityValid |-> TRUE, source |-> "acm:certificate:cert-leap", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> FALSE, precisionOK |-> TRUE, localMillis |-> 86400125, offsetMinutes |-> 0],
    [certificate |-> "cert-unknown-expiry", identityValid |-> TRUE, source |-> "acm:certificate:cert-unknown-expiry", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> FALSE, timestampValid |-> FALSE, precisionOK |-> FALSE, localMillis |-> 0, offsetMinutes |-> 0],
    [certificate |-> "cert-4", identityValid |-> TRUE, source |-> "", sourceValid |-> FALSE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> TRUE, precisionOK |-> TRUE, localMillis |-> 3600125, offsetMinutes |-> 60],
    [certificate |-> "", identityValid |-> FALSE, source |-> "acm:certificate:cert-5", sourceValid |-> TRUE, region |-> "us-west-2", expiryPresent |-> TRUE, timestampValid |-> TRUE, precisionOK |-> TRUE, localMillis |-> 3600125, offsetMinutes |-> 60]
>>

RecordValues == {Records[i] : i \in 1..Len(Records)}
LeapSecondValues == {record \in RecordValues : record.certificate = "cert-leap"}
AbsentExpiryValues == {record \in RecordValues : record.expiryPresent = FALSE}

EmptyRecord ==
    [certificate |-> "", identityValid |-> FALSE, source |-> "", sourceValid |-> FALSE, region |-> "", expiryPresent |-> FALSE, timestampValid |-> FALSE, precisionOK |-> FALSE, localMillis |-> 0, offsetMinutes |-> 0]

NoInstant == [present |-> FALSE, value |-> 0]

NoPublication ==
    [present |-> FALSE,
     certificate |-> "",
     region |-> "",
     source |-> "",
     instant |-> NoInstant]

UTCExpiry(record) == record.localMillis - (record.offsetMinutes * 60000)

Outcome(record) ==
    IF ~record.identityValid \/ ~record.sourceValid THEN "rejected"
    ELSE IF ~record.expiryPresent THEN "unknown"
    ELSE IF ~record.timestampValid \/ ~record.precisionOK THEN "rejected"
    ELSE "known"

ExpectedOutcome(record) ==
    IF record.identityValid /\ record.sourceValid
    THEN IF record.expiryPresent
         THEN IF record.timestampValid /\ record.precisionOK
              THEN "known"
              ELSE "rejected"
         ELSE "unknown"
    ELSE "rejected"

KnownPublication(record) ==
    [present |-> TRUE,
     certificate |-> record.certificate,
     region |-> record.region,
     source |-> record.source,
     instant |-> [present |-> TRUE, value |-> UTCExpiry(record)]]

UndatedPublication(record) ==
    [present |-> TRUE,
     certificate |-> record.certificate,
     region |-> record.region,
     source |-> record.source,
     instant |-> NoInstant]

PublishedFor(record) ==
    IF Outcome(record) = "known" THEN KnownPublication(record)
    ELSE IF Outcome(record) = "unknown" THEN UndatedPublication(record)
    ELSE NoPublication

PublicationValues ==
    {NoPublication}
    \cup {KnownPublication(record) : record \in RecordValues}
    \cup {UndatedPublication(record) : record \in RecordValues}

ObservationValues ==
    {[record |-> record,
      outcome |-> Outcome(record),
      publication |-> PublishedFor(record)] : record \in RecordValues}

VARIABLES history, result, published, phase
vars == <<history, result, published, phase>>

LatestRecord == IF Len(history) = 0 THEN EmptyRecord ELSE history[Len(history)].record

Init ==
    /\ history = <<>>
    /\ result = "none"
    /\ published = NoPublication
    /\ phase = "running"

Submit(record) ==
    /\ phase = "running"
    /\ Len(history) < MaxHistory
    /\ result' = Outcome(record)
    /\ published' = PublishedFor(record)
    /\ history' = Append(history,
          [record |-> record,
           outcome |-> Outcome(record),
           publication |-> PublishedFor(record)])
    /\ UNCHANGED phase

SubmitAny == \E record \in RecordValues: Submit(record)

Halt ==
    /\ phase = "running"
    /\ Len(history) = MaxHistory
    /\ phase' = "stopped"
    /\ UNCHANGED <<history, result, published>>

Stutter ==
    /\ phase = "stopped"
    /\ UNCHANGED vars

Next == SubmitAny \/ Halt \/ Stutter

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"running", "stopped"}
    /\ history \in Seq(ObservationValues)
    /\ Len(history) <= MaxHistory
    /\ result \in {"none", "known", "unknown", "rejected"}
    /\ (Len(history) = 0) <=> (result = "none")
    /\ published \in PublicationValues

HistoryIntegrity ==
    \A i \in 1..Len(history):
        /\ history[i].outcome = Outcome(history[i].record)
        /\ history[i].publication = PublishedFor(history[i].record)

IndependentOutput ==
    /\ result = (IF Len(history) = 0 THEN "none" ELSE Outcome(LatestRecord))
    /\ published = PublishedFor(LatestRecord)

PublicationIsFunctionOfInput ==
    \A i, j \in 1..Len(history):
        history[i].record = history[j].record =>
            /\ history[i].outcome = history[j].outcome
            /\ history[i].publication = history[j].publication

InstantAgreement ==
    \A i, j \in 1..Len(history):
        /\ history[i].outcome = "known"
        /\ history[j].outcome = "known"
        /\ history[i].record.certificate = history[j].record.certificate
        /\ UTCExpiry(history[i].record) = UTCExpiry(history[j].record)
        => history[i].publication.instant = history[j].publication.instant

OrderedPriorityIsRespected ==
    /\ \A i \in 1..Len(history):
           history[i].outcome = ExpectedOutcome(history[i].record)
    /\ (Len(history) > 0 => result = ExpectedOutcome(LatestRecord))

IdentityPrecedesTimestamp ==
    \A i \in 1..Len(history):
        (\/ ~history[i].record.identityValid
         \/ ~history[i].record.sourceValid)
        => history[i].outcome = "rejected"

AbsenceIsUnknownNotRejected ==
    \A i \in 1..Len(history):
        (/\ history[i].record.identityValid
         /\ history[i].record.sourceValid
         /\ ~history[i].record.expiryPresent)
        => /\ history[i].outcome = "unknown"
           /\ history[i].publication.present
           /\ ~history[i].publication.instant.present

InvalidTimestampIsRejectedWithoutExpiry ==
    \A i \in 1..Len(history):
        (/\ history[i].record.identityValid
         /\ history[i].record.sourceValid
         /\ history[i].record.expiryPresent
         /\ ~(history[i].record.timestampValid /\ history[i].record.precisionOK))
        => /\ history[i].outcome = "rejected"
           /\ history[i].publication = NoPublication

LeapSecondIsAdverse ==
    \A record \in LeapSecondValues:
        /\ Outcome(record) = "rejected"
        /\ PublishedFor(record) = NoPublication

FailureAfterSuccess ==
    \A i \in 1..(Len(history) - 1):
        (/\ history[i].outcome = "known"
         /\ history[i + 1].outcome = "rejected"
         /\ history[i].record.certificate = history[i + 1].record.certificate
         /\ history[i].record.source = history[i + 1].record.source)
        => /\ history[i + 1].publication = NoPublication
           /\ history[i + 1].publication # history[i].publication

PostSuccessAdverseIsClean ==
    \A i \in 1..(Len(history) - 1):
        (history[i].outcome = "known" /\ history[i + 1].outcome = "rejected")
        => /\ history[i + 1].publication = NoPublication
           /\ ~history[i + 1].publication.present

NoStaleFailure ==
    /\ \A i \in 1..Len(history):
           history[i].outcome = "rejected" => history[i].publication = NoPublication
    /\ (result = "rejected" => published = NoPublication)

UnknownExpiryIsNotInvented ==
    /\ \A i \in 1..Len(history):
           history[i].outcome = "unknown" => ~history[i].publication.instant.present
    /\ (result = "unknown" => ~published.instant.present)

KnownExpiryMatchesEvidence ==
    \A i \in 1..Len(history):
        history[i].outcome = "known" =>
        /\ history[i].publication.present
        /\ history[i].publication.instant.present
        /\ history[i].publication.certificate = history[i].record.certificate
        /\ history[i].publication.region = history[i].record.region
        /\ history[i].publication.source = history[i].record.source
        /\ history[i].publication.instant.value = UTCExpiry(history[i].record)

UTCNormalizationIsExact ==
    \A i \in 1..Len(history):
        history[i].outcome = "known" =>
        history[i].publication.instant.value
            + (history[i].record.offsetMinutes * 60000)
            = history[i].record.localMillis

RejectedHasNoInstant ==
    \A i \in 1..Len(history):
        history[i].outcome = "rejected" =>
            /\ ~history[i].publication.present
            /\ ~history[i].publication.instant.present

NoPartialPublication ==
    /\ (result = "known" => published.present /\ published.instant.present)
    /\ (result = "unknown" => published.present /\ ~published.instant.present)
    /\ (result \in {"none", "rejected"} => published = NoPublication)
    /\ (published.present =>
            /\ published.certificate # ""
            /\ published.region # ""
            /\ published.source # ""
            /\ (published.instant.present => result = "known")
            /\ (~published.instant.present => result = "unknown"))

Terminal ==
    /\ Len(history) <= MaxHistory
    /\ (phase = "stopped" => Len(history) = MaxHistory)

SameArtifact(a, b) ==
    /\ a.record.certificate = b.record.certificate
    /\ a.record.source = b.record.source

RepeatSuccess(events, i) ==
    /\ events[i].outcome = "known"
    /\ events[i + 1].outcome = "known"
    /\ SameArtifact(events[i], events[i + 1])
    /\ UTCExpiry(events[i].record) = UTCExpiry(events[i + 1].record)
    /\ events[i].publication.instant.present
    /\ events[i + 1].publication.instant.present

RepeatSuccessAgreement ==
    \A i \in 1..(Len(history) - 1):
        RepeatSuccess(history, i)
        => /\ history[i].publication = history[i + 1].publication
           /\ history[i].outcome = history[i + 1].outcome

RepeatedSuccessThenAdverse(events, i) ==
    /\ RepeatSuccess(events, i)
    /\ events[i].publication = events[i + 1].publication
    /\ SameArtifact(events[i], events[i + 2])
    /\ events[i + 2].outcome = "rejected"
    /\ events[i + 2].publication = NoPublication

EdgeIsAbsentExpiryBoundary ==
    \A i \in 1..Len(history):
        history[i].outcome = "unknown" =>
        /\ history[i].record.expiryPresent = FALSE
        /\ history[i].record.identityValid
        /\ history[i].record.sourceValid
        /\ history[i].publication.present
        /\ ~history[i].publication.instant.present
        /\ history[i].publication.certificate # ""
        /\ history[i].publication.certificate = history[i].record.certificate
        /\ history[i].publication.region = history[i].record.region
        /\ history[i].publication.source = history[i].record.source

HappyWitness ==
    /\ Len(history) = 2
    /\ RepeatSuccess(history, 1)
    /\ history[1].publication = history[2].publication
    /\ history[1].publication.instant.present

FailureWitness ==
    /\ Len(history) = 3
    /\ RepeatedSuccessThenAdverse(history, 1)
    /\ history[1].publication.instant = history[2].publication.instant
    /\ history[1].publication.instant.value # 0
    /\ result = "rejected"
    /\ published = NoPublication
    /\ published # history[1].publication

EdgeWitness ==
    /\ Len(history) = 1
    /\ history[1].record.expiryPresent = FALSE
    /\ history[1].record.identityValid
    /\ history[1].record.certificate # ""
    /\ history[1].record.sourceValid
    /\ history[1].record.source # ""
    /\ history[1].record.region # ""
    /\ history[1].outcome = "unknown"
    /\ result = "unknown"
    /\ history[1].publication.present
    /\ ~history[1].publication.instant.present
    /\ history[1].publication.certificate = history[1].record.certificate
    /\ history[1].publication.region = history[1].record.region
    /\ history[1].publication.source = history[1].record.source
    /\ published = history[1].publication
    /\ ~published.instant.present

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

=============================================================
