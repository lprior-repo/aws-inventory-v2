---- MODULE AssessmentAib13 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "empty"}
ASSUME Scenario \in Scenarios

Categories == {"Usage", "Credit", "Refund", "Tax", "Fee", "Discount", "Commitment", "Unclassified"}
Accounts == {"A", "B", "UnallocatedAccount"}
Payers == {"P", "Q"}
Services == {"EC2", "S3", "Lambda"}
Regions == {"us-east-1", "eu-west-1", "us-west-2"}
Currencies == {"USD", "EUR"}
Periods == {"2026-01", "2026-02"}
MaxAmount == 100
SourceIdentities == <<"cur-01", "cur-02", "cur-03", "cur-04", "cur-05", "cur-06",
    "overflow-01", "overflow-02", "overflow-03", "missing-01", "edge-01", "edge-02", "recover-01">>
SourceIdentitySet == {SourceIdentities[i] : i \in 1..Len(SourceIdentities)}

RECURSIVE SumSeq(_)
SumSeq(sequence) == IF Len(sequence) = 0 THEN 0 ELSE sequence[1] + SumSeq(Tail(sequence))

Line(account, category, amount, currency, period, payer, service, region, source_id) ==
    [account |-> account, category |-> category, amount |-> amount,
     currency |-> currency, period |-> period, payer |-> payer,
     service |-> service, region |-> region, source_id |-> source_id]

HappyLines == <<
    Line("A", "Usage", 10, "USD", "2026-01", "P", "EC2", "us-east-1", "cur-01"),
    Line("A", "Credit", -2, "USD", "2026-01", "P", "EC2", "us-east-1", "cur-02"),
    Line("B", "Tax", 3, "USD", "2026-01", "P", "EC2", "us-east-1", "cur-03"),
    Line("A", "Refund", -1, "USD", "2026-02", "P", "EC2", "us-east-1", "cur-04"),
    Line("B", "Usage", 4, "EUR", "2026-01", "P", "S3", "eu-west-1", "cur-05"),
    Line("A", "Usage", 2, "USD", "2026-01", "Q", "Lambda", "us-west-2", "cur-06")>>
FailureLines == <<
    Line("A", "Usage", MaxAmount, "USD", "2026-01", "P", "EC2", "us-east-1", "overflow-01"),
    Line("A", "Usage", 1, "USD", "2026-01", "P", "EC2", "us-east-1", "overflow-02"),
    Line("B", "Credit", -2, "USD", "2026-01", "P", "EC2", "us-east-1", "overflow-03")>>
EdgeLines == <<
    Line("UnallocatedAccount", "Unclassified", 4, "USD", "2026-01", "P", "EC2", "us-east-1", "missing-01"),
    Line("A", "Usage", 7, "USD", "2026-01", "P", "EC2", "us-east-1", "edge-01"),
    Line("B", "Credit", -2, "USD", "2026-01", "P", "EC2", "us-east-1", "edge-02"),
    Line("A", "Usage", 1, "USD", "2026-01", "P", "EC2", "us-east-1", "edge-01")>>
RecoveryLines == <<Line("A", "Usage", 1, "USD", "2026-01", "P", "EC2", "us-east-1", "recover-01")>>
EmptyLines == <<>>
Lines == CASE Scenario = "happy" -> HappyLines
           [] Scenario = "failure" -> FailureLines
           [] Scenario = "empty" -> EmptyLines
           [] OTHER -> EdgeLines

AccountKey(line) == <<line.period, line.payer, line.service, line.region, line.currency, line.account>>
BucketKey(line) == <<line.period, line.payer, line.service, line.region, line.currency, line.account, line.category>>
ScopeKey(line) == <<line.period, line.payer, line.service, line.region, line.currency>>
AccountKeys(sequence) == {AccountKey(sequence[i]) : i \in 1..Len(sequence)}
BucketKeys(sequence) == {BucketKey(sequence[i]) : i \in 1..Len(sequence)}
ScopeKeys(sequence) == {ScopeKey(sequence[i]) : i \in 1..Len(sequence)}
FirstBucket(sequence, i) ==
    \A j \in 1..(i - 1) : BucketKey(sequence[j]) # BucketKey(sequence[i])
