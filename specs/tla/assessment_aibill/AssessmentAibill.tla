---- MODULE AssessmentAibill ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario

MoneyScale == 100
NoAmount == -6 * MoneyScale
Scenarios == {"happy", "failure", "edge"}
FileA == "cur-file-a"
NoResource == ""
ValidResourceId(value) == value = NoResource \/ value = "i-123"

BillingKey(row) == <<row.payer_account, row.usage_account, row.region, row.service,
                     row.usage, row.period, row.currency>>
GroupIdentity(row) == <<BillingKey(row), row.resource_id>>
FullIdentity(row) == <<BillingKey(row), row.resource_id>>

Charge == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
           service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
           currency |-> "USD", line_item_type |-> "Usage", amount |-> 5 * MoneyScale, resource_id |-> NoResource]
Credit == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
           service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
           currency |-> "USD", line_item_type |-> "Credit", amount |-> -2 * MoneyScale, resource_id |-> NoResource]
Unallocated == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
               service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
               currency |-> "USD", line_item_type |-> "Usage", amount |-> MoneyScale, resource_id |-> NoResource]
Commitment == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
              service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
              currency |-> "USD", line_item_type |-> "RIFee", amount |-> MoneyScale, resource_id |-> NoResource]
EdgeCharge == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
               service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
               currency |-> "USD", line_item_type |-> "Usage", amount |-> MoneyScale, resource_id |-> NoResource]
EdgeCredit == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
               service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
               currency |-> "USD", line_item_type |-> "Credit", amount |-> -MoneyScale, resource_id |-> NoResource]
PayerVariant == [Charge EXCEPT !.payer_account = "payer-2", !.amount = MoneyScale]
AccountVariant == [Charge EXCEPT !.usage_account = "usage-2", !.amount = MoneyScale]
RegionVariant == [Charge EXCEPT !.region = "us-west-2", !.amount = MoneyScale]
ServiceVariant == [Charge EXCEPT !.service = "AmazonS3", !.amount = MoneyScale]
UsageVariant == [Charge EXCEPT !.usage = "BoxUsageVariant", !.amount = MoneyScale]
PeriodVariant == [Charge EXCEPT !.period = "2026-11", !.amount = MoneyScale]
CurrencyVariant == [Charge EXCEPT !.currency = "EUR", !.amount = MoneyScale]
ResourceVariant == [Charge EXCEPT !.resource_id = "i-123", !.amount = MoneyScale]
KeyDimensionRows == <<PayerVariant, AccountVariant, RegionVariant, ServiceVariant,
                     UsageVariant, PeriodVariant, CurrencyVariant, ResourceVariant>>
HappyRows == <<Charge, Credit, Unallocated, Commitment>> \o KeyDimensionRows
RowDomain == {Charge, Credit, Unallocated, Commitment, EdgeCharge, EdgeCredit,
              PayerVariant, AccountVariant, RegionVariant, ServiceVariant,
              UsageVariant, PeriodVariant, CurrencyVariant, ResourceVariant}
RowsFor(scenario) ==
  CASE scenario = "happy" -> HappyRows
    [] scenario = "failure" -> HappyRows
    [] scenario = "edge" -> <<EdgeCharge, EdgeCredit>>

Category(row) ==
  CASE row.line_item_type = "Usage" -> "Usage"
    [] row.line_item_type = "Credit" -> "Credit"
    [] row.line_item_type = "RIFee" -> "Commitment"
    [] OTHER -> "Unclassified"
ValidRow(row) ==
  /\ row \in RowDomain
  /\ Category(row) \in {"Usage", "Credit", "Commitment"}
  /\ row.amount \in (-2 * MoneyScale)..(5 * MoneyScale)
  /\ ValidResourceId(row.resource_id)

