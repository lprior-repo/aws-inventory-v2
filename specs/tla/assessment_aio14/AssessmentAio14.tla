---- MODULE AssessmentAio14 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT RepeatLimit

Nothing == [tag |-> "None"]
Just(value) == [tag |-> "Some", value |-> value]
Date(year, ordinal) == [year |-> year, ordinal |-> ordinal]

Dates == {Date(2031, 95), Date(2031, 156), Date(2031, 278)}
StartMillis == 125
EndMillis == 3600125
Instants == {Nothing, Just(StartMillis), Just(EndMillis)}
Sources == 0..9
Kinds == 1..9
Targets == 10..99

CertificateSource == 1
EksSource == 2
LambdaBlockSource == 3
LambdaDeprecationSource == 4
RdsSource == 5
RetirementSource == 6
ScheduleSource == 7
LifecycleMissingSource == 8
UndatedRetirementSource == 9

CertificateKind == 1
EksStandardKind == 2
RetirementKind == 3
RdsStandardKind == 4
ScheduleKind == 5
LambdaBlockKind == 6
EksExtendedKind == 7
UnknownLifecycleKind == 8
LambdaDeprecationKind == 9

CertificateTarget == 10
EksTarget == 20
LambdaNodeTarget == 30
LambdaPythonTarget == 31
RdsTargetA == 40
RdsTargetB == 41
RetirementTarget == 50
ScheduleTarget == 60
UnknownTarget == 99

DatedSignal(source, date, kind, target, instant, endInstant) ==
    [source |-> source, date |-> Just(date), kind |-> kind, target |-> target,
     instant |-> instant, endInstant |-> endInstant, cause |-> Nothing]

UndatedSignal(source, kind, target) ==
    [source |-> source, date |-> Nothing, kind |-> kind, target |-> target,
     instant |-> Nothing, endInstant |-> Nothing, cause |-> Just("UnknownDate")]

RejectedSignal(kind, target) ==
    [source |-> 0, date |-> Just(Date(2031, 95)), kind |-> kind,
     target |-> target, instant |-> Nothing, endInstant |-> Nothing,
     cause |-> Nothing]

ExpectedAdverseRejectedLifecycle ==
    RejectedSignal(UnknownLifecycleKind, UnknownTarget)

AcceptedSignals ==
    <<DatedSignal(ScheduleSource, Date(2031, 95), ScheduleKind,
                  ScheduleTarget, Just(StartMillis), Just(EndMillis)),
      DatedSignal(EksSource, Date(2031, 95), EksStandardKind,
                  EksTarget, Nothing, Nothing),
      DatedSignal(RetirementSource, Date(2031, 95), RetirementKind,
                  RetirementTarget, Nothing, Nothing),
      DatedSignal(RdsSource, Date(2031, 95), RdsStandardKind,
                  RdsTargetB, Nothing, Nothing),
      DatedSignal(CertificateSource, Date(2031, 95), CertificateKind,
                  CertificateTarget, Just(StartMillis), Nothing),
      DatedSignal(EksSource, Date(2031, 278), EksExtendedKind,
                  EksTarget, Nothing, Nothing),
      DatedSignal(RdsSource, Date(2031, 95), RdsStandardKind,
                  RdsTargetA, Nothing, Nothing),
      DatedSignal(LambdaBlockSource, Date(2031, 278), LambdaBlockKind,
                  LambdaPythonTarget, Nothing, Nothing),
      DatedSignal(LambdaBlockSource, Date(2031, 156), LambdaBlockKind,
                  LambdaNodeTarget, Nothing, Nothing),
      DatedSignal(LambdaDeprecationSource, Date(2031, 95), LambdaDeprecationKind,
                  LambdaPythonTarget, Nothing, Nothing)>>

AdverseSignals ==
    <<UndatedSignal(UndatedRetirementSource, RetirementKind, RetirementTarget),
      DatedSignal(EksSource, Date(2031, 95), EksStandardKind,
                  EksTarget, Nothing, Nothing),
      UndatedSignal(EksSource, EksExtendedKind, EksTarget),
      ExpectedAdverseRejectedLifecycle,
      UndatedSignal(LifecycleMissingSource, UnknownLifecycleKind, UnknownTarget)>>