FirstBucketInScope(sequence, i, scope) == FirstBucket(sequence, i) /\ ScopeKey(sequence[i]) = scope
FirstBucketInAccount(sequence, i, account) == FirstBucket(sequence, i) /\ AccountKey(sequence[i]) = account
FirstAccountInScope(sequence, i, scope) ==
    /\ ScopeKey(sequence[i]) = scope
    /\ \A j \in 1..(i - 1) :
        ScopeKey(sequence[j]) # scope \/ AccountKey(sequence[j]) # AccountKey(sequence[i])
SourceIDCount(sequence, key, source_id) == Cardinality({i \in 1..Len(sequence) :
    BucketKey(sequence[i]) = key /\ sequence[i].source_id = source_id})
SourceIDs(sequence, key) ==
    [source_id \in SourceIdentitySet |-> SourceIDCount(sequence, key, source_id)]
ProvenanceTotal(sequence, key) ==
    SumSeq([i \in 1..Len(SourceIdentities) |-> SourceIDCount(sequence, key, SourceIdentities[i])])
ProvenanceMap(sequence) == [key \in BucketKeys(sequence) |-> SourceIDs(sequence, key)]
BucketCount(sequence, key) == Cardinality({i \in 1..Len(sequence) : BucketKey(sequence[i]) = key})
BucketCountMap(sequence) == [key \in BucketKeys(sequence) |-> BucketCount(sequence, key)]
BucketTotal(sequence, key) == SumSeq([i \in 1..Len(sequence) |->
    IF BucketKey(sequence[i]) = key THEN sequence[i].amount ELSE 0])
AccountTotal(sequence, key) == SumSeq([i \in 1..Len(sequence) |->
    IF AccountKey(sequence[i]) = key THEN sequence[i].amount ELSE 0])
ScopeTotal(sequence, key) == SumSeq([i \in 1..Len(sequence) |->
    IF ScopeKey(sequence[i]) = key THEN sequence[i].amount ELSE 0])
AttributedTotal(sequence, key) == SumSeq([i \in 1..Len(sequence) |->
    IF ScopeKey(sequence[i]) = key /\ sequence[i].account # "UnallocatedAccount"
    THEN sequence[i].amount ELSE 0])
UnallocatedTotal(sequence, key) == SumSeq([i \in 1..Len(sequence) |->
    IF ScopeKey(sequence[i]) = key /\ sequence[i].account = "UnallocatedAccount"
    THEN sequence[i].amount ELSE 0])