ValidBatch(rows) ==
  /\ Len(rows) \in 1..12
  /\ (Scenario \in {"happy", "failure"} => rows = HappyRows)
  /\ (Scenario = "edge" => rows = <<EdgeCharge, EdgeCredit>>)
  /\ \A i \in 1..Len(rows) : ValidRow(rows[i])
  /\ (Scenario = "edge" =>
       \A i \in 1..Len(rows) : rows[i].resource_id = NoResource)

CategoryAmount(rows, i, category) ==
  IF i <= Len(rows)
  THEN IF Category(rows[i]) = category THEN rows[i].amount ELSE 0
  ELSE 0
CategoryTotal(rows, category) ==
  CategoryAmount(rows, 1, category) + CategoryAmount(rows, 2, category)
  + CategoryAmount(rows, 3, category) + CategoryAmount(rows, 4, category)
  + CategoryAmount(rows, 5, category) + CategoryAmount(rows, 6, category)
  + CategoryAmount(rows, 7, category) + CategoryAmount(rows, 8, category)
  + CategoryAmount(rows, 9, category) + CategoryAmount(rows, 10, category)
  + CategoryAmount(rows, 11, category) + CategoryAmount(rows, 12, category)
ChargeTotal(rows) == CategoryTotal(rows, "Usage") + CategoryTotal(rows, "Commitment")
CreditTotal(rows) == CategoryTotal(rows, "Credit")
SignedTotal(rows) == ChargeTotal(rows) + CreditTotal(rows)

ModelIdentity(row) ==
  << <<row.payer_account, row.usage_account, row.region, row.service,
       row.usage, row.period, row.currency>>, row.resource_id >>
ModelIdentitySet(rows) ==
  {ModelIdentity(rows[i]) : i \in 1..Len(rows)}
ModelIdentityAmount(rows, i, identity) ==
  IF i <= Len(rows)
  THEN IF ModelIdentity(rows[i]) = identity THEN rows[i].amount ELSE 0
  ELSE 0
ModelIdentityTotal(rows, identity) ==
  ModelIdentityAmount(rows, 1, identity) + ModelIdentityAmount(rows, 2, identity)
  + ModelIdentityAmount(rows, 3, identity) + ModelIdentityAmount(rows, 4, identity)
  + ModelIdentityAmount(rows, 5, identity) + ModelIdentityAmount(rows, 6, identity)
  + ModelIdentityAmount(rows, 7, identity) + ModelIdentityAmount(rows, 8, identity)
  + ModelIdentityAmount(rows, 9, identity) + ModelIdentityAmount(rows, 10, identity)
  + ModelIdentityAmount(rows, 11, identity) + ModelIdentityAmount(rows, 12, identity)
ModelGroupTotals(rows) ==
  {<<identity, ModelIdentityTotal(rows, identity)>> :
    identity \in ModelIdentitySet(rows)}
ExpectedIdentitySet(rows) ==
  {FullIdentity(rows[i]) : i \in 1..Len(rows)}
ExpectedIdentityAmount(rows, i, identity) ==
  IF i <= Len(rows)
  THEN IF FullIdentity(rows[i]) = identity THEN rows[i].amount ELSE 0
  ELSE 0
ExpectedIdentityTotal(rows, identity) ==
  ExpectedIdentityAmount(rows, 1, identity) + ExpectedIdentityAmount(rows, 2, identity)
  + ExpectedIdentityAmount(rows, 3, identity) + ExpectedIdentityAmount(rows, 4, identity)
  + ExpectedIdentityAmount(rows, 5, identity) + ExpectedIdentityAmount(rows, 6, identity)
  + ExpectedIdentityAmount(rows, 7, identity) + ExpectedIdentityAmount(rows, 8, identity)
  + ExpectedIdentityAmount(rows, 9, identity) + ExpectedIdentityAmount(rows, 10, identity)
  + ExpectedIdentityAmount(rows, 11, identity) + ExpectedIdentityAmount(rows, 12, identity)
ExpectedGroupTotals(rows) ==
  {<<identity, ExpectedIdentityTotal(rows, identity)>> :
    identity \in ExpectedIdentitySet(rows)}

