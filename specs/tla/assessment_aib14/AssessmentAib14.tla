---- MODULE AssessmentAib14 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
VARIABLES phase, published, results
Regions == {"us-east-1", "eu-west-1", "global", "", "unallocated", "invalid-region"}
Periods == {"2026-01", "2026-02"}
Currencies == {"USD", "EUR"}
Amounts == {-100, -2, -1, 0, 1, 3, 4, 7, 10, 100}
MaxLines == 8
ModelAggregateBound == 100

Line(region, period, currency, amount) ==
    [region |-> region, period |-> period, currency |-> currency, amount |-> amount]
RegionBucket(region) ==
    IF region = "global" THEN "global"
    ELSE IF region = "" THEN "unknown"
    ELSE IF region \in {"us-east-1", "eu-west-1"} THEN region
    ELSE "unallocated"
HappyLines == <<Line("us-east-1", "2026-01", "USD", 10),
                Line("eu-west-1", "2026-01", "USD", -2)>>
RepresentativeOverflowLines == <<Line("us-east-1", "2026-01", "USD", ModelAggregateBound),
                                 Line("us-east-1", "2026-01", "USD", 1)>>
EdgeLines == <<Line("global", "2026-01", "USD", 4),
               Line("", "2026-01", "USD", 3),
               Line("us-east-1", "2026-01", "USD", -2),
               Line("unallocated", "2026-01", "USD", -1),
               Line("invalid-region", "2026-01", "USD", -1),
               Line("eu-west-1", "2026-01", "EUR", 7)>>
RecoveryLines == <<Line("us-east-1", "2026-01", "USD", 1)>>
Inputs == CASE Scenario = "happy" -> HappyLines
             [] Scenario = "failure" -> RepresentativeOverflowLines
             [] OTHER -> EdgeLines
InputLines == IF Scenario = "failure" THEN RepresentativeOverflowLines ELSE Inputs

Key(line) == <<line.period, line.currency, RegionBucket(line.region)>>
Keys(sequence) == {Key(sequence[i]) : i \in DOMAIN sequence}
RECURSIVE SumSeq(_)
SumSeq(sequence) == IF Len(sequence) = 0 THEN 0 ELSE sequence[1] + SumSeq(Tail(sequence))
Bucket(sequence, key) == SumSeq([i \in DOMAIN sequence |->
    IF Key(sequence[i]) = key THEN sequence[i].amount ELSE 0])
ScopeKey(line) == <<line.period, line.currency>>
ScopeKeys(sequence) == {ScopeKey(sequence[i]) : i \in DOMAIN sequence}
Scope(sequence, key) == SumSeq([i \in DOMAIN sequence |->
    IF ScopeKey(sequence[i]) = key THEN sequence[i].amount ELSE 0])
GlobalTotal(sequence, scope) == SumSeq([i \in DOMAIN sequence |->
    IF ScopeKey(sequence[i]) = scope /\ RegionBucket(sequence[i].region) = "global"
        THEN sequence[i].amount ELSE 0])
UnknownTotal(sequence, scope) == SumSeq([i \in DOMAIN sequence |->
    IF ScopeKey(sequence[i]) = scope /\ RegionBucket(sequence[i].region) = "unknown"
        THEN sequence[i].amount ELSE 0])
UnallocatedTotal(sequence, scope) == SumSeq([i \in DOMAIN sequence |->
    IF ScopeKey(sequence[i]) = scope /\ RegionBucket(sequence[i].region) = "unallocated"
        THEN sequence[i].amount ELSE 0])
RegionalTotal(sequence, scope) == SumSeq([i \in DOMAIN sequence |->
    IF ScopeKey(sequence[i]) = scope /\ sequence[i].region \in {"us-east-1", "eu-west-1"}
        THEN sequence[i].amount ELSE 0])
ScopePartition(sequence, scope) ==
    GlobalTotal(sequence, scope) + UnknownTotal(sequence, scope)
    + RegionalTotal(sequence, scope) + UnallocatedTotal(sequence, scope)
GrossBucketCharges(sequence, key) == SumSeq([i \in DOMAIN sequence |->
    IF Key(sequence[i]) = key /\ sequence[i].amount > 0 THEN sequence[i].amount ELSE 0])
GrossBucketCredits(sequence, key) == SumSeq([i \in DOMAIN sequence |->
    IF Key(sequence[i]) = key /\ sequence[i].amount < 0 THEN sequence[i].amount ELSE 0])
GrossScopeCharges(sequence, key) == SumSeq([i \in DOMAIN sequence |->
    IF ScopeKey(sequence[i]) = key /\ sequence[i].amount > 0 THEN sequence[i].amount ELSE 0])
GrossScopeCredits(sequence, key) == SumSeq([i \in DOMAIN sequence |->
    IF ScopeKey(sequence[i]) = key /\ sequence[i].amount < 0 THEN sequence[i].amount ELSE 0])
