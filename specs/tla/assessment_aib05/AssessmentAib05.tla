---- MODULE AssessmentAib05 ----
EXTENDS Integers, Naturals, Sequences, FiniteSets

CONSTANT Mode
ASSUME Mode \in {"all", "happy", "adverse", "boundary", "recovery", "absence", "stale", "stale-exact", "stale-age", "stale-complete", "missing-account"}

Currencies == {"USD", "EUR"}
Events == <<
    [row |-> 11, file |-> 1, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> 11, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 1, candidate |-> "node-a", candidateEvidence |-> {<<"123456789012", "us-east-1", "AWS::EC2::Instance">>}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 12, maximumAge |-> 3],
    [row |-> 12, file |-> 1, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> -3, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 0, candidate |-> "none", candidateEvidence |-> {}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> TRUE, completeEnumerationSources |-> {<<"123456789012", "us-east-1", "ec2", "DescribeInstances", "AWS::EC2::Instance">>}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 13, file |-> 1, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> 5, currency |-> "USD", identityValid |-> FALSE, usageAccountPresent |-> TRUE, candidates |-> 0, candidate |-> "none", candidateEvidence |-> {}, relationshipAmbiguous |-> FALSE, scopeComplete |-> FALSE, referencesComplete |-> FALSE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 8, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 14, file |-> 1, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> 7, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 1, candidate |-> "node-a", candidateEvidence |-> {}, relationshipAmbiguous |-> TRUE, scopeComplete |-> FALSE, referencesComplete |-> FALSE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 15, file |-> 2, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> -4, currency |-> "EUR", identityValid |-> FALSE, usageAccountPresent |-> TRUE, candidates |-> 0, candidate |-> "none", candidateEvidence |-> {}, relationshipAmbiguous |-> FALSE, scopeComplete |-> FALSE, referencesComplete |-> FALSE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 16, file |-> 2, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> 7, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 0, candidate |-> "none", candidateEvidence |-> {}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 17, file |-> 2, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> 2, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 1, candidate |-> "node-a", candidateEvidence |-> {<<"123456789012", "us-east-1", "AWS::EC2::Instance">>}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 18, file |-> 2, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> 3, currency |-> "EUR", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 1, candidate |-> "node-a", candidateEvidence |-> {<<"123456789012", "us-east-1", "AWS::EC2::Instance">>}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 19, file |-> 2, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> -2, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 0, candidate |-> "none", candidateEvidence |-> {}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> TRUE, completeEnumerationSources |-> {
        <<"123456789012", "us-east-1", "ec2", "DescribeInstances", "AWS::EC2::Instance">>,
        <<"123456789012", "us-east-1", "ec2", "DescribeVolumes", "AWS::EC2::Volume">>,
        <<"123456789012", "us-east-1", "ec2", "DescribeImages", "AWS::EC2::Image">>}, usageEnd |-> IF Mode = "stale-exact" THEN 11 ELSE 10, inventoryFinishedAt |-> IF Mode = "stale-exact" THEN 10 ELSE IF Mode = "stale-age" THEN 10 ELSE IF Mode = "stale-complete" THEN 12 ELSE 9, reportAsOf |-> IF Mode = "stale-exact" THEN 10 ELSE 14, maximumAge |-> IF Mode = "stale-age" THEN 3 ELSE IF Mode = "stale-complete" THEN 1 ELSE 20],
    [row |-> 20, file |-> 2, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> 1, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 2, candidate |-> "none", candidateEvidence |-> {}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 21, file |-> 2, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> -2, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 0, candidate |-> "none", candidateEvidence |-> {}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> TRUE, completeEnumerationSources |-> {
        <<"123456789012", "us-east-1", "ec2", "DescribeInstances", "AWS::EC2::Instance">>,
        <<"123456789012", "us-east-1", "ec2", "DescribeVolumes", "AWS::EC2::Volume">>,
        <<"123456789012", "us-east-1", "ec2", "DescribeImages", "AWS::EC2::Image">>}, usageEnd |-> 10, inventoryFinishedAt |-> IF Mode = "absence" THEN 10 ELSE 12, reportAsOf |-> IF Mode = "absence" THEN 10 ELSE IF Mode = "all" THEN 12 ELSE 14, maximumAge |-> 3],
    [row |-> 22, file |-> 2, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> -2, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 0, candidate |-> "none", candidateEvidence |-> {}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> TRUE, completeEnumerationSources |-> {
        <<"123456789012", "us-east-1", "ec2", "DescribeInstances", "AWS::EC2::Instance">>,
        <<"123456789012", "us-east-1", "ec2", "DescribeVolumes", "AWS::EC2::Volume">>,
        <<"123456789012", "us-east-1", "ec2", "DescribeImages", "AWS::EC2::Image">>}, usageEnd |-> 10, inventoryFinishedAt |-> 15, reportAsOf |-> 14, maximumAge |-> 3],
    [row |-> 23, file |-> 3, identityAccount |-> "none", identityRegion |-> "us-east-1", amount |-> -4, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> FALSE, candidates |-> 1, candidate |-> "node-a", candidateEvidence |-> {<<"123456789012", "us-east-1", "AWS::EC2::Instance">>}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 12, maximumAge |-> 3],
    [row |-> 24, file |-> 3, identityAccount |-> "123456789012", identityRegion |-> "us-east-1", amount |-> 5, currency |-> "USD", identityValid |-> TRUE, usageAccountPresent |-> TRUE, candidates |-> 1, candidate |-> "node-a", candidateEvidence |-> {<<"123456789012", "us-east-1", "AWS::EC2::Instance">>}, relationshipAmbiguous |-> FALSE, scopeComplete |-> TRUE, referencesComplete |-> TRUE, candidateAbsent |-> FALSE, completeEnumerationSources |-> {}, usageEnd |-> 10, inventoryFinishedAt |-> 12, reportAsOf |-> 12, maximumAge |-> 3]