VARIABLES phase, incomingFile, incomingRows, stagedRows, publishedRows, publishedGroups,
          acceptedFiles, publishedTotal, evidence, outcome, resultCharges, resultCredits,
          resultTotal, duplicateRejected
vars == <<phase, incomingFile, incomingRows, stagedRows, publishedRows, publishedGroups,
          acceptedFiles, publishedTotal, evidence, outcome, resultCharges, resultCredits,
          resultTotal, duplicateRejected>>

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "received"
  /\ incomingFile = FileA
  /\ incomingRows = RowsFor(Scenario)
  /\ stagedRows = <<>>
  /\ publishedRows = <<>>
  /\ publishedGroups = {}
  /\ acceptedFiles = {}
  /\ publishedTotal = 0
  /\ evidence = "unverified"
  /\ outcome = "none"
  /\ resultCharges = NoAmount
  /\ resultCredits = NoAmount
  /\ resultTotal = NoAmount
  /\ duplicateRejected = FALSE

ValidateNewFile ==
  /\ phase = "received"
  /\ incomingFile \notin acceptedFiles
  /\ ValidBatch(incomingRows)
  /\ phase' = "validated"
  /\ stagedRows' = incomingRows
  /\ evidence' = "verified"
  /\ UNCHANGED <<incomingFile, incomingRows, publishedRows, acceptedFiles,
                  publishedTotal, publishedGroups, outcome, resultCharges, resultCredits,
                  resultTotal, duplicateRejected>>

CommitValidatedFile ==
  /\ phase = "validated"
  /\ evidence = "verified"
  /\ incomingFile \notin acceptedFiles
  /\ stagedRows = incomingRows
  /\ phase' = "published"
  /\ publishedRows' = publishedRows \o stagedRows
  /\ publishedGroups' = ModelGroupTotals(stagedRows)
  /\ acceptedFiles' = acceptedFiles \cup {incomingFile}
  /\ publishedTotal' = publishedTotal + SignedTotal(stagedRows)
  /\ evidence' = "verified"
  /\ outcome' = "success"
  /\ resultCharges' = ChargeTotal(stagedRows)
  /\ resultCredits' = CreditTotal(stagedRows)
  /\ resultTotal' = ChargeTotal(stagedRows) + CreditTotal(stagedRows)
  /\ duplicateRejected' = FALSE
  /\ UNCHANGED <<incomingFile, incomingRows, stagedRows, evidence>>

RejectDuplicateReplay ==
  /\ Scenario = "failure"
  /\ phase = "published"
  /\ evidence = "verified"
  /\ incomingFile \in acceptedFiles
  /\ duplicateRejected' = TRUE
  /\ phase' = "rejected"
  /\ stagedRows' = <<>>
  /\ evidence' = "rejected"
  /\ outcome' = "rejected"
  /\ resultCharges' = NoAmount
  /\ resultCredits' = NoAmount
  /\ resultTotal' = NoAmount
  /\ UNCHANGED <<incomingFile, incomingRows, publishedRows, publishedGroups, acceptedFiles,
                  publishedTotal>>

Terminal ==
  /\ phase \in {"published", "rejected"}
  /\ UNCHANGED vars