Fits(sequence) ==
    /\ \A key \in Keys(sequence) :
        /\ -ModelAggregateBound <= Bucket(sequence, key)
        /\ Bucket(sequence, key) <= ModelAggregateBound
        /\ GrossBucketCharges(sequence, key) <= ModelAggregateBound
        /\ -ModelAggregateBound <= GrossBucketCredits(sequence, key)
    /\ \A scope \in ScopeKeys(sequence) :
        /\ -ModelAggregateBound <= Scope(sequence, scope)
        /\ Scope(sequence, scope) <= ModelAggregateBound
        /\ GrossScopeCharges(sequence, scope) <= ModelAggregateBound
        /\ -ModelAggregateBound <= GrossScopeCredits(sequence, scope)
        /\ -ModelAggregateBound <= ScopePartition(sequence, scope)
        /\ ScopePartition(sequence, scope) <= ModelAggregateBound
GrossCancellationLines(amount, offset, region) ==
    <<Line("us-east-1", "2026-01", "USD", amount),
      Line(region, "2026-01", "USD", offset),
      Line(region, "2026-01", "USD", -offset)>>
GrossCancellationRejected ==
    /\ \A region \in {"us-east-1", "eu-west-1"} :
        /\ ~Fits(GrossCancellationLines(ModelAggregateBound, 1, region))
        /\ ~Fits(GrossCancellationLines(-ModelAggregateBound, -1, region))
        /\ Fits(<<Line("us-east-1", "2026-01", "USD", ModelAggregateBound),
                  Line(region, "2026-01", "USD", -1)>>)
        /\ Fits(<<Line("us-east-1", "2026-01", "USD", -ModelAggregateBound),
                  Line(region, "2026-01", "USD", 1)>>)
RepresentativeCheckedAddOverflow(sequence) ==
    \E key \in Keys(sequence) :
        Bucket(sequence, key) > ModelAggregateBound
        \/ Bucket(sequence, key) < -ModelAggregateBound
ValidLine(line) ==
    /\ line.region \in Regions
    /\ line.period \in Periods
    /\ line.currency \in Currencies
    /\ line.amount \in Amounts
ValidInput(sequence) ==
    /\ Len(sequence) <= MaxLines
    /\ \A index \in DOMAIN sequence : ValidLine(sequence[index])

Computation(sequence) ==
    [status |-> IF Fits(sequence) THEN "Provisional" ELSE "RepresentativeOverflow",
     buckets |-> [key \in Keys(sequence) |-> Bucket(sequence, key)],
     scopes |-> [scope \in ScopeKeys(sequence) |->
         [source |-> Scope(sequence, scope),
          regional |-> RegionalTotal(sequence, scope),
          global |-> GlobalTotal(sequence, scope),
          unknown |-> UnknownTotal(sequence, scope),
          unallocated |-> UnallocatedTotal(sequence, scope)]],
     lines |-> Len(sequence)]

HappyWitness ==
    /\ Scenario = "happy"
    /\ Computation(InputLines).status = "Provisional"
    /\ Len(published) = 1
    /\ published[1] = Computation(InputLines)
    /\ Computation(InputLines).buckets[<<"2026-01", "USD", "us-east-1">>] = 10
    /\ Computation(InputLines).buckets[<<"2026-01", "USD", "eu-west-1">>] = -2
    /\ Scope(InputLines, <<"2026-01", "USD">>) = 8
    /\ Computation(InputLines).lines = 2

FailureWitness ==
    /\ Scenario = "failure"
    /\ RepresentativeCheckedAddOverflow(InputLines)
    /\ Bucket(InputLines, <<"2026-01", "USD", "us-east-1">>) = ModelAggregateBound + 1
    /\ Computation(InputLines).status = "RepresentativeOverflow"
    /\ Computation(RecoveryLines).status = "Provisional"
    /\ Len(published) = 1
    /\ published[1] = Computation(RecoveryLines)
    /\ Computation(RecoveryLines).buckets[<<"2026-01", "USD", "us-east-1">>] = 1
    /\ Computation(RecoveryLines).buckets[<<"2026-01", "USD", "us-east-1">>]
        = Bucket(RecoveryLines, <<"2026-01", "USD", "us-east-1">>)