>>
InventoryCurrent(event) ==
    /\ event.inventoryFinishedAt >= event.usageEnd
    /\ event.inventoryFinishedAt <= event.reportAsOf
    /\ event.reportAsOf - event.inventoryFinishedAt <= event.maximumAge
RequiredEnumerationSources(event) == {
    <<event.identityAccount, event.identityRegion, "ec2", "DescribeInstances", "AWS::EC2::Instance">>,
    <<event.identityAccount, event.identityRegion, "ec2", "DescribeVolumes", "AWS::EC2::Volume">>,
    <<event.identityAccount, event.identityRegion, "ec2", "DescribeImages", "AWS::EC2::Image">>
}

CandidateHasExactRegionalProvenance(event) ==
    <<event.identityAccount, event.identityRegion, "AWS::EC2::Instance">> \in event.candidateEvidence
ExactRegionalCatalogEnumerationComplete(event) ==
    RequiredEnumerationSources(event) \subseteq event.completeEnumerationSources

ModeEnd == CASE Mode = "missing-account" -> 14
              [] Mode = "all" -> 12
              [] Mode = "happy" -> 1
              [] Mode = "adverse" -> 2
              [] Mode = "boundary" -> 4
              [] Mode = "recovery" -> 7
              [] Mode = "absence" -> 11
              [] Mode = "stale" -> 9
              [] Mode = "stale-exact" -> 9
              [] Mode = "stale-age" -> 9
              [] Mode = "stale-complete" -> 9
              [] OTHER -> Len(Events)

Classify(event) ==
        IF (~event.identityValid \/ ~event.usageAccountPresent) THEN "invalid-identity"
    ELSE IF event.relationshipAmbiguous THEN "ambiguous-relationship"
    ELSE IF event.candidates > 1 THEN "ambiguous-resource"
    ELSE IF event.candidates = 1 THEN
        IF (event.scopeComplete /\ event.referencesComplete
            /\ CandidateHasExactRegionalProvenance(event))
        THEN "matched"
        ELSE "incomplete-neighborhood"
    ELSE IF (event.candidateAbsent /\ ExactRegionalCatalogEnumerationComplete(event)
        /\ event.scopeComplete /\ InventoryCurrent(event))
        THEN "no-resource-match"
        ELSE "incomplete-neighborhood"