AttributedCount(sequence, key) == Cardinality({i \in 1..Len(sequence) :
    ScopeKey(sequence[i]) = key /\ sequence[i].account # "UnallocatedAccount"})
UnallocatedCount(sequence, key) == Cardinality({i \in 1..Len(sequence) :
    ScopeKey(sequence[i]) = key /\ sequence[i].account = "UnallocatedAccount"})
BucketMap(sequence) == [key \in BucketKeys(sequence) |-> BucketTotal(sequence, key)]
AccountMap(sequence) == [key \in AccountKeys(sequence) |-> AccountTotal(sequence, key)]
ScopeMap(sequence) == [key \in ScopeKeys(sequence) |-> ScopeTotal(sequence, key)]
Fits(sequence) ==
    /\ \A key \in BucketKeys(sequence) : ((-MaxAmount) <= BucketTotal(sequence, key)) /\ ((BucketTotal(sequence, key)) <= MaxAmount)
    /\ \A key \in AccountKeys(sequence) : ((-MaxAmount) <= AccountTotal(sequence, key)) /\ ((AccountTotal(sequence, key)) <= MaxAmount)
    /\ \A key \in ScopeKeys(sequence) :
        /\ (-MaxAmount) <= ScopeTotal(sequence, key)
        /\ ScopeTotal(sequence, key) <= MaxAmount
        /\ (-MaxAmount) <= AttributedTotal(sequence, key)
        /\ AttributedTotal(sequence, key) <= MaxAmount
        /\ (-MaxAmount) <= UnallocatedTotal(sequence, key)
        /\ UnallocatedTotal(sequence, key) <= MaxAmount
PartitionCancellationLines(endpoint, offset) == <<
    Line("A", "Usage", endpoint, "USD", "2026-01", "P", "EC2", "us-east-1", "overflow-01"),
    Line("B", "Usage", offset, "USD", "2026-01", "P", "EC2", "us-east-1", "overflow-02"),
    Line("UnallocatedAccount", "Credit", -offset, "USD", "2026-01", "P", "EC2", "us-east-1", "overflow-03")>>
AttributionPartitionOverflowRejected ==
    \A sign \in {-1, 1} :
        LET lines == PartitionCancellationLines(sign * MaxAmount, sign)
        IN /\ ~Fits(lines)
           /\ Fits(<<lines[1], lines[3]>>)

Computation(sequence) ==
    [status |-> IF Fits(sequence) THEN "Success" ELSE "Overflow",
     bucket_totals |-> BucketMap(sequence),
     source_ids |-> ProvenanceMap(sequence),
     line_counts |-> BucketCountMap(sequence),
     account_totals |-> AccountMap(sequence),
     scope_totals |-> ScopeMap(sequence),
     attributed_totals |-> [key \in ScopeKeys(sequence) |-> AttributedTotal(sequence, key)],
     unallocated_totals |-> [key \in ScopeKeys(sequence) |-> UnallocatedTotal(sequence, key)],
     attributed_line_counts |-> [key \in ScopeKeys(sequence) |-> AttributedCount(sequence, key)],
     unallocated_line_counts |-> [key \in ScopeKeys(sequence) |-> UnallocatedCount(sequence, key)],
     line_count |-> Len(sequence)]

TypeOK ==
    /\ Len(Lines) <= 8
    /\ Len(Lines) >= 0
    /\ Lines \in Seq([account : Accounts, category : Categories, amount : -MaxAmount..MaxAmount,
                       currency : Currencies, period : Periods, payer : Payers,
                       service : Services, region : Regions, source_id : SourceIdentitySet])
    /\ RecoveryLines \in Seq([account : Accounts, category : Categories, amount : -MaxAmount..MaxAmount,
                               currency : Currencies, period : Periods, payer : Payers,
                               service : Services, region : Regions, source_id : SourceIdentitySet])
    /\ Len(RecoveryLines) <= 8

ProvenanceReconcilesFor(sequence) ==
    \A key \in BucketKeys(sequence) :
        BucketCount(sequence, key) = ProvenanceTotal(sequence, key)
ProvenanceReconciles == ProvenanceReconcilesFor(Lines)

ScopeAttributionReconcilesFor(sequence) ==
    \A scope \in ScopeKeys(sequence) :
        /\ ScopeTotal(sequence, scope) = AttributedTotal(sequence, scope) + UnallocatedTotal(sequence, scope)
        /\ Cardinality({i \in 1..Len(sequence) : ScopeKey(sequence[i]) = scope}) =
            AttributedCount(sequence, scope) + UnallocatedCount(sequence, scope)
ScopeAttributionReconciles == ScopeAttributionReconcilesFor(Lines)

AccountAndCategoryTotalsReconcileFor(sequence) ==
    \A account \in AccountKeys(sequence) :
        AccountTotal(sequence, account) =
            SumSeq([i \in 1..Len(sequence) |->
                IF FirstBucketInAccount(sequence, i, account)
                THEN BucketTotal(sequence, BucketKey(sequence[i])) ELSE 0])
AccountAndCategoryTotalsReconcile == AccountAndCategoryTotalsReconcileFor(Lines)

AccountAndBucketsReconcileFor(sequence) ==
    \A scope \in ScopeKeys(sequence) :
        ScopeTotal(sequence, scope) =
            SumSeq([i \in 1..Len(sequence) |->
                IF FirstAccountInScope(sequence, i, scope)
                THEN AccountTotal(sequence, AccountKey(sequence[i])) ELSE 0])
AccountAndBucketsReconcile == AccountAndBucketsReconcileFor(Lines)

SourceAndBucketsReconcileFor(sequence) ==
    \A scope \in ScopeKeys(sequence) :
        ScopeTotal(sequence, scope) =
            SumSeq([i \in 1..Len(sequence) |->
                IF FirstBucketInScope(sequence, i, scope)
                THEN BucketTotal(sequence, BucketKey(sequence[i])) ELSE 0])
SourceAndBucketsReconcile == SourceAndBucketsReconcileFor(Lines)

OrderIndependent ==
    LET reversed == [i \in 1..Len(Lines) |-> Lines[Len(Lines) + 1 - i]]
        rotated == [i \in 1..Len(Lines) |-> Lines[(i % Len(Lines)) + 1]]
    IN /\ Computation(reversed) = Computation(Lines)
       /\ Computation(rotated) = Computation(Lines)

HappyWitness ==
    /\ Scenario = "happy"
    /\ Computation(Lines).status = "Success"
    /\ Computation(Lines).bucket_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>] = 10
    /\ Computation(Lines).bucket_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Credit">>] = -2
    /\ Computation(Lines).bucket_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "B", "Tax">>] = 3
    /\ Computation(Lines).source_ids[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>]["cur-01"] = 1
    /\ Computation(Lines).account_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A">>] = 8
    /\ Computation(Lines).account_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "B">>] = 3
    /\ Computation(Lines).source_ids[<<"2026-01", "P", "EC2", "us-east-1", "USD", "B", "Tax">>]["cur-03"] = 1
    /\ Computation(Lines).scope_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD">>] = 11
    /\ Computation(Lines).account_totals[<<"2026-01", "Q", "Lambda", "us-west-2", "USD", "A">>] = 2
    /\ Computation(Lines).scope_totals[<<"2026-01", "Q", "Lambda", "us-west-2", "USD">>] = 2
    /\ Computation(Lines).source_ids[<<"2026-01", "Q", "Lambda", "us-west-2", "USD", "A", "Usage">>]["cur-06"] = 1
    /\ ProvenanceReconciles
    /\ ScopeAttributionReconciles
    /\ Computation(Lines).line_count = 6
    /\ SourceAndBucketsReconcile
    /\ AccountAndCategoryTotalsReconcile
    /\ AccountAndBucketsReconcile
    /\ OrderIndependent