CallSignals(index) ==
    IF index <= RepeatLimit THEN AcceptedSignals ELSE AdverseSignals

SeqSet(sequence) == {sequence[index] : index \in DOMAIN sequence}

IsDated(signal) == signal.source # 0 /\ signal.date.tag = "Some"
IsUndated(signal) == signal.source # 0 /\ signal.date.tag = "None"
IsRejected(signal) == signal.source = 0

SignalWellFormed(signal) ==
    /\ signal.source \in Sources
    /\ signal.date \in {Nothing} \cup {Just(date) : date \in Dates}
    /\ signal.kind \in Kinds
    /\ signal.target \in Targets
    /\ signal.instant \in Instants
    /\ signal.endInstant \in Instants
    /\ signal.cause \in {Nothing, Just("UnknownDate")}
    /\ (IsDated(signal) => signal.cause = Nothing)
    /\ (IsUndated(signal) => signal.cause = Just("UnknownDate"))
    /\ (IsRejected(signal) => signal.date.tag = "Some")
    /\ (IsDated(signal) \/ IsUndated(signal) \/ IsRejected(signal))
    /\ (IsRejected(signal) => signal.kind = UnknownLifecycleKind)
    /\ (IsRejected(signal) => signal.target = UnknownTarget)

EntryOf(signal) ==
    [date |-> signal.date.value, instant |-> signal.instant,
     endInstant |-> signal.endInstant, source |-> signal.source,
     kind |-> signal.kind, target |-> signal.target]

DatedEntry(source, date, kind, target, instant, endInstant) ==
    [date |-> date, instant |-> instant, endInstant |-> endInstant,
     source |-> source, kind |-> kind, target |-> target]

UndatedOf(signal) ==
    [source |-> signal.source, kind |-> signal.kind,
     cause |-> signal.cause.value, target |-> signal.target]

RejectedOf(signal) ==
    [source |-> signal.source, kind |-> signal.kind,
     cause |-> "MissingSourceId", target |-> signal.target]

DateLess(left, right) ==
    left.year < right.year \/ (left.year = right.year /\ left.ordinal < right.ordinal)

OptionalIntLess(left, right) ==
    IF left.tag # right.tag
    THEN left.tag = "None"
    ELSE IF left.tag = "Some" THEN left.value < right.value ELSE FALSE

EntryLess(left, right) ==
    IF left.date # right.date THEN DateLess(left.date, right.date)
    ELSE IF left.source # right.source THEN left.source < right.source
    ELSE IF left.kind # right.kind THEN left.kind < right.kind
    ELSE IF left.target # right.target THEN left.target < right.target
    ELSE IF left.instant # right.instant THEN OptionalIntLess(left.instant, right.instant)
    ELSE OptionalIntLess(left.endInstant, right.endInstant)

UndatedLess(left, right) ==
    IF left.source # right.source THEN left.source < right.source
    ELSE IF left.kind # right.kind THEN left.kind < right.kind
    ELSE left.target < right.target

RejectedLess(left, right) ==
    IF left.source # right.source THEN left.source < right.source
    ELSE IF left.kind # right.kind THEN left.kind < right.kind
    ELSE left.target < right.target

SortBy(sequence, less(_, _)) ==
    [slot \in 1..Len(sequence) |->
        sequence[CHOOSE position \in DOMAIN sequence :
            Cardinality({other \in DOMAIN sequence :
                less(sequence[other], sequence[position])
                \/ (sequence[other] = sequence[position] /\ other < position)})
                = slot - 1]]

SequenceOrdered(sequence, less(_, _)) ==
    \A left, right \in DOMAIN sequence:
        left < right => less(sequence[left], sequence[right])
                       \/ sequence[left] = sequence[right]