Next == ValidateNewFile \/ CommitValidatedFile \/ RejectDuplicateReplay \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ Scenario \in Scenarios
  /\ ValidBatch(incomingRows)
  /\ phase \in {"received", "validated", "published", "rejected"}
  /\ incomingFile = FileA
  /\ (Scenario = "happy" => Len(incomingRows) = 12)
  /\ (Scenario = "failure" => Len(incomingRows) = 12)
  /\ (Scenario = "edge" => Len(incomingRows) = 2)
  /\ Len(incomingRows) \in 1..12
  /\ \A i \in 1..Len(incomingRows) : incomingRows[i] \in RowDomain
  /\ Len(stagedRows) \in 0..12
  /\ \A i \in 1..Len(stagedRows) : stagedRows[i] \in RowDomain
  /\ Len(publishedRows) \in 0..12
  /\ \A i \in 1..Len(publishedRows) : publishedRows[i] \in RowDomain
  /\ publishedGroups \subseteq
       (ExpectedGroupTotals(incomingRows) \cup ModelGroupTotals(incomingRows))
  /\ acceptedFiles \subseteq {FileA}
  /\ publishedTotal \in (-5 * MoneyScale)..(16 * MoneyScale)
  /\ evidence \in {"unverified", "verified", "rejected"}
  /\ outcome \in {"none", "success", "rejected"}
  /\ resultCharges \in ((-5 * MoneyScale)..(16 * MoneyScale)) \cup {NoAmount}
  /\ resultCredits \in ((-5 * MoneyScale)..(16 * MoneyScale)) \cup {NoAmount}
  /\ resultTotal \in ((-5 * MoneyScale)..(16 * MoneyScale)) \cup {NoAmount}
  /\ duplicateRejected \in BOOLEAN

PublicationConservesRows ==
  /\ (acceptedFiles = {} => publishedRows = <<>>)
  /\ (acceptedFiles = {FileA} => publishedRows = incomingRows)
  /\ publishedTotal = ChargeTotal(publishedRows) + CreditTotal(publishedRows)

PublishedRowsPreserveBillingKey ==
  \A i \in 1..Len(publishedRows) :
    BillingKey(publishedRows[i]) = BillingKey(incomingRows[i])

PublishedRowsPreserveGroupIdentity ==
  \A i \in 1..Len(publishedRows) :
    GroupIdentity(publishedRows[i]) = GroupIdentity(incomingRows[i])

PublishedRowsPreserveFullIdentity ==
  \A i \in 1..Len(publishedRows) :
    /\ publishedRows[i].payer_account = incomingRows[i].payer_account
    /\ publishedRows[i].usage_account = incomingRows[i].usage_account
    /\ publishedRows[i].region = incomingRows[i].region
    /\ publishedRows[i].service = incomingRows[i].service
    /\ publishedRows[i].usage = incomingRows[i].usage
    /\ publishedRows[i].period = incomingRows[i].period
    /\ publishedRows[i].currency = incomingRows[i].currency
    /\ publishedRows[i].resource_id = incomingRows[i].resource_id

PublishedGroupTotalsConserveAmounts ==
  publishedGroups =
    IF acceptedFiles = {} THEN {} ELSE ExpectedGroupTotals(publishedRows)

PublishedGroupIdentitiesAreDistinct ==
  Cardinality(publishedGroups) =
    IF acceptedFiles = {} THEN 0 ELSE Cardinality(ExpectedIdentitySet(publishedRows))

PublishedGroupAmountsMatchEachFullKey ==
  \A i \in 1..Len(publishedRows) :
    <<FullIdentity(publishedRows[i]),
      ExpectedIdentityTotal(publishedRows, FullIdentity(publishedRows[i]))>>
        \in publishedGroups

PublishedKeyDimensionsHaveExactTotals ==
  acceptedFiles # {} =>
    /\ \A i \in 1..Len(KeyDimensionRows) :
         <<FullIdentity(KeyDimensionRows[i]), MoneyScale>> \in publishedGroups
    /\ <<FullIdentity(Charge), 5 * MoneyScale>> \in publishedGroups

VerifiedResultOnly ==
  /\ (outcome = "none" =>
       /\ resultCharges = NoAmount
       /\ resultCredits = NoAmount
       /\ resultTotal = NoAmount)
  /\ (outcome = "success" =>
       /\ phase = "published"
       /\ evidence = "verified"
       /\ incomingFile \in acceptedFiles
       /\ resultCharges = ChargeTotal(incomingRows)
       /\ resultCredits = CreditTotal(incomingRows)
       /\ resultTotal = resultCharges + resultCredits
       /\ resultTotal = publishedTotal
       /\ resultTotal = SignedTotal(incomingRows))
  /\ (outcome = "rejected" =>
       /\ phase = "rejected"
       /\ evidence = "rejected"
       /\ resultCharges = NoAmount
       /\ resultCredits = NoAmount
       /\ resultTotal = NoAmount
       /\ stagedRows = <<>>)