Result(event) ==
    [row |-> event.row,
     file |-> event.file,
     identityAccount |-> event.identityAccount,
     identityRegion |-> event.identityRegion,
     amount |-> event.amount,
     currency |-> event.currency,
     status |-> Classify(event),
     resource |-> IF Classify(event) = "matched" THEN event.candidate ELSE "none",
     scopeComplete |-> event.scopeComplete,
     referencesComplete |-> event.referencesComplete,
     candidateAbsent |-> event.candidateAbsent,
     candidateEvidence |-> event.candidateEvidence,
     completeEnumerationSources |-> event.completeEnumerationSources,
     usageEnd |-> event.usageEnd,
     inventoryFinishedAt |-> event.inventoryFinishedAt,
     reportAsOf |-> event.reportAsOf,
     maximumAge |-> event.maximumAge,
     usageAccountPresent |-> event.usageAccountPresent,
     unresolvedReason |-> IF Classify(event) = "matched" THEN "none"
                          ELSE (IF ~event.usageAccountPresent THEN "missing-account"
                                ELSE IF ~event.identityValid THEN "invalid-identity" ELSE "other")]

Add(total, currency, amount) ==
    [c \in Currencies |-> IF c = currency THEN total[c] + amount ELSE total[c]]

VARIABLES position, phase, output, sourceTotals, matchedTotals, unresolvedTotals,
          currentStatus, currentResource, sawHappy, sawAdverse, sawBoundary,
          sawInvalidIdentity, sawRecovery, sawAbsence, sawStaleRejection,
          sawMissingUsageAccount, sawMissingAccountRecovery
vars == <<position, phase, output, sourceTotals, matchedTotals, unresolvedTotals,
          currentStatus, currentResource, sawHappy, sawAdverse, sawBoundary,
          sawInvalidIdentity, sawRecovery, sawAbsence, sawStaleRejection,
          sawMissingUsageAccount, sawMissingAccountRecovery>>

ProcessEvent == Events[position + 1]
ProcessResult == Result(ProcessEvent)

Init ==
    /\ position = 0
    /\ phase = "collecting"
    /\ output = <<>>
    /\ sourceTotals = [c \in Currencies |-> 0]
    /\ matchedTotals = [c \in Currencies |-> 0]
    /\ unresolvedTotals = [c \in Currencies |-> 0]
    /\ currentStatus = "none"
    /\ currentResource = "none"
    /\ sawHappy = FALSE
    /\ sawAdverse = FALSE
    /\ sawBoundary = FALSE
    /\ sawInvalidIdentity = FALSE
    /\ sawRecovery = FALSE
    /\ sawAbsence = FALSE
    /\ sawStaleRejection = FALSE
    /\ sawMissingUsageAccount = FALSE
    /\ sawMissingAccountRecovery = FALSE

ProcessLine ==
    /\ position < ModeEnd
    /\ output' = Append(output, ProcessResult)
    /\ sourceTotals' = Add(sourceTotals, ProcessEvent.currency, ProcessEvent.amount)
    /\ matchedTotals' = IF ProcessResult.status = "matched"
                           THEN Add(matchedTotals, ProcessEvent.currency, ProcessEvent.amount)
                           ELSE matchedTotals
    /\ unresolvedTotals' = IF ProcessResult.status = "matched"
                              THEN unresolvedTotals
                              ELSE Add(unresolvedTotals, ProcessEvent.currency, ProcessEvent.amount)
    /\ currentStatus' = ProcessResult.status
    /\ currentResource' = ProcessResult.resource
    /\ sawHappy' = (sawHappy \/ ((position = 0) /\ (ProcessResult.status = "matched")))
    /\ sawAdverse' = (sawAdverse \/ ((position = 1) /\ (ProcessResult.status = "incomplete-neighborhood")))
    /\ sawBoundary' = (sawBoundary \/ ((position = 3) /\ (ProcessResult.status = "ambiguous-relationship")))
    /\ sawInvalidIdentity' = (sawInvalidIdentity \/ (ProcessResult.status = "invalid-identity"))
    /\ sawRecovery' = (sawRecovery \/ (sawInvalidIdentity /\ (ProcessResult.status = "matched")))
    /\ sawAbsence' = (sawAbsence \/ ((position = 10) /\ (ProcessResult.status = "no-resource-match")))
    /\ sawStaleRejection' = (sawStaleRejection \/ ((position = 8) /\ (ProcessResult.status = "incomplete-neighborhood")))
    /\ sawMissingUsageAccount' = (sawMissingUsageAccount \/ ((position = 12) /\ ~ProcessEvent.usageAccountPresent /\ (ProcessResult.status = "invalid-identity")))
    /\ sawMissingAccountRecovery' = (sawMissingAccountRecovery \/ ((position = 13) /\ sawMissingUsageAccount /\ ProcessEvent.usageAccountPresent /\ (ProcessResult.status = "matched")))
    /\ phase' = IF position + 1 = ModeEnd THEN "complete" ELSE "collecting"
    /\ position' = position + 1