ExpectedAcceptedDated ==
    <<DatedEntry(CertificateSource, Date(2031, 95), CertificateKind,
                 CertificateTarget, Just(StartMillis), Nothing),
      DatedEntry(EksSource, Date(2031, 95), EksStandardKind,
                 EksTarget, Nothing, Nothing),
      DatedEntry(LambdaDeprecationSource, Date(2031, 95), LambdaDeprecationKind,
                 LambdaPythonTarget, Nothing, Nothing),
      DatedEntry(RdsSource, Date(2031, 95), RdsStandardKind,
                 RdsTargetA, Nothing, Nothing),
      DatedEntry(RdsSource, Date(2031, 95), RdsStandardKind,
                 RdsTargetB, Nothing, Nothing),
      DatedEntry(RetirementSource, Date(2031, 95), RetirementKind,
                 RetirementTarget, Nothing, Nothing),
      DatedEntry(ScheduleSource, Date(2031, 95), ScheduleKind,
                 ScheduleTarget, Just(StartMillis), Just(EndMillis)),
      DatedEntry(LambdaBlockSource, Date(2031, 156), LambdaBlockKind,
                 LambdaNodeTarget, Nothing, Nothing),
      DatedEntry(EksSource, Date(2031, 278), EksExtendedKind,
                 EksTarget, Nothing, Nothing),
      DatedEntry(LambdaBlockSource, Date(2031, 278), LambdaBlockKind,
                 LambdaPythonTarget, Nothing, Nothing)>>

ExpectedAcceptedUndated == <<>>

ExpectedAdverseDated ==
    <<DatedEntry(EksSource, Date(2031, 95), EksStandardKind,
                 EksTarget, Nothing, Nothing)>>

ExpectedAdverseUndated ==
    <<[source |-> EksSource, kind |-> EksExtendedKind,
       cause |-> "UnknownDate", target |-> EksTarget],
      [source |-> LifecycleMissingSource, kind |-> UnknownLifecycleKind,
       cause |-> "UnknownDate", target |-> UnknownTarget],
      [source |-> UndatedRetirementSource, kind |-> RetirementKind,
       cause |-> "UnknownDate", target |-> RetirementTarget]>>

ExpectedAdverseRejected ==
    <<[source |-> 0, kind |-> UnknownLifecycleKind,
       cause |-> "MissingSourceId", target |-> UnknownTarget]>>

ExpectedDated(index) ==
    IF index <= RepeatLimit THEN ExpectedAcceptedDated ELSE ExpectedAdverseDated
ExpectedUndated(index) ==
    IF index <= RepeatLimit THEN ExpectedAcceptedUndated ELSE ExpectedAdverseUndated
ExpectedRejected(index) ==
    IF index <= RepeatLimit THEN <<>> ELSE ExpectedAdverseRejected

ExpectedCompletion(index) ==
    [invocation |-> index,
     case |-> IF index <= RepeatLimit THEN "Accepted" ELSE "Adverse",
     dated |-> ExpectedDated(index), undated |-> ExpectedUndated(index),
     rejected |-> ExpectedRejected(index)]

EntryWellFormed(entry) ==
    /\ entry.date \in Dates
    /\ entry.instant \in Instants
    /\ entry.endInstant \in Instants
    /\ entry.source \in 1..9
    /\ entry.kind \in Kinds
    /\ entry.target \in Targets

UndatedWellFormed(record) ==
    /\ record.source \in 1..9
    /\ record.kind \in Kinds
    /\ record.cause = "UnknownDate"
    /\ record.target \in Targets

RejectedWellFormed(record) ==
    /\ record.source = 0
    /\ record.kind \in Kinds
    /\ record.cause = "MissingSourceId"
    /\ record.target \in Targets

CompletionWellFormed(completion) ==
    /\ completion.invocation \in 1..(RepeatLimit + 1)
    /\ completion.case \in {"Accepted", "Adverse"}
    /\ \A entry \in SeqSet(completion.dated): EntryWellFormed(entry)
    /\ \A record \in SeqSet(completion.undated): UndatedWellFormed(record)
    /\ \A record \in SeqSet(completion.rejected): RejectedWellFormed(record)

VARIABLES callIndex, signalIndex, phase, workDated, workUndated,
          workRejected, publication, history
vars == <<callIndex, signalIndex, phase, workDated, workUndated,
          workRejected, publication, history>>