NoUnverifiedPublication ==
  (evidence \in {"unverified", "rejected"} =>
    /\ outcome # "success"
    /\ resultCharges = NoAmount
    /\ resultCredits = NoAmount
    /\ resultTotal = NoAmount)
  /\ evidence \in {"unverified", "verified", "rejected"}

DuplicateReplayDoesNotRepublish ==
  duplicateRejected =>
    /\ phase = "rejected"
    /\ acceptedFiles = {FileA}
    /\ publishedRows = incomingRows
    /\ publishedTotal = ChargeTotal(incomingRows) + CreditTotal(incomingRows)
    /\ outcome = "rejected"
    /\ resultCharges = NoAmount
    /\ resultCredits = NoAmount
    /\ resultTotal = NoAmount
    /\ stagedRows = <<>>

ReachedHappy ==
  /\ Scenario = "happy"
  /\ outcome = "success"
  /\ evidence = "verified"
  /\ publishedRows = HappyRows
  /\ Cardinality(ExpectedIdentitySet(publishedRows)) = 9
  /\ publishedGroups = ExpectedGroupTotals(HappyRows)
  /\ Cardinality(publishedGroups) = 9
  /\ publishedRows[3].resource_id = NoResource
  /\ publishedRows[4].line_item_type = "RIFee"
  /\ publishedRows[4].resource_id = NoResource
  /\ publishedTotal = 13 * MoneyScale
  /\ resultCharges = 15 * MoneyScale
  /\ resultCredits = -2 * MoneyScale
  /\ resultTotal = 13 * MoneyScale
  /\ \A i \in 1..Len(KeyDimensionRows) :
       <<FullIdentity(KeyDimensionRows[i]), MoneyScale>> \in publishedGroups
  /\ <<FullIdentity(Charge), 5 * MoneyScale>> \in publishedGroups
NotReachedHappy == ~ReachedHappy

ReachedFailure ==
  /\ Scenario = "failure"
  /\ duplicateRejected
  /\ phase = "rejected"
  /\ acceptedFiles = {FileA}
  /\ outcome = "rejected"
  /\ evidence = "rejected"
  /\ resultCharges = NoAmount
  /\ resultCredits = NoAmount
  /\ resultTotal = NoAmount
  /\ publishedRows = HappyRows
  /\ publishedGroups = ExpectedGroupTotals(HappyRows)
  /\ publishedRows[3].resource_id = NoResource
  /\ publishedRows[4].line_item_type = "RIFee"
  /\ publishedRows[4].resource_id = NoResource
  /\ publishedTotal = 13 * MoneyScale
  /\ Cardinality(publishedGroups) = 9
  /\ stagedRows = <<>>
NotReachedFailure == ~ReachedFailure

ReachedEdge ==
  /\ Scenario = "edge"
  /\ outcome = "success"
  /\ evidence = "verified"
  /\ publishedRows = <<EdgeCharge, EdgeCredit>>
  /\ publishedGroups = ExpectedGroupTotals(<<EdgeCharge, EdgeCredit>>)
  /\ Cardinality(publishedGroups) = 1
  /\ Len(publishedRows) = 2
  /\ publishedTotal = 0
  /\ resultCharges = MoneyScale
  /\ resultCredits = -MoneyScale
  /\ resultTotal = 0
  /\ \A i \in 1..Len(publishedRows) :
       /\ publishedRows[i].resource_id = NoResource
       /\ publishedRows[i] = incomingRows[i]
NotReachedEdge == ~ReachedEdge
====