EdgeWitness ==
    /\ Scenario = "edge"
    /\ Computation(InputLines).status = "Provisional"
    /\ Len(published) = 1
    /\ published[1] = Computation(InputLines)
    /\ Computation(InputLines).buckets[<<"2026-01", "USD", "global">>] = 4
    /\ Computation(InputLines).buckets[<<"2026-01", "USD", "unknown">>] = 3
    /\ Computation(InputLines).buckets[<<"2026-01", "USD", "us-east-1">>] = -2
    /\ Computation(InputLines).buckets[<<"2026-01", "USD", "unallocated">>] = -2
    /\ Scope(InputLines, <<"2026-01", "USD">>) = 3
    /\ GlobalTotal(InputLines, <<"2026-01", "USD">>) = 4
    /\ UnknownTotal(InputLines, <<"2026-01", "USD">>) = 3
    /\ RegionalTotal(InputLines, <<"2026-01", "USD">>) = -2
    /\ UnallocatedTotal(InputLines, <<"2026-01", "USD">>) = -2
    /\ Scope(InputLines, <<"2026-01", "USD">>) =
        GlobalTotal(InputLines, <<"2026-01", "USD">>)
        + UnknownTotal(InputLines, <<"2026-01", "USD">>)
        + RegionalTotal(InputLines, <<"2026-01", "USD">>)
        + UnallocatedTotal(InputLines, <<"2026-01", "USD">>)
    /\ Scope(InputLines, <<"2026-01", "EUR">>) = 7
    /\ Computation(InputLines).buckets[<<"2026-01", "EUR", "eu-west-1">>] = 7

vars == <<phase, published, results>>
Init == /\ phase = "ready" /\ published = <<>> /\ results = <<>>
RejectOverflow ==
    /\ phase = "ready" /\ Scenario = "failure"
    /\ phase' = "rejected"
    /\ published' = <<>>     /\ results' = <<"RepresentativeOverflow">>
Publish ==
    /\ phase = "ready" /\ Scenario # "failure"
    /\ phase' = "done"
    /\ published' = <<Computation(InputLines)>>
    /\ results' = <<"Provisional">>
Recover ==
    /\ phase = "rejected" /\ Scenario = "failure"
    /\ phase' = "done"
    /\ published' = <<Computation(RecoveryLines)>>
    /\ results' = <<"RepresentativeOverflow", "Provisional">>
Terminal == phase = "done" /\ UNCHANGED vars
Next == RejectOverflow \/ Publish \/ Recover \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "rejected", "done"}
    /\ published = <<>> \/ published = <<Computation(InputLines)>>
        \/ published = <<Computation(RecoveryLines)>>
    /\ results = <<>> \/ results = <<"Provisional">>
        \/ results = <<"RepresentativeOverflow">>
        \/ results = <<"RepresentativeOverflow", "Provisional">>
    /\ (phase = "ready") => (published = <<>> /\ results = <<>>)
    /\ (phase = "rejected") =>
        (Scenario = "failure" /\ published = <<>> /\ results = <<"RepresentativeOverflow">>)
    /\ (phase = "done") => (Len(published) = 1
        /\ IF Scenario = "failure"
            THEN results = <<"RepresentativeOverflow", "Provisional">>
                /\ published[1] = Computation(RecoveryLines)
            ELSE results = <<"Provisional">>
                /\ published[1] = Computation(InputLines))
    /\ ValidInput(InputLines)
    /\ ValidInput(RecoveryLines)

PublishedOnlyProvisional == \A index \in DOMAIN published :
    published[index].status = "Provisional"
Conserved(sequence, output) ==
    /\ \A key \in Keys(sequence) :
        output.buckets[key] = Bucket(sequence, key)
    /\ \A scope \in ScopeKeys(sequence) :
        output.scopes[scope].source = Scope(sequence, scope)
        /\ output.scopes[scope].source =
            SumSeq([i \in DOMAIN sequence |->
                IF ScopeKey(sequence[i]) = scope THEN sequence[i].amount ELSE 0])
        /\ output.scopes[scope].source =
            output.scopes[scope].regional + output.scopes[scope].global
            + output.scopes[scope].unknown + output.scopes[scope].unallocated
        /\ output.scopes[scope].source = ScopePartition(sequence, scope)
PublishedAmountsConserved == \A index \in DOMAIN published :
    Conserved(IF Scenario = "failure" THEN RecoveryLines ELSE InputLines,
              published[index])

HappyReached == Scenario = "happy" /\ phase = "done" /\ HappyWitness
    /\ Len(published) = 1 /\ Len(results) = 1 /\ PublishedOnlyProvisional
    /\ published[1] = Computation(InputLines)
    /\ Conserved(InputLines, published[1])
FailureReached == Scenario = "failure" /\ phase = "done" /\ FailureWitness
    /\ results = <<"RepresentativeOverflow", "Provisional">> /\ Len(published) = 1
    /\ PublishedOnlyProvisional
    /\ published[1] = Computation(RecoveryLines)
    /\ Conserved(RecoveryLines, published[1])
EdgeReached == Scenario = "edge" /\ phase = "done" /\ EdgeWitness
    /\ Len(published) = 1 /\ PublishedOnlyProvisional
    /\ published[1] = Computation(InputLines)
    /\ Conserved(InputLines, published[1])
NotReachedHappy == ~HappyReached
NotReachedFailure == ~FailureReached
NotReachedEdge == ~EdgeReached
====