Init ==
    /\ callIndex = 1
    /\ signalIndex = 0
    /\ phase = "Ready"
    /\ workDated = <<>>
    /\ workUndated = <<>>
    /\ workRejected = <<>>
    /\ publication = Nothing
    /\ history = <<>>

StartCall ==
    /\ phase = "Ready"
    /\ callIndex <= RepeatLimit + 1
    /\ signalIndex' = 0
    /\ phase' = "Processing"
    /\ workDated' = <<>>
    /\ workUndated' = <<>>
    /\ workRejected' = <<>>
    /\ UNCHANGED <<callIndex, publication, history>>

ConsumeSignal ==
    /\ phase = "Processing"
    /\ signalIndex < Len(CallSignals(callIndex))
    /\ LET signal == CallSignals(callIndex)[signalIndex + 1]
       IN /\ workDated' =
              IF IsDated(signal) THEN Append(workDated, EntryOf(signal)) ELSE workDated
          /\ workUndated' =
              IF IsUndated(signal) THEN Append(workUndated, UndatedOf(signal)) ELSE workUndated
          /\ workRejected' =
              IF IsRejected(signal) THEN Append(workRejected, RejectedOf(signal)) ELSE workRejected
    /\ signalIndex' = signalIndex + 1
    /\ UNCHANGED <<callIndex, phase, publication, history>>

FinishCall ==
    /\ phase = "Processing"
    /\ signalIndex = Len(CallSignals(callIndex))
    /\ LET result ==
              [invocation |-> callIndex,
               case |-> IF callIndex <= RepeatLimit THEN "Accepted" ELSE "Adverse",
               dated |-> SortBy(workDated, EntryLess),
               undated |-> SortBy(workUndated, UndatedLess),
               rejected |-> SortBy(workRejected, RejectedLess)]
       IN /\ history' = Append(history, result)
          /\ publication' = Just(result)
    /\ callIndex' = callIndex + 1
    /\ signalIndex' = 0
    /\ phase' = IF callIndex = RepeatLimit + 1 THEN "Done" ELSE "Ready"
    /\ workDated' = <<>>
    /\ workUndated' = <<>>
    /\ workRejected' = <<>>

Drained == phase = "Done" /\ UNCHANGED vars
Next == StartCall \/ ConsumeSignal \/ FinishCall \/ Drained
Spec == Init /\ [][Next]_vars
       /\ WF_vars(StartCall)
       /\ WF_vars(ConsumeSignal)
       /\ WF_vars(FinishCall)

InputsWellFormed ==
    /\ RepeatLimit \in 1..2
    /\ \A signal \in SeqSet(AcceptedSignals): SignalWellFormed(signal)
    /\ \A signal \in SeqSet(AdverseSignals): SignalWellFormed(signal)

TypeOK ==
    /\ InputsWellFormed
    /\ callIndex \in 1..(RepeatLimit + 2)
    /\ signalIndex \in 0..Len(CallSignals(callIndex))
    /\ phase \in {"Ready", "Processing", "Done"}
    /\ \A entry \in SeqSet(workDated): EntryWellFormed(entry)
    /\ \A record \in SeqSet(workUndated): UndatedWellFormed(record)
    /\ \A record \in SeqSet(workRejected): RejectedWellFormed(record)
    /\ IF publication = Nothing
          THEN TRUE
          ELSE /\ publication.tag = "Some"
               /\ CompletionWellFormed(publication.value)
    /\ \A completion \in SeqSet(history): CompletionWellFormed(completion)
    /\ Len(history) <= RepeatLimit + 1

WorkClearedWhenIdle ==
    phase = "Processing"
    \/ /\ workDated = <<>>
       /\ workUndated = <<>>
       /\ workRejected = <<>>
       /\ signalIndex = 0

ConservedWork ==
    phase # "Processing"
    \/ Len(workDated) + Len(workUndated) + Len(workRejected) = signalIndex

PublicationIsLatest ==
    IF publication = Nothing
    THEN Len(history) = 0
    ELSE /\ Len(history) > 0
         /\ publication.value = history[Len(history)]