EmptyWitness ==
    /\ Scenario = "empty"
    /\ Computation(Lines).status = "Success"
    /\ Computation(Lines).line_count = 0
    /\ Computation(Lines).bucket_totals = [key \in {} |-> 0]
    /\ Computation(Lines).account_totals = [key \in {} |-> 0]
    /\ Computation(Lines).scope_totals = [key \in {} |-> 0]
    /\ Computation(Lines).line_counts = [key \in {} |-> 0]
    /\ Computation(Lines).source_ids = [key \in {} |-> [source_id \in SourceIdentitySet |-> 0]]
    /\ Computation(Lines).attributed_totals = [key \in {} |-> 0]
    /\ Computation(Lines).unallocated_totals = [key \in {} |-> 0]
    /\ Computation(Lines).attributed_line_counts = [key \in {} |-> 0]
    /\ Computation(Lines).unallocated_line_counts = [key \in {} |-> 0]
    /\ Len(EmptyLines) = 0

FailureWitness ==
    /\ Scenario = "failure"
    /\ Computation(Lines).status = "Overflow"
    /\ ProvenanceReconciles
    /\ Computation(Lines).source_ids[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>]["overflow-01"] = 1
    /\ Computation(Lines).source_ids[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>]["overflow-02"] = 1
    /\ Computation(Lines).source_ids[<<"2026-01", "P", "EC2", "us-east-1", "USD", "B", "Credit">>]["overflow-03"] = 1
    /\ Computation(Lines).bucket_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>] = MaxAmount + 1
    /\ Computation(Lines).bucket_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "B", "Credit">>] = -2
    /\ Computation(Lines).account_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "B">>] = -2
    /\ Computation(Lines).scope_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD">>] = MaxAmount - 1
    /\ Computation(Lines).attributed_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD">>] = MaxAmount - 1
    /\ Computation(RecoveryLines).status = "Success"
    /\ Computation(RecoveryLines).source_ids[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>]["recover-01"] = 1
    /\ Computation(RecoveryLines).line_counts[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>] = 1
    /\ ProvenanceReconcilesFor(RecoveryLines)
    /\ ScopeAttributionReconcilesFor(RecoveryLines)
    /\ Computation(RecoveryLines).account_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A">>] = 1

EdgeWitness ==
    /\ Scenario = "edge"
    /\ Computation(Lines).status = "Success"
    /\ Computation(Lines).bucket_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "UnallocatedAccount", "Unclassified">>] = 4
    /\ Computation(Lines).source_ids[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>]["edge-01"] = 2
    /\ Computation(Lines).line_counts[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A", "Usage">>] = 2
    /\ Computation(Lines).source_ids[<<"2026-01", "P", "EC2", "us-east-1", "USD", "UnallocatedAccount", "Unclassified">>]["missing-01"] = 1
    /\ ProvenanceReconciles
    /\ ScopeAttributionReconciles
    /\ SourceAndBucketsReconcile
    /\ AccountAndCategoryTotalsReconcile
    /\ AccountAndBucketsReconcile
    /\ OrderIndependent
    /\ Computation(Lines).account_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "UnallocatedAccount">>] = 4
    /\ Computation(Lines).scope_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD">>] = 10
    /\ Computation(Lines).attributed_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD">>] = 6
    /\ Computation(Lines).unallocated_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD">>] = 4
    /\ Computation(Lines).attributed_line_counts[<<"2026-01", "P", "EC2", "us-east-1", "USD">>] = 3
    /\ Computation(Lines).unallocated_line_counts[<<"2026-01", "P", "EC2", "us-east-1", "USD">>] = 1
    /\ Computation(Lines).account_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "A">>] = 8
    /\ Computation(Lines).account_totals[<<"2026-01", "P", "EC2", "us-east-1", "USD", "B">>] = -2
    /\ Computation(Lines).line_count = 4
    /\ SourceAndBucketsReconcile
    /\ AccountAndCategoryTotalsReconcile
    /\ AccountAndBucketsReconcile
    /\ OrderIndependent