Done ==
    /\ position = ModeEnd
    /\ UNCHANGED vars

Next == ProcessLine \/ Done
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ position \in 0..ModeEnd
    /\ \A i \in DOMAIN Events :
        Events[i].candidateEvidence \subseteq
            (IF Events[i].usageAccountPresent
             THEN {<<Events[i].identityAccount, Events[i].identityRegion, "AWS::EC2::Instance">>}
             ELSE {<<"123456789012", Events[i].identityRegion, "AWS::EC2::Instance">>})
    /\ \A i \in DOMAIN Events :
        Events[i].completeEnumerationSources \subseteq RequiredEnumerationSources(Events[i])
    /\ phase \in {"collecting", "complete"}
    /\ output \in Seq({Result(Events[i]) : i \in DOMAIN Events})
    /\ Len(output) = position
    /\ sourceTotals \in [Currencies -> -100..100]
    /\ matchedTotals \in [Currencies -> -100..100]
    /\ unresolvedTotals \in [Currencies -> -100..100]
    /\ currentStatus \in {"none", "matched", "no-resource-match", "incomplete-neighborhood", "ambiguous-relationship", "ambiguous-resource", "invalid-identity"}
    /\ currentResource \in {"none", "node-a"}
    /\ sawHappy \in BOOLEAN
    /\ sawAdverse \in BOOLEAN
    /\ sawBoundary \in BOOLEAN
    /\ sawInvalidIdentity \in BOOLEAN
    /\ sawRecovery \in BOOLEAN
    /\ sawAbsence \in BOOLEAN
    /\ sawStaleRejection \in BOOLEAN
    /\ sawMissingUsageAccount \in BOOLEAN
    /\ sawMissingAccountRecovery \in BOOLEAN
    /\ \A i \in DOMAIN output :
        output[i].unresolvedReason \in {"none", "missing-account", "invalid-identity", "other"}

MissingUsageAccountNeverMatches ==
    \A i \in DOMAIN output : ~Events[i].usageAccountPresent =>
        /\ output[i].status = "invalid-identity"
        /\ output[i].resource = "none"
        /\ output[i].unresolvedReason = "missing-account"
        /\ output[i].amount = Events[i].amount

MissingAccountRecoveryPreservesNextLine ==
    sawMissingAccountRecovery =>
        /\ output[14].row = Events[14].row
        /\ output[14].status = "matched"
        /\ output[14].resource = Events[14].candidate
        /\ output[14].amount = Events[14].amount