NoStagedPublication ==
    IF publication = Nothing THEN TRUE
    ELSE publication.value.invocation < callIndex

ResultOf(completion) ==
    [dated |-> completion.dated, undated |-> completion.undated,
     rejected |-> completion.rejected]

NoPartialPublication ==
    /\ \A position \in DOMAIN history:
        /\ history[position].invocation = position
        /\ history[position] = ExpectedCompletion(position)
    /\ IF publication = Nothing
          THEN TRUE
          ELSE publication.value = history[Len(history)]

NoInvalidPublication ==
    /\ \A completion \in SeqSet(history):
        /\ completion.dated = ExpectedDated(completion.invocation)
        /\ \A entry \in SeqSet(completion.dated): entry.source # 0
    /\ IF publication = Nothing
          THEN TRUE
          ELSE /\ publication.value.dated = ExpectedDated(publication.value.invocation)
               /\ \A entry \in SeqSet(publication.value.dated): entry.source # 0

DatedOriginsRetained ==
    \A completion \in SeqSet(history):
        completion.dated = ExpectedDated(completion.invocation)

UndatedOriginsRetained ==
    \A completion \in SeqSet(history):
        completion.undated = ExpectedUndated(completion.invocation)

NoDuplicateDated(completion) ==
    Cardinality(SeqSet(completion.dated)) = Len(completion.dated)

NoDuplicateDatedInHistory ==
    \A completion \in SeqSet(history): NoDuplicateDated(completion)

NoDuplicatePublishedDated ==
    IF publication = Nothing THEN TRUE ELSE NoDuplicateDated(publication.value)

DatedSourcesSorted ==
    \A completion \in SeqSet(history):
        SequenceOrdered(completion.dated, EntryLess)

UndatedSourcesSorted ==
    \A completion \in SeqSet(history):
        SequenceOrdered(completion.undated, UndatedLess)

RejectedSourcesSorted ==
    \A completion \in SeqSet(history):
        SequenceOrdered(completion.rejected, RejectedLess)

VisiblePublicationImmutable ==
    /\ PublicationIsLatest
    /\ NoStagedPublication
    /\ NoDuplicatePublishedDated

PublicationMatchesHistory == PublicationIsLatest

OrderedCompositionPreserved ==
    \A completion \in SeqSet(history):
        completion = ExpectedCompletion(completion.invocation)

AdverseKeepsEksStandardOnly ==
    \A completion \in SeqSet(history):
        completion.case = "Adverse" =>
            /\ completion.dated = ExpectedAdverseDated
            /\ completion.undated = ExpectedAdverseUndated
            /\ completion.rejected = ExpectedAdverseRejected

AdverseRejectsUnknownLifecycle ==
    \A completion \in SeqSet(history):
        completion.case = "Adverse" =>
            completion.rejected = <<[source |-> 0, kind |-> UnknownLifecycleKind,
                                     cause |-> "MissingSourceId", target |-> UnknownTarget]>>

DatedIndices(index) ==
    {position \in 1..Len(CallSignals(index)) : IsDated(CallSignals(index)[position])}
UndatedIndices(index) ==
    {position \in 1..Len(CallSignals(index)) : IsUndated(CallSignals(index)[position])}
RejectedIndices(index) ==
    {position \in 1..Len(CallSignals(index)) : IsRejected(CallSignals(index)[position])}

ConsumedSignalsConserved ==
    /\ ConservedWork
    /\ \A completion \in SeqSet(history):
        /\ Len(completion.dated) = Cardinality(DatedIndices(completion.invocation))
        /\ Len(completion.undated) = Cardinality(UndatedIndices(completion.invocation))
        /\ Len(completion.rejected) = Cardinality(RejectedIndices(completion.invocation))

NoStaleResult ==
    \A position \in 2..Len(history):
        history[position].case # history[position - 1].case =>
            ResultOf(history[position]) # ResultOf(history[position - 1])

AcceptedCompletionCount ==
    Cardinality({position \in DOMAIN history : history[position].case = "Accepted"})

AcceptedPrefixComplete ==
    /\ Len(history) >= RepeatLimit
    /\ \A position \in 1..RepeatLimit:
        history[position] = ExpectedCompletion(position)