VARIABLES phase, results, published
vars == <<phase, results, published>>

Init == /\ phase = 0 /\ results = <<>> /\ published = <<>>
Advance ==
    /\ phase < IF Scenario = "failure" THEN 2 ELSE 1
    /\ IF phase = 0
          THEN LET result == Computation(Lines)
               IN /\ results' = Append(results, result)
                  /\ published' = IF result.status = "Success" THEN Append(published, result) ELSE published
          ELSE LET result == Computation(RecoveryLines)
               IN /\ results' = Append(results, result)
                  /\ published' = Append(published, result)
    /\ phase' = phase + 1
Terminal == /\ phase = (IF Scenario = "failure" THEN 2 ELSE 1)
           /\ UNCHANGED vars
Next == Advance \/ Terminal
Spec == Init /\ [][Next]_vars

PublishedOnlySuccess == published = SelectSeq(results, LAMBDA result: result.status = "Success")
AttemptLines(attempt) == IF Scenario = "failure" /\ attempt = 2 THEN RecoveryLines ELSE Lines
ResultMatchesAttempt(result, attempt) == result = Computation(AttemptLines(attempt))
ResultsMatchAttempts ==
    /\ Len(results) = phase
    /\ \A attempt \in 1..Len(results) : ResultMatchesAttempt(results[attempt], attempt)
ResultHistoryConserves ==
    /\ ResultsMatchAttempts
    /\ \A attempt \in 1..Len(results) :
        LET input == AttemptLines(attempt)
            result == results[attempt]
        IN /\ result.line_count = Len(input)
           /\ result.bucket_totals = BucketMap(input)
           /\ result.source_ids = ProvenanceMap(input)
           /\ result.line_counts = BucketCountMap(input)
           /\ result.account_totals = AccountMap(input)
           /\ result.scope_totals = ScopeMap(input)
           /\ result.attributed_totals =
                [key \in ScopeKeys(input) |-> AttributedTotal(input, key)]
           /\ result.unallocated_totals =
                [key \in ScopeKeys(input) |-> UnallocatedTotal(input, key)]
           /\ result.attributed_line_counts =
                [key \in ScopeKeys(input) |-> AttributedCount(input, key)]
           /\ result.unallocated_line_counts =
                [key \in ScopeKeys(input) |-> UnallocatedCount(input, key)]
           /\ ProvenanceReconcilesFor(input)
           /\ ScopeAttributionReconcilesFor(input)
           /\ SourceAndBucketsReconcileFor(input)
           /\ AccountAndCategoryTotalsReconcileFor(input)
           /\ AccountAndBucketsReconcileFor(input)
NoStaleOutput ==
    /\ PublishedOnlySuccess
    /\ (phase = 0 => published = <<>>)
    /\ (Scenario = "failure" /\ phase = 1 => published = <<>>)
    /\ (Scenario = "failure" /\ phase = 2 => published = <<Computation(RecoveryLines)>>)
HappyReached == Scenario = "happy" /\ phase = 1 /\ HappyWitness /\ results[1] = Computation(Lines)
EmptyReached == Scenario = "empty" /\ phase = 1 /\ EmptyWitness /\ results[1] = Computation(Lines)
FailureReached == Scenario = "failure" /\ phase = 2 /\ FailureWitness
    /\ results = <<Computation(Lines), Computation(RecoveryLines)>>
    /\ results[1].status = "Overflow" /\ results[2].status = "Success"
    /\ published = <<results[2]>>
EdgeReached == Scenario = "edge" /\ phase = 1 /\ EdgeWitness /\ results[1] = Computation(Lines)
NotReachedHappy == ~HappyReached
NotReachedFailure == ~FailureReached
NotReachedEdge == ~EdgeReached
NotReachedEmpty == ~EmptyReached
====