RECURSIVE OutputSum(_, _, _, _)
OutputSum(rows, count, currency, partition) ==
    IF count = 0 THEN 0
    ELSE LET row == rows[count]
             included == row.currency = currency /\
                 (partition = "all"
                  \/ (partition = "matched" /\ row.status = "matched")
                  \/ (partition = "unresolved" /\ row.status # "matched"))
         IN OutputSum(rows, count - 1, currency, partition) +
             (IF included THEN row.amount ELSE 0)

PreserveCurrencyConservation ==
    \A currency \in Currencies :
        /\ sourceTotals[currency] = matchedTotals[currency] + unresolvedTotals[currency]
        /\ sourceTotals[currency] = OutputSum(output, Len(output), currency, "all")
        /\ matchedTotals[currency] = OutputSum(output, Len(output), currency, "matched")
        /\ unresolvedTotals[currency] = OutputSum(output, Len(output), currency, "unresolved")

PreserveSourceLineAndProvenance ==
    /\ Len(output) = position
    /\ \A i \in DOMAIN output :
        /\ output[i].row = Events[i].row
        /\ output[i].file = Events[i].file
        /\ output[i].identityAccount = Events[i].identityAccount
        /\ output[i].identityRegion = Events[i].identityRegion
        /\ output[i].usageAccountPresent = Events[i].usageAccountPresent
        /\ output[i].unresolvedReason = (IF output[i].status = "matched" THEN "none"
                                          ELSE IF ~Events[i].usageAccountPresent THEN "missing-account"
                                          ELSE IF ~Events[i].identityValid THEN "invalid-identity" ELSE "other")
        /\ output[i].amount = Events[i].amount
        /\ output[i].currency = Events[i].currency
        /\ output[i].candidateEvidence = Events[i].candidateEvidence
        /\ output[i].completeEnumerationSources = Events[i].completeEnumerationSources

AllSourceFilesRemainRepresented ==
    phase = "complete" /\ Mode = "all" =>
        /\ \E i \in DOMAIN output : output[i].file = 1
        /\ \E i \in DOMAIN output : output[i].file = 2

NoArbitraryRelationshipWinner ==
    \A i \in DOMAIN output :
        (Events[i].relationshipAmbiguous \/ Events[i].candidates > 1) =>
            /\ output[i].status = IF Events[i].relationshipAmbiguous
                                     THEN "ambiguous-relationship"
                                     ELSE "ambiguous-resource"
            /\ output[i].resource = "none"

AbsenceNeedsCurrentCompleteAuthority ==
    \A i \in DOMAIN output : output[i].status = "no-resource-match" =>
        /\ Events[i].identityValid
        /\ Events[i].candidates = 0
        /\ Events[i].candidateAbsent
        /\ ExactRegionalCatalogEnumerationComplete(Events[i])
        /\ Events[i].scopeComplete
        /\ InventoryCurrent(Events[i])

AbsenceNeedsExactRegionalCatalogProvenance ==
    \A i \in DOMAIN output : output[i].status = "no-resource-match" =>
        ExactRegionalCatalogEnumerationComplete(Events[i])

OnlyUniqueCompleteCandidatesMatch ==
    \A i \in DOMAIN output : output[i].status = "matched" =>
        /\ Events[i].identityValid
        /\ Events[i].candidates = 1
        /\ ~Events[i].relationshipAmbiguous
        /\ Events[i].scopeComplete
        /\ Events[i].referencesComplete
        /\ CandidateHasExactRegionalProvenance(Events[i])
        /\ output[i].resource = Events[i].candidate

CurrentResultMatchesLatestLine ==
    IF position = 0
    THEN /\ currentStatus = "none" /\ currentResource = "none"
    ELSE /\ currentStatus = output[position].status
         /\ currentResource = output[position].resource

HappyReached == position = ModeEnd /\ sawHappy /\ currentStatus = "matched" /\ currentResource = "node-a"
AdverseReached == position = ModeEnd /\ sawAdverse /\ currentStatus = "incomplete-neighborhood" /\ currentResource = "none"
BoundaryReached == position = ModeEnd /\ sawBoundary /\ currentStatus = "ambiguous-relationship" /\ currentResource = "none"
RecoveryReached == position = ModeEnd /\ sawRecovery /\ currentStatus = "matched" /\ currentResource = "node-a"
MissingUsageAccountReached == position = ModeEnd /\ sawMissingUsageAccount /\ sawMissingAccountRecovery /\ currentStatus = "matched" /\ currentResource = "node-a"
NotReachedMissingUsageAccount == ~MissingUsageAccountReached
RecoveryFollowsInvalidIdentity == sawRecovery => sawInvalidIdentity
AbsenceReached == position = ModeEnd /\ sawAbsence /\ currentStatus = "no-resource-match" /\ currentResource = "none"
NotReachedAbsence == ~AbsenceReached
StaleRejectionReached == position = ModeEnd /\ sawStaleRejection /\ currentStatus = "incomplete-neighborhood" /\ currentResource = "none"
NotReachedStaleRejection == ~StaleRejectionReached
NotReachedHappy == ~HappyReached
NotReachedAdverse == ~AdverseReached
NotReachedBoundary == ~BoundaryReached
NotReachedRecovery == ~RecoveryReached

====