AcceptedRepeatsIdentical ==
    \A left, right \in DOMAIN history:
        /\ history[left].case = "Accepted"
        /\ history[right].case = "Accepted"
        => ResultOf(history[left]) = ResultOf(history[right])

AdverseReplacesAccepted ==
    /\ Len(history) = RepeatLimit + 1
    /\ history[Len(history)].case = "Adverse"
    /\ AcceptedCompletionCount = RepeatLimit
    /\ \A position \in 1..RepeatLimit:
        history[position] = ExpectedCompletion(position)
    /\ AcceptedRepeatsIdentical
    /\ ResultOf(history[Len(history)]) # ResultOf(history[1])

SameDateDistinctOrigins(entries) ==
    \E left, right \in DOMAIN entries:
        /\ left < right
        /\ entries[left].date = entries[right].date
        /\ entries[left].source # entries[right].source

SameOriginDistinctTargets(entries) ==
    \E left, right \in DOMAIN entries:
        /\ left < right
        /\ entries[left].date = entries[right].date
        /\ entries[left].source = entries[right].source
        /\ entries[left].kind = entries[right].kind
        /\ entries[left].target # entries[right].target

SameDateIdentityOrder(entries) ==
    \A left, right \in DOMAIN entries:
        left < right /\ entries[left].date = entries[right].date =>
            /\ entries[left].source <= entries[right].source
            /\ (entries[left].source = entries[right].source =>
                /\ entries[left].kind <= entries[right].kind
                /\ (entries[left].kind = entries[right].kind =>
                    entries[left].target <= entries[right].target))

ExtendedSupportUndatedRetained(completion) ==
    /\ \E record \in SeqSet(completion.undated):
        /\ record.source = EksSource
        /\ record.kind = EksExtendedKind
        /\ record.cause = "UnknownDate"
        /\ record.target = EksTarget
    /\ \A entry \in SeqSet(completion.dated):
        ~(entry.source = EksSource /\ entry.kind = EksExtendedKind)

ExtendedSupportDatedRetained(completion) ==
    \E entry \in SeqSet(completion.dated):
        /\ entry.source = EksSource
        /\ entry.kind = EksExtendedKind
        /\ entry.date = Date(2031, 278)
        /\ entry.target = EksTarget

EdgeWitness(completion) ==
    /\ completion = ExpectedCompletion(1)
    /\ SameDateDistinctOrigins(completion.dated)
    /\ SameOriginDistinctTargets(completion.dated)
    /\ SameDateIdentityOrder(completion.dated)
    /\ ExtendedSupportDatedRetained(completion)

HappyWitnessReached ==
    /\ publication # Nothing
    /\ publication.value = ExpectedCompletion(RepeatLimit)
    /\ phase = "Ready"
    /\ callIndex = RepeatLimit + 1
    /\ Len(history) = RepeatLimit
    /\ AcceptedPrefixComplete
    /\ AcceptedRepeatsIdentical

NotReachedHappy == ~HappyWitnessReached

FailureWitnessReached ==
    /\ publication # Nothing
    /\ publication.value = ExpectedCompletion(RepeatLimit + 1)
    /\ phase = "Done"
    /\ Len(history) = RepeatLimit + 1
    /\ AcceptedPrefixComplete
    /\ AcceptedCompletionCount = RepeatLimit
    /\ AcceptedRepeatsIdentical
    /\ ResultOf(publication.value) # ResultOf(history[RepeatLimit])
    /\ publication.value.dated = ExpectedAdverseDated
    /\ publication.value.undated = ExpectedAdverseUndated
    /\ publication.value.rejected = ExpectedAdverseRejected
    /\ ExtendedSupportUndatedRetained(publication.value)
    /\ AdverseKeepsEksStandardOnly
    /\ AdverseRejectsUnknownLifecycle
    /\ AdverseReplacesAccepted

NotReachedFailure == ~FailureWitnessReached

NotReachedEdge ==
    IF publication = Nothing THEN TRUE ELSE ~EdgeWitness(publication.value)

Liveness == <> (phase = "Done")

====
