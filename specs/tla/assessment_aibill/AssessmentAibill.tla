---- MODULE AssessmentAibill ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario

ModelMoneyScale == 1000
CurrencyDomain == {"USD", "EUR"}

MaxBillFiles == 4096
MaxBillLines == 100000
MaxBillFileIdBytes == 4096
MinModelScaledUnits == -19999
MaxModelScaledUnits == 19999
ModelArithmeticLimit == 20000
MaxTlcSafeInteger == 2147483647
MaxModelIntermediateMagnitude == 2 * 24 * MaxModelScaledUnits
NoAmount == -6 * ModelMoneyScale
NoAmounts == [currency \in CurrencyDomain |-> NoAmount]
ZeroAmounts == [currency \in CurrencyDomain |-> 0]
Scenarios == {"happy", "failure", "checksum-failure", "edge", "overflow", "bounds", "amount"}
FileA == "cur-file-a"
FileB == "cur-file-b"
FileC == "cur-file-c"
InitialFileId == FileA
NoResource == ""

ValidResourceId(value) == value = NoResource \/ value = "i-123"

BillingKey(row) == <<row.payer_account, row.usage_account, row.region, row.service,
                     row.usage, row.period, row.currency>>
GroupIdentity(row) == <<BillingKey(row), row.resource_id>>
FullIdentity(row) == <<BillingKey(row), row.resource_id>>
Charge == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
           service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
           currency |-> "USD", line_item_type |-> "Usage", amount |-> 5 * ModelMoneyScale, resource_id |-> NoResource,
           source_row_identity |-> "row-1", amount_state |-> "valid"]
AmountVariantCharge == [Charge EXCEPT !.amount = 6 * ModelMoneyScale]
MissingAmountCharge == [Charge EXCEPT !.amount_state = "missing"]
InvalidAmountCharge == [Charge EXCEPT !.amount_state = "invalid"]
APICall == [Charge EXCEPT !.usage = "APICall", !.amount = 3 * ModelMoneyScale, !.source_row_identity = "row-5"]
Credit == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
            service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
            currency |-> "USD", line_item_type |-> "Credit", amount |-> -2 * ModelMoneyScale, resource_id |-> NoResource,
            source_row_identity |-> "row-2", amount_state |-> "valid"]
Unallocated == [Charge EXCEPT !.amount = ModelMoneyScale, !.source_row_identity = "row-3"]
OverflowCharge == [Charge EXCEPT !.amount = MaxModelScaledUnits, !.source_row_identity = "row-20"]
OverflowUnit == [Charge EXCEPT !.amount = 1, !.source_row_identity = "row-21"]
OverflowCredit == [Credit EXCEPT !.amount = MinModelScaledUnits, !.source_row_identity = "row-22"]
UnderflowUnit == [Credit EXCEPT !.amount = -1, !.source_row_identity = "row-23"]
OverflowRows == <<OverflowCharge, OverflowUnit, OverflowCredit, UnderflowUnit>>
Commitment == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
              service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
              currency |-> "USD", line_item_type |-> "RIFee", amount |-> ModelMoneyScale, resource_id |-> NoResource,
              source_row_identity |-> "row-4", amount_state |-> "valid"]
EdgeCharge == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
               service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
           currency |-> "USD", line_item_type |-> "Usage", amount |-> ModelMoneyScale, resource_id |-> NoResource,
           source_row_identity |-> "edge-row-1", amount_state |-> "valid"]
EdgeCredit == [payer_account |-> "payer-1", usage_account |-> "usage-1", region |-> "us-east-1",
               service |-> "AmazonEC2", usage |-> "BoxUsage", period |-> "2026-10",
           currency |-> "USD", line_item_type |-> "Credit", amount |-> -ModelMoneyScale, resource_id |-> NoResource,
           source_row_identity |-> "edge-row-2", amount_state |-> "valid"]
PayerVariant == [Charge EXCEPT !.payer_account = "payer-2", !.amount = ModelMoneyScale, !.source_row_identity = "row-6"]
AccountVariant == [Charge EXCEPT !.usage_account = "usage-2", !.amount = ModelMoneyScale, !.source_row_identity = "row-7"]
RegionVariant == [Charge EXCEPT !.region = "us-west-2", !.amount = ModelMoneyScale, !.source_row_identity = "row-8"]
ServiceVariant == [Charge EXCEPT !.service = "AmazonS3", !.amount = ModelMoneyScale, !.source_row_identity = "row-9"]
UsageVariant == [Charge EXCEPT !.usage = "BoxUsageVariant", !.amount = ModelMoneyScale, !.source_row_identity = "row-10"]
RetryFreshCharge == [Charge EXCEPT !.usage = "RetryFresh", !.amount = ModelMoneyScale, !.source_row_identity = "row-16"]
PeriodVariant == [Charge EXCEPT !.period = "2026-11", !.amount = ModelMoneyScale, !.source_row_identity = "row-11"]
CurrencyVariant == [Charge EXCEPT !.currency = "EUR", !.amount = ModelMoneyScale, !.source_row_identity = "row-12"]
ResourceVariant == [Charge EXCEPT !.resource_id = "i-123", !.amount = ModelMoneyScale, !.source_row_identity = "row-13"]
KeyDimensionRows == <<PayerVariant, AccountVariant, RegionVariant, ServiceVariant,
                     UsageVariant, PeriodVariant, CurrencyVariant, ResourceVariant>>
HappyRows == <<Charge, Credit, Unallocated, Commitment, APICall>> \o KeyDimensionRows
AmountVariantRows == [HappyRows EXCEPT ![1] = AmountVariantCharge]
RetryRows == HappyRows \o <<RetryFreshCharge>>
DuplicateFileRows == HappyRows \o <<AmountVariantCharge>>
RowDomain == {Charge, AmountVariantCharge, APICall, Credit, Unallocated, Commitment, RetryFreshCharge, EdgeCharge, EdgeCredit,
              OverflowCharge, OverflowUnit, OverflowCredit, UnderflowUnit,
              PayerVariant, AccountVariant, RegionVariant,
              ServiceVariant, UsageVariant, PeriodVariant, CurrencyVariant, ResourceVariant}
RowsFor(scenario) ==
  CASE scenario = "happy" -> HappyRows
    [] scenario = "failure" -> HappyRows
    [] scenario = "checksum-failure" -> HappyRows
    [] scenario = "edge" -> <<EdgeCharge, EdgeCredit>>
    [] scenario = "overflow" -> OverflowRows
    [] scenario = "bounds" -> HappyRows
    [] scenario = "amount" -> AmountVariantRows
RowsPublishedFor(scenario, fileIds) ==
  IF scenario = "failure" /\ fileIds = {InitialFileId, FileB}
  THEN RetryRows ELSE RowsFor(scenario)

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
  + ExpectedIdentityAmount(rows, 13, identity) + ExpectedIdentityAmount(rows, 14, identity)
  + ExpectedIdentityAmount(rows, 15, identity)
  + ExpectedIdentityAmount(rows, 16, identity) + ExpectedIdentityAmount(rows, 17, identity)
  + ExpectedIdentityAmount(rows, 18, identity) + ExpectedIdentityAmount(rows, 19, identity)
  + ExpectedIdentityAmount(rows, 20, identity) + ExpectedIdentityAmount(rows, 21, identity)
  + ExpectedIdentityAmount(rows, 22, identity) + ExpectedIdentityAmount(rows, 23, identity)
  + ExpectedIdentityAmount(rows, 24, identity)

ExpectedGroupTotals(rows) ==
  {<<identity, ExpectedIdentityTotal(rows, identity)>> : identity \in ExpectedIdentitySet(rows)}

Category(row) ==
  CASE row.line_item_type = "Usage" -> "Usage"
    [] row.line_item_type = "Credit" -> "Credit"
    [] row.line_item_type = "RIFee" -> "Commitment"
    [] OTHER -> "Unclassified"
ValidRow(row) ==
  /\ row \in RowDomain
  /\ row.currency \in CurrencyDomain
  /\ Category(row) \in {"Usage", "Credit", "Commitment"}
  /\ row.amount_state = "valid"
  /\ (Scenario = "overflow" => row.amount \in {MaxModelScaledUnits, ModelMoneyScale, MinModelScaledUnits, 1, -1})
  /\ (Scenario # "overflow" => row.amount \in (-2 * ModelMoneyScale)..(6 * ModelMoneyScale))
  /\ ValidResourceId(row.resource_id)
ValidBatch(rows) ==
  /\ Len(rows) \in 1..24
  /\ (Scenario = "happy" => rows = HappyRows)
  /\ (Scenario = "amount" => rows = AmountVariantRows)
  /\ (Scenario = "failure" => rows \in {HappyRows, DuplicateFileRows, RetryRows})
  /\ (Scenario = "checksum-failure" => rows = HappyRows)
  /\ (Scenario = "edge" => rows = <<EdgeCharge, EdgeCredit>>)
  /\ (Scenario = "overflow" => rows = OverflowRows)
  /\ (Scenario = "bounds" => rows = HappyRows)
  /\ \A i \in 1..Len(rows) : ValidRow(rows[i])
  /\ (Scenario = "edge" => \A i \in 1..Len(rows) : rows[i].resource_id = NoResource)
  /\ (Scenario = "overflow" => Len(rows) = 4)
HasDuplicateFileIds(fileIds) ==
  \E i, j \in 1..Len(fileIds) : i < j /\ fileIds[i] = fileIds[j]
HasDuplicateSourceRows(rows) ==
  \E i, j \in 1..Len(rows) :
    i < j /\ rows[i].source_row_identity = rows[j].source_row_identity
HasDuplicateExportContent(exports) ==
  \E i, j \in 1..Len(exports) : i < j /\ exports[i] = exports[j]
BatchSourceValidationResult(fileIds, exports) ==
  IF HasDuplicateFileIds(fileIds) THEN "DuplicateFileId"
  ELSE IF HasDuplicateExportContent(exports) THEN "DuplicateSourceChecksum"
  ELSE "Accepted"
SourceExportA == HappyRows
ChangedSourceExportA == AmountVariantRows
DuplicateExports == <<SourceExportA, SourceExportA>>
BatchExports(fileIds, rows) ==
  IF Scenario = "checksum-failure" /\ fileIds = <<InitialFileId, FileB>>
  THEN DuplicateExports
  ELSE IF Scenario = "failure" /\ fileIds = <<InitialFileId, FileB>> /\ rows = RetryRows
       THEN <<HappyRows, <<RetryFreshCharge>>>>
  ELSE IF Len(fileIds) = 1 THEN <<rows>>
  ELSE <<HappyRows, rows>>
ChargeAmount(rows, i, currency) ==
  IF i <= Len(rows) /\ rows[i].currency = currency /\ rows[i].amount > 0
  THEN rows[i].amount ELSE 0
CreditAmount(rows, i, currency) ==
  IF i <= Len(rows) /\ rows[i].currency = currency /\ rows[i].amount < 0
  THEN rows[i].amount ELSE 0
APIChargeAmount(rows, i, currency) ==
  IF i <= Len(rows) /\ rows[i].currency = currency /\ rows[i].usage = "APICall" /\ rows[i].amount > 0
  THEN rows[i].amount ELSE 0
APIChargeTotal(rows, currency) ==
  APIChargeAmount(rows, 1, currency) + APIChargeAmount(rows, 2, currency)
  + APIChargeAmount(rows, 3, currency) + APIChargeAmount(rows, 4, currency)
  + APIChargeAmount(rows, 5, currency) + APIChargeAmount(rows, 6, currency)
  + APIChargeAmount(rows, 7, currency) + APIChargeAmount(rows, 8, currency)
  + APIChargeAmount(rows, 9, currency) + APIChargeAmount(rows, 10, currency)
  + APIChargeAmount(rows, 11, currency) + APIChargeAmount(rows, 12, currency)
  + APIChargeAmount(rows, 13, currency) + APIChargeAmount(rows, 14, currency)
  + APIChargeAmount(rows, 15, currency)
  + APIChargeAmount(rows, 16, currency) + APIChargeAmount(rows, 17, currency)
  + APIChargeAmount(rows, 18, currency) + APIChargeAmount(rows, 19, currency)
  + APIChargeAmount(rows, 20, currency) + APIChargeAmount(rows, 21, currency)
  + APIChargeAmount(rows, 22, currency) + APIChargeAmount(rows, 23, currency)
  + APIChargeAmount(rows, 24, currency)
ChargeTotal(rows, currency) ==
  ChargeAmount(rows, 1, currency) + ChargeAmount(rows, 2, currency)
  + ChargeAmount(rows, 3, currency) + ChargeAmount(rows, 4, currency)
  + ChargeAmount(rows, 5, currency) + ChargeAmount(rows, 6, currency)
  + ChargeAmount(rows, 7, currency) + ChargeAmount(rows, 8, currency)
  + ChargeAmount(rows, 9, currency) + ChargeAmount(rows, 10, currency)
  + ChargeAmount(rows, 11, currency) + ChargeAmount(rows, 12, currency)
  + ChargeAmount(rows, 13, currency) + ChargeAmount(rows, 14, currency)
  + ChargeAmount(rows, 15, currency)
  + ChargeAmount(rows, 16, currency) + ChargeAmount(rows, 17, currency)
  + ChargeAmount(rows, 18, currency) + ChargeAmount(rows, 19, currency)
  + ChargeAmount(rows, 20, currency) + ChargeAmount(rows, 21, currency)
  + ChargeAmount(rows, 22, currency) + ChargeAmount(rows, 23, currency)
  + ChargeAmount(rows, 24, currency)
CreditTotal(rows, currency) ==
  CreditAmount(rows, 1, currency) + CreditAmount(rows, 2, currency)
  + CreditAmount(rows, 3, currency) + CreditAmount(rows, 4, currency)
  + CreditAmount(rows, 5, currency) + CreditAmount(rows, 6, currency)
  + CreditAmount(rows, 7, currency) + CreditAmount(rows, 8, currency)
  + CreditAmount(rows, 9, currency) + CreditAmount(rows, 10, currency)
  + CreditAmount(rows, 11, currency) + CreditAmount(rows, 12, currency)
  + CreditAmount(rows, 13, currency) + CreditAmount(rows, 14, currency)
  + CreditAmount(rows, 15, currency)
  + CreditAmount(rows, 16, currency) + CreditAmount(rows, 17, currency)
  + CreditAmount(rows, 18, currency) + CreditAmount(rows, 19, currency)
  + CreditAmount(rows, 20, currency) + CreditAmount(rows, 21, currency)
  + CreditAmount(rows, 22, currency) + CreditAmount(rows, 23, currency)
  + CreditAmount(rows, 24, currency)
SignedTotal(rows, currency) == ChargeTotal(rows, currency) + CreditTotal(rows, currency)
ChargeTotals(rows) == [currency \in CurrencyDomain |-> ChargeTotal(rows, currency)]
CreditTotals(rows) == [currency \in CurrencyDomain |-> CreditTotal(rows, currency)]
SignedTotals(rows) == [currency \in CurrencyDomain |-> SignedTotal(rows, currency)]
GroupChargeAmount(rows, i, identity) ==
  IF i <= Len(rows) /\ FullIdentity(rows[i]) = identity /\ rows[i].amount > 0
  THEN rows[i].amount ELSE 0
GroupCreditAmount(rows, i, identity) ==
  IF i <= Len(rows) /\ FullIdentity(rows[i]) = identity /\ rows[i].amount < 0
  THEN rows[i].amount ELSE 0
GroupChargeTotal(rows, identity) ==
  GroupChargeAmount(rows, 1, identity) + GroupChargeAmount(rows, 2, identity)
  + GroupChargeAmount(rows, 3, identity) + GroupChargeAmount(rows, 4, identity)
  + GroupChargeAmount(rows, 5, identity) + GroupChargeAmount(rows, 6, identity)
  + GroupChargeAmount(rows, 7, identity) + GroupChargeAmount(rows, 8, identity)
  + GroupChargeAmount(rows, 9, identity) + GroupChargeAmount(rows, 10, identity)
  + GroupChargeAmount(rows, 11, identity) + GroupChargeAmount(rows, 12, identity)
  + GroupChargeAmount(rows, 13, identity) + GroupChargeAmount(rows, 14, identity)
  + GroupChargeAmount(rows, 15, identity)
  + GroupChargeAmount(rows, 16, identity) + GroupChargeAmount(rows, 17, identity)
  + GroupChargeAmount(rows, 18, identity) + GroupChargeAmount(rows, 19, identity)
  + GroupChargeAmount(rows, 20, identity) + GroupChargeAmount(rows, 21, identity)
  + GroupChargeAmount(rows, 22, identity) + GroupChargeAmount(rows, 23, identity)
  + GroupChargeAmount(rows, 24, identity)
GroupCreditTotal(rows, identity) ==
  GroupCreditAmount(rows, 1, identity) + GroupCreditAmount(rows, 2, identity)
  + GroupCreditAmount(rows, 3, identity) + GroupCreditAmount(rows, 4, identity)
  + GroupCreditAmount(rows, 5, identity) + GroupCreditAmount(rows, 6, identity)
  + GroupCreditAmount(rows, 7, identity) + GroupCreditAmount(rows, 8, identity)
  + GroupCreditAmount(rows, 9, identity) + GroupCreditAmount(rows, 10, identity)
  + GroupCreditAmount(rows, 11, identity) + GroupCreditAmount(rows, 12, identity)
  + GroupCreditAmount(rows, 13, identity) + GroupCreditAmount(rows, 14, identity)
  + GroupCreditAmount(rows, 15, identity)
  + GroupCreditAmount(rows, 16, identity) + GroupCreditAmount(rows, 17, identity)
  + GroupCreditAmount(rows, 18, identity) + GroupCreditAmount(rows, 19, identity)
  + GroupCreditAmount(rows, 20, identity) + GroupCreditAmount(rows, 21, identity)
  + GroupCreditAmount(rows, 22, identity) + GroupCreditAmount(rows, 23, identity)
  + GroupCreditAmount(rows, 24, identity)
CheckedModelSum(left, right) ==
  IF left \in MinModelScaledUnits..MaxModelScaledUnits
       /\ right \in MinModelScaledUnits..MaxModelScaledUnits
       /\ left + right \in MinModelScaledUnits..MaxModelScaledUnits
  THEN <<"ok", left + right>>
  ELSE <<"overflow", 0>>
FitsModelScaledTotal(value) == CheckedModelSum(0, value)[1] = "ok"
BatchFitsModelScaledTotal(rows) ==
  /\ \A currency \in CurrencyDomain :
       /\ FitsModelScaledTotal(ChargeTotal(rows, currency))
       /\ FitsModelScaledTotal(CreditTotal(rows, currency))
       /\ FitsModelScaledTotal(SignedTotal(rows, currency))
  /\ \A identity \in ExpectedIdentitySet(rows) :
       /\ FitsModelScaledTotal(GroupChargeTotal(rows, identity))
       /\ FitsModelScaledTotal(GroupCreditTotal(rows, identity))
       /\ FitsModelScaledTotal(GroupChargeTotal(rows, identity) + GroupCreditTotal(rows, identity))
BoundaryCases == <<"empty-input", "at-limits", "too-many-files", "too-many-lines",
                   "overlong-file-id", "blank-file-id", "control-file-id",
                   "incomplete-file", "empty-file", "duplicate-source-row",
                   "substituted-input", "missing-required-field", "adapter-failure",
                   "missing-file", "unreadable-file", "unauthenticated-empty-file" >>
BoundaryExpectedResults == <<<<"empty-input", "EmptyInput">>,
     <<"at-limits", "AdmittedWithoutManifestSourceIdentity">>, <<"too-many-files", "TooManyFiles">>,
     <<"too-many-lines", "TooManyLines">>,      <<"overlong-file-id", "FileIdTooLong">>,
     <<"blank-file-id", "InvalidFileId">>, <<"control-file-id", "FileIdControlCharacter">>,
     <<"incomplete-file", "IncompleteFile">>, <<"empty-file", "AdmittedWithManifestSourceIdentity">>,
     <<"duplicate-source-row", "DuplicateSourceRow">>, <<"substituted-input", "AdmittedWithoutManifestSourceIdentity">>,
     <<"missing-required-field", "MissingRequiredField">>, <<"adapter-failure", "AdapterFailure">>,
     <<"missing-file", "IncompleteFile">>, <<"unreadable-file", "IncompleteFile">>,
     <<"unauthenticated-empty-file", "UnauthenticatedEmptyFile">>>>
BoundaryIngestedLines(testCase) ==
  CASE testCase = "empty-input" -> <<>>
    [] testCase = "at-limits" -> <<<<Charge, 50000>>, <<Credit, 50000>> >>
    [] testCase = "too-many-lines" -> <<<<Charge, 50000>>, <<Credit, 50000>>, <<Unallocated, 1>> >>
    [] testCase = "incomplete-file" -> <<<<Charge, 1>>, <<Credit, 1>> >>
    [] testCase = "duplicate-source-row" -> <<<<Charge, 1>>, <<Charge, 1>> >>
    [] testCase = "substituted-input" -> <<<<Charge, 1>>, <<ResourceVariant, 1>> >>
    [] testCase = "missing-required-field" -> <<<<Charge, 1>>, <<MissingAmountCharge, 1>> >>
    [] testCase = "adapter-failure" -> <<<<Charge, 1>>, <<InvalidAmountCharge, 1>> >>
    [] testCase = "empty-file" -> <<>>
    [] testCase = "missing-file" -> <<>>
    [] testCase = "unreadable-file" -> <<>>
    [] testCase = "unauthenticated-empty-file" -> <<>>
    [] OTHER -> <<<<Charge, 1>>>>
BoundaryCandidateLines(testCase) ==
  CASE testCase = "empty-input" -> <<>>
    [] testCase = "missing-file" -> <<>>
    [] testCase = "unreadable-file" -> <<>>
    [] testCase = "unauthenticated-empty-file" -> <<>>
    [] testCase = "at-limits" -> <<<<Charge, 50000>>, <<Credit, 50000>> >>
    [] testCase = "too-many-lines" -> <<<<Charge, 50000>>, <<Credit, 50000>>, <<Unallocated, 1>> >>
    [] testCase = "incomplete-file" -> <<<<Charge, 1>>, <<Credit, 1>>, <<Unallocated, 1>> >>
    [] testCase = "substituted-input" -> <<<<Charge, 1>>, <<Credit, 1>> >>
    [] OTHER -> BoundaryIngestedLines(testCase)
RECURSIVE BoundaryLineCount(_, _), BoundaryLineRows(_, _)
BoundaryLineCount(lines, end) ==
  IF end = 0 THEN 0
  ELSE lines[end][2] + BoundaryLineCount(lines, end - 1)
BoundaryLineRows(lines, end) ==
  IF end = 0 THEN <<>>
  ELSE Append(BoundaryLineRows(lines, end - 1), lines[end][1])
BoundaryIngestedRows(testCase) ==
  LET lines == BoundaryIngestedLines(testCase)
  IN BoundaryLineRows(lines, Len(lines))
BoundaryCandidateRows(testCase) ==
  LET lines == BoundaryCandidateLines(testCase)
  IN BoundaryLineRows(lines, Len(lines))
BoundarySourceQualification(testCase) == "independent-source-export-not-provided"
BoundaryInput(testCase) ==
  CASE testCase = "empty-input" ->
    [fileCount |-> 0, fileIdBytes |-> 0,
     visibleCharacter |-> FALSE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "at-limits" ->
    [fileCount |-> MaxBillFiles, fileIdBytes |-> MaxBillFileIdBytes,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "too-many-files" ->
    [fileCount |-> MaxBillFiles + 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "too-many-lines" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "overlong-file-id" ->
    [fileCount |-> 1, fileIdBytes |-> MaxBillFileIdBytes + 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "blank-file-id" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> FALSE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "control-file-id" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> TRUE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "incomplete-file" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "empty-file" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "duplicate-source-row" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> TRUE]
    [] testCase = "substituted-input" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "missing-required-field" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "adapter-failure" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "missing-file" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> FALSE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "unreadable-file" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> FALSE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "unauthenticated-empty-file" ->
    [fileCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     candidateLines |-> BoundaryCandidateLines(testCase), ingestedLines |-> BoundaryIngestedLines(testCase),
     allFilesObserved |-> TRUE, allFilesReadable |-> TRUE,
     sourceAuthenticated |-> FALSE, duplicateSourceRow |-> FALSE]
BoundaryFileIdValid(input) ==
  input.fileIdBytes > 0 /\ input.fileIdBytes <= MaxBillFileIdBytes /\ input.visibleCharacter /\ ~input.controlCharacter
BoundaryFileCountValid(input) == input.fileCount > 0 /\ input.fileCount <= MaxBillFiles
BoundaryInputLineCount(input) ==
  BoundaryLineCount(input.candidateLines, Len(input.candidateLines))
BoundaryIngestedLineCountForInput(input) ==
  BoundaryLineCount(input.ingestedLines, Len(input.ingestedLines))
BoundaryLineCountValid(input) ==
  BoundaryInputLineCount(input) <= MaxBillLines
BoundaryLineWeightsValid(lines) == \A i \in 1..Len(lines) : lines[i][2] > 0
HasDuplicateWeightedSourceRows(lines) ==
  \E i, j \in 1..Len(lines) : i < j /\ lines[i][1].source_row_identity = lines[j][1].source_row_identity
BoundaryCombinedIngestAndPreflightResult(input) ==
  IF input.fileCount = 0 THEN "EmptyInput"
  ELSE IF ~BoundaryLineWeightsValid(input.candidateLines)
     \/ ~BoundaryLineWeightsValid(input.ingestedLines)
     \/ BoundaryInputLineCount(input) # BoundaryIngestedLineCountForInput(input)
  THEN "IncompleteFile"
  ELSE IF \E i \in 1..Len(input.ingestedLines) : input.ingestedLines[i][1].amount_state = "missing" THEN "MissingRequiredField"
  ELSE IF \E i \in 1..Len(input.ingestedLines) : input.ingestedLines[i][1].amount_state = "invalid" THEN "AdapterFailure"
  ELSE IF HasDuplicateWeightedSourceRows(input.ingestedLines) THEN "DuplicateSourceRow"
  ELSE IF ~input.allFilesObserved \/ ~input.allFilesReadable THEN "IncompleteFile"
  ELSE IF Len(input.candidateLines) = 0 /\ ~input.sourceAuthenticated THEN "UnauthenticatedEmptyFile"
  ELSE "Accepted"
BoundaryReconcileExportOutcome(testCase) ==
  LET input == BoundaryInput(testCase)
      ingestion == BoundaryCombinedIngestAndPreflightResult(input)
  IN IF input.fileCount = 0 THEN "EmptyInput"
     ELSE IF BoundaryInputLineCount(input) > MaxBillLines THEN "TooManyLines"
     ELSE IF ingestion # "Accepted" THEN ingestion
     ELSE IF ~BoundaryFileCountValid(input) THEN "TooManyFiles"
     ELSE IF input.fileIdBytes > MaxBillFileIdBytes THEN "FileIdTooLong"
     ELSE IF input.fileIdBytes = 0 \/ ~input.visibleCharacter THEN "InvalidFileId"
     ELSE IF input.controlCharacter THEN "FileIdControlCharacter"
     ELSE IF ~input.allFilesObserved \/ ~input.allFilesReadable THEN "IncompleteFile"
     ELSE IF input.sourceAuthenticated THEN "AdmittedWithManifestSourceIdentity"
     ELSE "AdmittedWithoutManifestSourceIdentity"
BoundaryValidationFixtureOutcome(input) ==
  IF BoundaryInputLineCount(input) > MaxBillLines THEN "TooManyLines"
  ELSE IF input.fileCount = 0 THEN "EmptyInput"
  ELSE IF input.fileCount > MaxBillFiles THEN "TooManyFiles"
  ELSE IF input.fileIdBytes > MaxBillFileIdBytes THEN "FileIdTooLong"
  ELSE IF input.fileIdBytes = 0 \/ ~input.visibleCharacter THEN "InvalidFileId"
  ELSE IF input.controlCharacter THEN "FileIdControlCharacter"
  ELSE IF BoundaryCombinedIngestAndPreflightResult(input) = "IncompleteFile" THEN "IncompleteFile"
  ELSE IF BoundaryCombinedIngestAndPreflightResult(input) = "MissingRequiredField" THEN "MissingRequiredField"
  ELSE IF BoundaryCombinedIngestAndPreflightResult(input) = "AdapterFailure" THEN "AdapterFailure"
  ELSE IF BoundaryCombinedIngestAndPreflightResult(input) = "UnauthenticatedEmptyFile" THEN "UnauthenticatedEmptyFile"
  ELSE IF ~input.allFilesObserved \/ ~input.allFilesReadable THEN "IncompleteFile"
  ELSE IF ~BoundaryLineCountValid(input) THEN "TooManyLines"
  ELSE IF BoundaryCombinedIngestAndPreflightResult(input) = "DuplicateSourceRow" THEN "DuplicateSourceRow"
  ELSE IF input.sourceAuthenticated THEN "AdmittedWithManifestSourceIdentity"
  ELSE "AdmittedWithoutManifestSourceIdentity"

VARIABLES phase, incomingFileIds, incomingRows, stagedRows, publishedRows, publishedGroups,
          publishedFileIds, publishedTotal, priorAcceptedFileIds, priorAcceptedAtRetry,
          evidence, outcome, resultCharges, resultCredits, resultTotal, duplicateRejected,
          priorCallSucceeded, duplicateWasRejected, retryWithPriorAndFresh,
          independentCallPending, independentCallSucceeded, independentCallPriorIds,
          independentCallFileIds, independentCallResultTotal, boundaryState
vars == <<phase, incomingFileIds, incomingRows, stagedRows, publishedRows, publishedGroups,
          publishedFileIds, publishedTotal, priorAcceptedFileIds, priorAcceptedAtRetry,
          evidence, outcome, resultCharges, resultCredits, resultTotal, duplicateRejected,
          priorCallSucceeded, duplicateWasRejected, retryWithPriorAndFresh,
          independentCallPending, independentCallSucceeded, independentCallPriorIds,
          independentCallFileIds, independentCallResultTotal, boundaryState>>
Init ==
  /\ Scenario \in Scenarios
  /\ phase = "received"
  /\ incomingFileIds = <<InitialFileId>>
  /\ incomingRows = RowsFor(Scenario)
  /\ stagedRows = <<>>
  /\ publishedRows = <<>>
  /\ publishedGroups = {}
  /\ publishedFileIds = {}
  /\ publishedTotal = ZeroAmounts
  /\ priorAcceptedFileIds = {}
  /\ priorAcceptedAtRetry = {}
  /\ evidence = "unverified"
  /\ outcome = "none"
  /\ resultCharges = NoAmounts
  /\ resultCredits = NoAmounts
  /\ resultTotal = NoAmounts
  /\ duplicateRejected = FALSE
  /\ priorCallSucceeded = FALSE
  /\ duplicateWasRejected = FALSE
  /\ retryWithPriorAndFresh = FALSE
  /\ independentCallPending = FALSE
  /\ independentCallSucceeded = FALSE
  /\ independentCallPriorIds = {}
  /\ independentCallFileIds = <<>>
  /\ independentCallResultTotal = NoAmounts
  /\ boundaryState = [index |-> 0, results |-> <<>>, preflightResult |-> "none"]
ValidateNewFile ==
  /\ Scenario # "bounds"
  /\ phase = "received"
  /\ ~HasDuplicateExportContent(BatchExports(incomingFileIds, incomingRows))
  /\ BatchSourceValidationResult(incomingFileIds, BatchExports(incomingFileIds, incomingRows)) = "Accepted"
  /\ Len(incomingRows) <= 24
  /\ ValidBatch(incomingRows)
  /\ phase' = "validated"
  /\ stagedRows' = incomingRows
  /\ evidence' = "independent-source-export-not-provided"
  /\ UNCHANGED <<incomingFileIds, incomingRows, publishedRows, publishedGroups, publishedFileIds,
                  publishedTotal, priorAcceptedFileIds, priorAcceptedAtRetry, outcome,
                  resultCharges, resultCredits, resultTotal, duplicateRejected,
                  priorCallSucceeded, duplicateWasRejected, retryWithPriorAndFresh,
                  independentCallPending, independentCallSucceeded,
                  independentCallPriorIds, independentCallFileIds,
                  independentCallResultTotal, boundaryState>>
CommitValidatedFile ==
  /\ phase = "validated"
  /\ evidence = "independent-source-export-not-provided"
  /\ ~HasDuplicateExportContent(BatchExports(incomingFileIds, incomingRows))
  /\ BatchSourceValidationResult(incomingFileIds, BatchExports(incomingFileIds, incomingRows)) = "Accepted"
  /\ stagedRows = incomingRows
  /\ BatchFitsModelScaledTotal(stagedRows)
  /\ phase' = "published"
  /\ publishedRows' = stagedRows
  /\ publishedGroups' = ExpectedGroupTotals(stagedRows)
  /\ publishedFileIds' = {incomingFileIds[i] : i \in 1..Len(incomingFileIds)}
  /\ publishedTotal' = SignedTotals(stagedRows)
  /\ priorAcceptedFileIds' = {incomingFileIds[i] : i \in 1..Len(incomingFileIds)}
  /\ evidence' = "independent-source-export-not-provided"
  /\ outcome' = "success"
  /\ resultCharges' = ChargeTotals(stagedRows)
  /\ resultCredits' = CreditTotals(stagedRows)
  /\ resultTotal' = SignedTotals(stagedRows)
  /\ duplicateRejected' = FALSE
  /\ independentCallSucceeded' = IF independentCallPending THEN TRUE ELSE independentCallSucceeded
  /\ priorCallSucceeded' = (Scenario \in {"failure", "checksum-failure"})
  /\ independentCallPending' = FALSE
  /\ independentCallResultTotal' =
       IF independentCallPending THEN SignedTotals(stagedRows)
       ELSE independentCallResultTotal
  /\ priorAcceptedAtRetry' =
       IF independentCallPending THEN priorAcceptedFileIds ELSE priorAcceptedAtRetry
  /\ UNCHANGED <<incomingFileIds, incomingRows, stagedRows, evidence,
                  duplicateWasRejected, retryWithPriorAndFresh,
                  independentCallPriorIds, independentCallFileIds,
                  boundaryState>>
PrepareIndependentCall ==
  /\ Scenario = "failure"
  /\ phase = "published"
  /\ outcome = "success"
  /\ incomingFileIds = <<InitialFileId>>
  /\ incomingRows = HappyRows
  /\ priorCallSucceeded
  /\ ~independentCallPending
  /\ ~independentCallSucceeded
  /\ phase' = "received"
  /\ stagedRows' = <<>>
  /\ publishedRows' = <<>>
  /\ publishedGroups' = {}
  /\ publishedFileIds' = {}
  /\ publishedTotal' = ZeroAmounts
  /\ evidence' = "unverified"
  /\ outcome' = "none"
  /\ resultCharges' = NoAmounts
  /\ resultCredits' = NoAmounts
  /\ resultTotal' = NoAmounts
  /\ duplicateRejected' = FALSE
  /\ independentCallPending' = TRUE
  /\ independentCallPriorIds' = {}
  /\ independentCallFileIds' = incomingFileIds
  /\ independentCallResultTotal' = NoAmounts
  /\ priorAcceptedAtRetry' = priorAcceptedFileIds
  /\ priorAcceptedFileIds' = priorAcceptedFileIds
  /\ UNCHANGED <<incomingFileIds, incomingRows,
                  priorCallSucceeded, duplicateWasRejected,
                  retryWithPriorAndFresh, independentCallSucceeded, boundaryState>>
PrepareDuplicateChecksumBatch ==
  /\ Scenario = "checksum-failure"
  /\ phase = "published"
  /\ outcome = "success"
  /\ incomingFileIds = <<InitialFileId>>
  /\ incomingRows = HappyRows
  /\ priorCallSucceeded
  /\ ~duplicateRejected
  /\ phase' = "received"
  /\ incomingFileIds' = <<InitialFileId, FileB>>
  /\ stagedRows' = <<>>
  /\ publishedRows' = <<>>
  /\ publishedGroups' = {}
  /\ publishedFileIds' = {}
  /\ publishedTotal' = ZeroAmounts
  /\ evidence' = "unverified"
  /\ outcome' = "none"
  /\ resultCharges' = NoAmounts
  /\ resultCredits' = NoAmounts
  /\ resultTotal' = NoAmounts
  /\ duplicateRejected' = FALSE
  /\ priorAcceptedFileIds' = {}
  /\ UNCHANGED <<incomingRows, priorAcceptedAtRetry, priorCallSucceeded,
                  duplicateWasRejected, retryWithPriorAndFresh,
                  independentCallPending, independentCallSucceeded,
                  independentCallPriorIds, independentCallFileIds,
                  independentCallResultTotal, boundaryState>>
PrepareDuplicateBatch ==
  /\ Scenario = "failure"
  /\ phase = "published"
  /\ incomingFileIds = <<InitialFileId>>
  /\ incomingRows = HappyRows
  /\ priorCallSucceeded
  /\ priorAcceptedFileIds = {InitialFileId}
  /\ independentCallSucceeded
  /\ phase' = "received"
    /\ incomingFileIds' = <<InitialFileId, InitialFileId>>
    /\ ~duplicateWasRejected
    /\ incomingRows' = DuplicateFileRows
  /\ stagedRows' = <<>>
  /\ publishedRows' = <<>>
  /\ publishedGroups' = {}
  /\ publishedFileIds' = {}
  /\ publishedTotal' = ZeroAmounts
  /\ evidence' = "unverified"
  /\ outcome' = "none"
  /\ resultCharges' = NoAmounts
  /\ resultCredits' = NoAmounts
  /\ resultTotal' = NoAmounts
  /\ duplicateRejected' = FALSE
  /\ priorAcceptedFileIds' = {}
  /\ retryWithPriorAndFresh' = FALSE
  /\ priorCallSucceeded' = priorCallSucceeded
  /\ UNCHANGED <<duplicateWasRejected,
                  independentCallPending, independentCallSucceeded, independentCallPriorIds,
                  independentCallFileIds, independentCallResultTotal,
                  priorAcceptedAtRetry, boundaryState>>
PrepareFreshRetry ==
  /\ Scenario = "failure"
  /\ phase = "rejected"
  /\ duplicateRejected
  /\ priorCallSucceeded
  /\ duplicateWasRejected
  /\ ~retryWithPriorAndFresh
  /\ priorAcceptedAtRetry = {InitialFileId}
  /\ independentCallFileIds = <<InitialFileId>>
  /\ phase' = "received"
    /\ incomingFileIds' = <<InitialFileId, FileB>>
    /\ incomingRows' = RetryRows
  /\ stagedRows' = <<>>
  /\ publishedRows' = <<>>
  /\ publishedGroups' = {}
  /\ publishedFileIds' = {}
  /\ publishedTotal' = ZeroAmounts
  /\ evidence' = "unverified"
  /\ outcome' = "none"
  /\ resultCharges' = NoAmounts
  /\ resultCredits' = NoAmounts
  /\ resultTotal' = NoAmounts
  /\ duplicateRejected' = FALSE
  /\ priorAcceptedFileIds' = {}
  /\ retryWithPriorAndFresh' = TRUE
  /\ priorCallSucceeded' = priorCallSucceeded
  /\ UNCHANGED <<duplicateWasRejected, independentCallPending,
                  independentCallSucceeded, independentCallPriorIds,
                  independentCallFileIds, independentCallResultTotal,
                  priorAcceptedAtRetry, boundaryState>>
RejectOverflowBatch ==
  /\ Scenario = "overflow"
  /\ phase = "validated"
  /\ ~BatchFitsModelScaledTotal(stagedRows)
  /\ phase' = "rejected"
  /\ stagedRows' = <<>>
  /\ evidence' = "rejected"
  /\ outcome' = "rejected"
  /\ resultCharges' = NoAmounts
  /\ resultCredits' = NoAmounts
  /\ resultTotal' = NoAmounts
  /\ duplicateRejected' = FALSE
  /\ UNCHANGED <<incomingFileIds, incomingRows, publishedRows, publishedGroups, publishedFileIds,
                  publishedTotal, priorAcceptedFileIds, priorAcceptedAtRetry,
                  priorCallSucceeded, duplicateWasRejected, retryWithPriorAndFresh,
                  independentCallPending, independentCallSucceeded,
                  independentCallPriorIds, independentCallFileIds,
                  independentCallResultTotal, boundaryState>>
RejectDuplicateBatch ==
  /\ Scenario \in {"failure", "checksum-failure"}
  /\ phase = "received"
  /\ BatchSourceValidationResult(incomingFileIds, BatchExports(incomingFileIds, incomingRows)) # "Accepted"
  /\ phase' = "rejected"
  /\ stagedRows' = <<>>
  /\ evidence' = "rejected"
  /\ outcome' = "rejected"
  /\ resultCharges' = NoAmounts
  /\ resultCredits' = NoAmounts
  /\ resultTotal' = NoAmounts
  /\ duplicateRejected' = TRUE
  /\ duplicateWasRejected' = TRUE
  /\ UNCHANGED <<incomingFileIds, incomingRows, publishedRows, publishedGroups, publishedFileIds,
                  publishedTotal, priorAcceptedFileIds, priorAcceptedAtRetry, priorCallSucceeded,
                  retryWithPriorAndFresh, independentCallPending, independentCallSucceeded,
                  independentCallPriorIds, independentCallFileIds, independentCallResultTotal, boundaryState>>
BoundaryValidationStep ==
  /\ Scenario = "bounds"
  /\ boundaryState.index < Len(BoundaryCases)
  /\ LET testIndex == boundaryState.index + 1
         testCase == BoundaryCases[testIndex]
     IN /\ boundaryState' =
          [index |-> testIndex,
           results |-> Append(boundaryState.results,
                              <<testCase, BoundaryValidationFixtureOutcome(BoundaryInput(testCase))>>),
           preflightResult |-> IF testCase = "incomplete-file"
                                THEN BoundaryCombinedIngestAndPreflightResult(BoundaryInput(testCase))
                                ELSE boundaryState.preflightResult]
        /\ IF BoundaryReconcileExportOutcome(testCase) \in {"Accepted", "AdmittedWithoutManifestSourceIdentity", "AdmittedWithManifestSourceIdentity"}
             THEN UNCHANGED <<phase, evidence, outcome>>
             ELSE /\ phase' = "rejected"
                  /\ evidence' = "rejected"
                  /\ outcome' = "rejected"
  /\ UNCHANGED <<incomingFileIds, incomingRows, stagedRows, publishedRows,
                  publishedGroups, publishedFileIds, publishedTotal,
                  priorAcceptedFileIds, priorAcceptedAtRetry,
                  resultCharges, resultCredits, resultTotal, duplicateRejected,
                  priorCallSucceeded, duplicateWasRejected, retryWithPriorAndFresh,
                  independentCallPending, independentCallSucceeded,
                  independentCallPriorIds, independentCallFileIds,
                  independentCallResultTotal>>
Terminal == /\ phase \in {"published", "rejected"} /\ UNCHANGED vars
Next == ValidateNewFile \/ CommitValidatedFile \/ PrepareIndependentCall \/ PrepareDuplicateBatch \/ PrepareDuplicateChecksumBatch \/ RejectDuplicateBatch \/ PrepareFreshRetry \/ RejectOverflowBatch \/ BoundaryValidationStep \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ Scenario \in Scenarios
  /\ ValidBatch(incomingRows)
  /\ phase \in {"received", "validated", "published", "rejected"}
  /\ incomingFileIds \in Seq({FileA, FileB, FileC})
  /\ Len(incomingFileIds) \in 1..3
  /\ Len(stagedRows) \in 0..15
  /\ Len(publishedRows) \in 0..14
  /\ publishedFileIds \subseteq {FileA, FileB}
  /\ publishedTotal \in [CurrencyDomain -> (-5 * ModelMoneyScale)..(20 * ModelMoneyScale)]
  /\ evidence \in {"unverified", "independent-source-export-not-provided", "rejected"}
  /\ outcome \in {"none", "success", "rejected"}
  /\ resultCharges \in [CurrencyDomain -> (((-5 * ModelMoneyScale)..(20 * ModelMoneyScale)) \cup {NoAmount})]
  /\ resultCredits \in [CurrencyDomain -> (((-5 * ModelMoneyScale)..(18 * ModelMoneyScale)) \cup {NoAmount})]
  /\ resultTotal \in [CurrencyDomain -> (((-5 * ModelMoneyScale)..(18 * ModelMoneyScale)) \cup {NoAmount})]
  /\ duplicateRejected \in BOOLEAN
  /\ priorCallSucceeded \in BOOLEAN
  /\ duplicateWasRejected \in BOOLEAN
  /\ retryWithPriorAndFresh \in BOOLEAN
  /\ independentCallPending \in BOOLEAN
  /\ independentCallSucceeded \in BOOLEAN
  /\ independentCallPriorIds \subseteq {FileA, FileB}
  /\ independentCallFileIds \in Seq({FileA, FileB})
  /\ Len(independentCallFileIds) \in 0..2
  /\ independentCallResultTotal \in [CurrencyDomain -> (((-5 * ModelMoneyScale)..(18 * ModelMoneyScale)) \cup {NoAmount})]
  /\ BoundaryReconcileExportOutcome("at-limits") = "AdmittedWithoutManifestSourceIdentity"
  /\ BoundaryReconcileExportOutcome("incomplete-file") = "IncompleteFile"
  /\ (Scenario # "bounds" => boundaryState.index = 0)
  /\ boundaryState.index \in 0..Len(BoundaryCases)
  /\ boundaryState.results \in Seq({<<BoundaryCases[i], BoundaryExpectedResults[i][2]>> : i \in 1..Len(BoundaryCases)})
  /\ Len(boundaryState.results) = boundaryState.index
  /\ boundaryState.preflightResult \in {"none", "IncompleteFile"}
  /\ (Scenario = "bounds" => incomingRows = HappyRows)
  /\ (Scenario = "happy" => Len(incomingRows) = 13)
  /\ (Scenario = "amount" => incomingRows = AmountVariantRows)
  /\ (Scenario = "edge" => Len(incomingRows) = 2)
  /\ (Scenario = "overflow" => incomingRows = OverflowRows)
  /\ (Scenario = "failure" => incomingRows \in {HappyRows, DuplicateFileRows, RetryRows})
  /\ (Scenario = "checksum-failure" => incomingRows = HappyRows)
  /\ (Scenario = "happy" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "amount" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "edge" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "overflow" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "bounds" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "failure" => incomingFileIds \in {<<InitialFileId>>, <<InitialFileId, FileB>>, <<InitialFileId, InitialFileId>>})
  /\ (Scenario = "checksum-failure" => incomingFileIds \in {<<InitialFileId>>, <<InitialFileId, FileB>>})
  /\ (outcome = "none" => resultCharges = NoAmounts /\ resultCredits = NoAmounts /\ resultTotal = NoAmounts)
  /\ (outcome = "success" => phase = "published" /\ resultCharges = ChargeTotals(publishedRows) /\ resultCredits = CreditTotals(publishedRows) /\ resultTotal = SignedTotals(publishedRows))
  /\ (outcome = "rejected" => phase = "rejected" /\ resultCharges = NoAmounts /\ resultCredits = NoAmounts /\ resultTotal = NoAmounts)
  /\ (publishedRows # <<>> => publishedGroups = ExpectedGroupTotals(publishedRows))
  /\ (publishedRows = <<>> => publishedGroups = {})
  /\ (outcome = "success" => publishedFileIds # {})
  /\ (outcome # "success" => publishedFileIds = {})
  /\ (evidence \in {"unverified", "rejected"} => outcome # "success")
  /\ (duplicateRejected => outcome = "rejected" /\ phase = "rejected" /\ stagedRows = <<>> /\ publishedFileIds = {} /\ publishedRows = <<>> /\ publishedGroups = {} /\ publishedTotal = ZeroAmounts)
  /\ (priorCallSucceeded /\ ~independentCallPending /\ ~retryWithPriorAndFresh => phase # "validated")
  /\ (independentCallSucceeded => independentCallPriorIds = {})
  /\ (retryWithPriorAndFresh => priorAcceptedAtRetry = {InitialFileId})
  /\ (Scenario = "overflow" /\ outcome = "success" => BatchFitsModelScaledTotal(publishedRows))
  /\ (boundaryState.index >= 8 /\ Scenario = "bounds" => phase = "rejected" /\ outcome = "rejected")
  /\ (boundaryState.index >= 1 /\ Scenario = "bounds" => boundaryState.results = SubSeq(BoundaryExpectedResults, 1, boundaryState.index))
  /\ (independentCallPending => phase \in {"received", "validated"} /\ outcome = "none")
  /\ (independentCallSucceeded => independentCallFileIds = <<InitialFileId>>)
  /\ (priorCallSucceeded => publishedFileIds \subseteq priorAcceptedFileIds \cup {FileA, FileB})
  /\ (Scenario \notin {"failure", "checksum-failure"} => ~priorCallSucceeded /\ ~duplicateWasRejected /\ ~retryWithPriorAndFresh /\ ~independentCallPending /\ ~independentCallSucceeded /\ ~duplicateRejected)
TypeInvariant == TypeOK
PublicationConservesRows == (outcome = "success" => publishedRows = RowsPublishedFor(Scenario, publishedFileIds))
PublishedRowsPreserveBillingKey == (outcome = "success" => \A i \in 1..Len(publishedRows) : BillingKey(publishedRows[i]) = BillingKey(RowsPublishedFor(Scenario, publishedFileIds)[i]))
PublishedRowsPreserveGroupIdentity == (outcome = "success" => \A i \in 1..Len(publishedRows) : GroupIdentity(publishedRows[i]) = GroupIdentity(RowsPublishedFor(Scenario, publishedFileIds)[i]))
PublishedRowsPreserveFullIdentity == (outcome = "success" => \A i \in 1..Len(publishedRows) : FullIdentity(publishedRows[i]) = FullIdentity(RowsPublishedFor(Scenario, publishedFileIds)[i]))
PublishedGroupTotalsConserveAmounts == (outcome = "success" => publishedGroups = ExpectedGroupTotals(publishedRows))
PublishedGroupIdentitiesAreDistinct == (outcome = "success" => Cardinality(publishedGroups) = Cardinality(ExpectedIdentitySet(publishedRows)))
PublishedGroupAmountsMatchEachFullKey == (outcome = "success" => \A identity \in ExpectedIdentitySet(publishedRows) : <<identity, ExpectedIdentityTotal(publishedRows, identity)>> \in publishedGroups)
PublishedKeyDimensionsHaveExactTotals == (outcome = "success" => \A i \in 1..Len(KeyDimensionRows) : FullIdentity(KeyDimensionRows[i]) \in ExpectedIdentitySet(publishedRows) => <<FullIdentity(KeyDimensionRows[i]), ExpectedIdentityTotal(publishedRows, FullIdentity(KeyDimensionRows[i]))>> \in publishedGroups)
PublicationRowsAndGroupsStaySynchronized == (outcome = "success" => publishedRows # <<>> /\ publishedGroups = ExpectedGroupTotals(publishedRows))
ResultOnlyForAdmittedCalculation ==
  outcome = "success" =>
    /\ evidence = "independent-source-export-not-provided"
    /\ BatchFitsModelScaledTotal(publishedRows)
    /\ resultTotal = SignedTotals(publishedRows)
    /\ \A currency \in CurrencyDomain :
         resultTotal[currency] = resultCharges[currency] + resultCredits[currency]
NoUnverifiedPublication == (evidence \in {"unverified", "rejected"} => outcome # "success") /\ (outcome = "success" => evidence = "independent-source-export-not-provided")
CurrencyTotalsReconcileIndependently ==
  outcome = "success" =>
    /\ resultTotal = SignedTotals(publishedRows)
    /\ \A currency \in CurrencyDomain :
         resultTotal[currency] = resultCharges[currency] + resultCredits[currency]
PublishedSignedTotalsMatchPublishedRows == (outcome = "success" => publishedTotal = SignedTotals(publishedRows))
SuccessfulBatchFitsModelScaledTotal == (outcome = "success" => BatchFitsModelScaledTotal(publishedRows))
PublishedAmountVariantTotalsMatchEvidence ==
  outcome = "success" /\ Scenario = "amount" =>
    /\ resultTotal["USD"] = 16 * ModelMoneyScale
    /\ <<FullIdentity(AmountVariantCharge), 6 * ModelMoneyScale>> \in publishedGroups
AmountArithmeticTotalsMatchRoundedEvidence ==
  outcome = "success" /\ Scenario = "amount" =>
    /\ resultCharges = ChargeTotals(publishedRows)
    /\ resultCredits = CreditTotals(publishedRows)
    /\ resultTotal = SignedTotals(publishedRows)
    /\ resultCharges["USD"] = 18 * ModelMoneyScale
    /\ resultCredits["USD"] = -2 * ModelMoneyScale
    /\ resultTotal["USD"] = 16 * ModelMoneyScale
ModelArithmeticFits(value) ==
  -MaxModelIntermediateMagnitude <= value
    /\ value <= MaxModelIntermediateMagnitude
ArithmeticTailRows == [i \in 1..24 |->
    CASE i = 16 -> OverflowUnit
      [] i = 17 -> Credit
      [] i = 18 -> APICall
      [] i = 24 -> CurrencyVariant
      [] OTHER -> [Charge EXCEPT !.amount = 0]]
ArithmeticTailRowsCounted ==
  /\ ChargeTotal(ArithmeticTailRows, "USD") = 3 * ModelMoneyScale + 1
  /\ CreditTotal(ArithmeticTailRows, "USD") = -2 * ModelMoneyScale
  /\ SignedTotal(ArithmeticTailRows, "USD") = ModelMoneyScale + 1
  /\ APIChargeTotal(ArithmeticTailRows, "USD") = 3 * ModelMoneyScale
  /\ ChargeTotal(ArithmeticTailRows, "EUR") = ModelMoneyScale
  /\ SignedTotal(ArithmeticTailRows, "EUR") = ModelMoneyScale
  /\ GroupChargeTotal(ArithmeticTailRows, FullIdentity(Charge)) = 1
  /\ GroupCreditTotal(ArithmeticTailRows, FullIdentity(Charge)) = -2 * ModelMoneyScale
  /\ ExpectedIdentityTotal(ArithmeticTailRows, FullIdentity(Charge)) = 1 - 2 * ModelMoneyScale
  /\ GroupChargeTotal(ArithmeticTailRows, FullIdentity(APICall)) = 3 * ModelMoneyScale

ScaledArithmeticAbstraction ==
  /\ ArithmeticTailRowsCounted
  /\ ModelMoneyScale = 1000
  /\ MinModelScaledUnits = -19999
  /\ MaxModelScaledUnits = 19999
  /\ MaxTlcSafeInteger > MaxModelIntermediateMagnitude
  /\ ChargeTotal(OverflowRows, "USD") = ModelArithmeticLimit
  /\ CreditTotal(OverflowRows, "USD") = -ModelArithmeticLimit
  /\ ChargeTotal(OverflowRows, "USD") > MaxModelScaledUnits
  /\ CreditTotal(OverflowRows, "USD") < MinModelScaledUnits
  /\ CheckedModelSum(MaxModelScaledUnits, 1) = <<"overflow", 0>>
  /\ CheckedModelSum(MinModelScaledUnits, -1) = <<"overflow", 0>>
  /\ CheckedModelSum(MaxModelScaledUnits, MaxModelScaledUnits) = <<"overflow", 0>>
  /\ CheckedModelSum(MinModelScaledUnits, MinModelScaledUnits) = <<"overflow", 0>>
  /\ CheckedModelSum(MaxModelScaledUnits - 1, 1) = <<"ok", MaxModelScaledUnits>>
  /\ CheckedModelSum(MinModelScaledUnits + 1, -1) = <<"ok", MinModelScaledUnits>>
  /\ ModelArithmeticFits(ChargeTotal(OverflowRows, "USD"))
  /\ ModelArithmeticFits(CreditTotal(OverflowRows, "USD"))
  /\ ModelArithmeticFits(SignedTotal(OverflowRows, "USD"))
  /\ ~BatchFitsModelScaledTotal(OverflowRows)
BoundaryValidationMatchesContract ==
  boundaryState.index = Len(BoundaryCases) => boundaryState.results = BoundaryExpectedResults
BoundaryThresholdsAndErrorsAreDistinct ==
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("empty-input")) = "EmptyInput"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("at-limits")) = "AdmittedWithoutManifestSourceIdentity"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("too-many-files")) = "TooManyFiles"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("too-many-lines")) = "TooManyLines"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("overlong-file-id")) = "FileIdTooLong"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("blank-file-id")) = "InvalidFileId"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("control-file-id")) = "FileIdControlCharacter"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("incomplete-file")) = "IncompleteFile"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("empty-file")) = "AdmittedWithManifestSourceIdentity"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("duplicate-source-row")) = "DuplicateSourceRow"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("substituted-input")) = "AdmittedWithoutManifestSourceIdentity"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("missing-required-field")) = "MissingRequiredField"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("adapter-failure")) = "AdapterFailure"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("missing-file")) = "IncompleteFile"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("unreadable-file")) = "IncompleteFile"
  /\ BoundaryValidationFixtureOutcome(BoundaryInput("unauthenticated-empty-file")) = "UnauthenticatedEmptyFile"
BoundaryValidationDoesNotPublish == Scenario = "bounds" => /\ stagedRows = <<>> /\ publishedFileIds = {} /\ publishedRows = <<>> /\ publishedGroups = {} /\ publishedTotal = ZeroAmounts /\ resultCharges = NoAmounts /\ resultCredits = NoAmounts /\ resultTotal = NoAmounts
BoundaryIncompleteIngestionIsRejected == Scenario = "bounds" /\ boundaryState.index >= 8 => phase = "rejected" /\ evidence = "rejected" /\ outcome = "rejected"
BoundarySameLengthSubstitutionIsUnqualified == (Scenario = "bounds" /\ boundaryState.index >= 11) => BoundaryReconcileExportOutcome("substituted-input") = "AdmittedWithoutManifestSourceIdentity" /\ boundaryState.results[11] = BoundaryExpectedResults[11]
BoundaryInvalidRowsAreRejected == (Scenario = "bounds" /\ boundaryState.index >= 12) => BoundaryReconcileExportOutcome("missing-required-field") = "MissingRequiredField" /\ BoundaryReconcileExportOutcome("adapter-failure") = "AdapterFailure"
PlainEmptyCandidateCanReachPreflight(input) ==
  /\ BoundaryFileIdValid(input)
  /\ input.fileCount = 1
  /\ input.allFilesObserved
  /\ input.allFilesReadable
  /\ ~input.sourceAuthenticated
  /\ BoundaryInputLineCount(input) = 0
  /\ BoundaryIngestedLineCountForInput(input) = 0
BoundaryPlainEmptyFileStagesAreDistinct ==
  /\ PlainEmptyCandidateCanReachPreflight(BoundaryInput("unauthenticated-empty-file"))
  /\ BoundaryReconcileExportOutcome("unauthenticated-empty-file") = "UnauthenticatedEmptyFile"
  /\ BoundaryReconcileExportOutcome("empty-file") = "AdmittedWithManifestSourceIdentity"
BoundaryEvidenceFailuresWitness ==
  /\ BoundaryPlainEmptyFileStagesAreDistinct
  /\ BoundaryReconcileExportOutcome("empty-input") = "EmptyInput"
  /\ BoundaryReconcileExportOutcome("incomplete-file") = "IncompleteFile"
  /\ BoundaryInputLineCount(BoundaryInput("incomplete-file")) = 3
  /\ BoundaryIngestedLineCountForInput(BoundaryInput("incomplete-file")) = 2
  /\ BoundaryReconcileExportOutcome("duplicate-source-row") = "DuplicateSourceRow"
  /\ BoundaryReconcileExportOutcome("empty-file") = "AdmittedWithManifestSourceIdentity"
  /\ BoundaryReconcileExportOutcome("missing-file") = "IncompleteFile"
  /\ BoundaryReconcileExportOutcome("unreadable-file") = "IncompleteFile"
  /\ BoundaryReconcileExportOutcome("unauthenticated-empty-file") = "UnauthenticatedEmptyFile"
BoundarySameLengthCandidateIsExplicitlyUnqualified ==
  /\ BoundaryReconcileExportOutcome("substituted-input") = "AdmittedWithoutManifestSourceIdentity"
  /\ BoundarySourceQualification("substituted-input") = "independent-source-export-not-provided"
  /\ BoundaryInputLineCount(BoundaryInput("substituted-input")) = 2
  /\ BoundaryInputLineCount(BoundaryInput("substituted-input")) =
       BoundaryIngestedLineCountForInput(BoundaryInput("substituted-input"))
  /\ Len(BoundaryCandidateRows("substituted-input")) = 2
  /\ BoundaryCandidateRows("substituted-input") # BoundaryIngestedRows("substituted-input")
BoundaryAdapterFailureWitness ==
  /\ BoundaryReconcileExportOutcome("adapter-failure") = "AdapterFailure"
  /\ BoundaryReconcileExportOutcome("missing-required-field") = "MissingRequiredField"
BoundaryMissingRequiredFieldWitness ==
  /\ BoundaryReconcileExportOutcome("missing-required-field") = "MissingRequiredField"
BoundaryDuplicateSourceRowWitness ==
  /\ BoundaryReconcileExportOutcome("duplicate-source-row") = "DuplicateSourceRow"
  /\ HasDuplicateWeightedSourceRows(BoundaryIngestedLines("duplicate-source-row"))
BoundaryRepeatedFileIdWitness ==
  /\ HasDuplicateFileIds(<<"same-path", "same-path">>)
  /\ SourceExportA # ChangedSourceExportA
  /\ BatchSourceValidationResult(<<"same-path", "same-path">>, <<SourceExportA, ChangedSourceExportA>>) = "DuplicateFileId"
ReachedBoundaryRepeatedFileIdWitness ==
  Scenario = "bounds"
  /\ boundaryState.index = Len(BoundaryCases)
  /\ BoundaryRepeatedFileIdWitness
NotReachedBoundaryRepeatedFileIdWitness == ~ReachedBoundaryRepeatedFileIdWitness
RepeatedFileIdRejectionWitness ==
  /\ Scenario = "failure"
  /\ priorCallSucceeded
  /\ priorAcceptedAtRetry = {InitialFileId}
  /\ duplicateWasRejected
  /\ duplicateRejected
  /\ incomingFileIds = <<InitialFileId, InitialFileId>>
  /\ HasDuplicateFileIds(incomingFileIds)
  /\ incomingRows = DuplicateFileRows
  /\ incomingRows # HappyRows
  /\ BatchSourceValidationResult(incomingFileIds, BatchExports(incomingFileIds, incomingRows)) = "DuplicateFileId"
  /\ phase = "rejected"
  /\ outcome = "rejected"
  /\ evidence = "rejected"
  /\ stagedRows = <<>>
  /\ publishedRows = <<>>
  /\ publishedGroups = {}
  /\ publishedFileIds = {}
  /\ publishedTotal = ZeroAmounts
  /\ resultCharges = NoAmounts
  /\ resultCredits = NoAmounts
  /\ resultTotal = NoAmounts
RepeatedFileIdRejectionConservesPublication ==
  duplicateRejected /\ Scenario = "failure" => RepeatedFileIdRejectionWitness
ChecksumDuplicateRejectionWitness ==
  /\ Scenario = "checksum-failure"
  /\ priorCallSucceeded
  /\ incomingFileIds = <<InitialFileId, FileB>>
  /\ ~HasDuplicateFileIds(incomingFileIds)
  /\ SourceExportA # ChangedSourceExportA
  /\ HasDuplicateExportContent(<<SourceExportA, SourceExportA>>)
  /\ BatchExports(incomingFileIds, incomingRows) = DuplicateExports
  /\ HasDuplicateExportContent(BatchExports(incomingFileIds, incomingRows))
  /\ BatchSourceValidationResult(incomingFileIds, BatchExports(incomingFileIds, incomingRows)) = "DuplicateSourceChecksum"
  /\ duplicateRejected
  /\ phase = "rejected"
  /\ outcome = "rejected"
  /\ evidence = "rejected"
  /\ stagedRows = <<>>
  /\ publishedRows = <<>>
  /\ publishedGroups = {}
  /\ publishedFileIds = {}
  /\ publishedTotal = ZeroAmounts
  /\ resultCharges = NoAmounts
  /\ resultCredits = NoAmounts
  /\ resultTotal = NoAmounts
ChecksumDuplicateRejectionConservesPublication ==
  duplicateRejected /\ Scenario = "checksum-failure" => ChecksumDuplicateRejectionWitness
ChecksumDuplicateRejectionIsRejected ==
  duplicateRejected /\ Scenario = "checksum-failure" =>
    BatchSourceValidationResult(incomingFileIds, BatchExports(incomingFileIds, incomingRows))
      = "DuplicateSourceChecksum"
DuplicateChecksumBatchCannotValidate ==
  HasDuplicateExportContent(BatchExports(incomingFileIds, incomingRows))
    => phase \notin {"validated", "published"}
ReachedChecksumDuplicateRejection == ChecksumDuplicateRejectionWitness
NotReachedChecksumDuplicateRejection == ~ReachedChecksumDuplicateRejection
ReachedRepeatedFileIdRejection == RepeatedFileIdRejectionWitness
NotReachedRepeatedFileIdRejection == ~ReachedRepeatedFileIdRejection
BoundaryDuplicateChecksumWitness ==
  /\ ~HasDuplicateFileIds(<<"first-name", "retry-name">>)
  /\ SourceExportA # ChangedSourceExportA
  /\ HasDuplicateExportContent(DuplicateExports)
  /\ BatchSourceValidationResult(<<"first-name", "retry-name">>, DuplicateExports) = "DuplicateSourceChecksum"
PublishedCurrencyTotalsMatchFixture ==
  outcome = "success" /\ Scenario = "happy" =>
    /\ resultCharges = ChargeTotals(publishedRows)
    /\ resultCredits = CreditTotals(publishedRows)
    /\ resultTotal = SignedTotals(publishedRows)
    /\ resultTotal["USD"] = 15 * ModelMoneyScale
    /\ resultTotal["EUR"] = ModelMoneyScale
ReachedHappy ==
  /\ Scenario = "happy"
  /\ outcome = "success"
  /\ evidence = "independent-source-export-not-provided"
  /\ publishedRows = HappyRows
  /\ publishedFileIds = {InitialFileId}
  /\ Cardinality(publishedGroups) = 10
  /\ publishedTotal["USD"] = 15 * ModelMoneyScale
  /\ resultCharges["USD"] = 17 * ModelMoneyScale
  /\ resultCredits["USD"] = -2 * ModelMoneyScale
  /\ resultTotal["USD"] = 15 * ModelMoneyScale
  /\ resultTotal["EUR"] = ModelMoneyScale
  /\ PublishedCurrencyTotalsMatchFixture
NotReachedHappy == ~ReachedHappy
ReachedAmountVariant ==
  /\ Scenario = "amount"
  /\ phase = "published"
  /\ outcome = "success"
  /\ publishedRows = AmountVariantRows
  /\ publishedTotal["USD"] = 16 * ModelMoneyScale
  /\ resultCharges["USD"] = 18 * ModelMoneyScale
  /\ resultCredits["USD"] = -2 * ModelMoneyScale
  /\ resultTotal["USD"] = 16 * ModelMoneyScale
  /\ resultTotal["EUR"] = ModelMoneyScale
  /\ publishedGroups = ExpectedGroupTotals(AmountVariantRows)
  /\ <<FullIdentity(AmountVariantCharge), 6 * ModelMoneyScale>> \in publishedGroups
NotReachedAmountVariant == ~ReachedAmountVariant
ReachedFailure == Scenario = "failure" /\ duplicateRejected /\ duplicateWasRejected /\ priorCallSucceeded /\ independentCallSucceeded /\ independentCallResultTotal = SignedTotals(HappyRows) /\ priorAcceptedAtRetry = {InitialFileId} /\ incomingFileIds = <<InitialFileId, InitialFileId>> /\ HasDuplicateFileIds(incomingFileIds) /\ incomingRows = DuplicateFileRows /\ BatchSourceValidationResult(incomingFileIds, BatchExports(incomingFileIds, incomingRows)) = "DuplicateFileId" /\ phase = "rejected" /\ outcome = "rejected" /\ publishedRows = <<>> /\ publishedFileIds = {} /\ resultTotal = NoAmounts
NotReachedFailure == ~ReachedFailure
ReachedDuplicateRejection == Scenario = "failure" /\ duplicateRejected /\ phase = "rejected" /\ outcome = "rejected" /\ resultTotal = NoAmounts /\ incomingFileIds = <<InitialFileId, InitialFileId>> /\ incomingRows = DuplicateFileRows
NotReachedDuplicateRejection == ~ReachedDuplicateRejection
ReachedIndependentCall == Scenario = "failure" /\ independentCallSucceeded /\ independentCallFileIds = <<InitialFileId>> /\ independentCallResultTotal = SignedTotals(HappyRows)
NotReachedIndependentCall == ~ReachedIndependentCall
IndependentCallWasAcceptedPerInvocation == independentCallSucceeded => independentCallPriorIds = {}
DuplicateBatchDoesNotRepublish == duplicateRejected => outcome = "rejected" /\ publishedRows = <<>> /\ publishedGroups = {} /\ publishedFileIds = {}
DuplicateBatchUsesRepeatedIdWithChangedContent == duplicateRejected => incomingFileIds = <<InitialFileId, InitialFileId>> /\ incomingRows = DuplicateFileRows /\ incomingRows # HappyRows
DuplicateIdsAreRepeatedWithinCurrentBatch == duplicateRejected => HasDuplicateFileIds(incomingFileIds)
CurrentBatchDuplicateCannotSucceed == duplicateRejected => phase = "rejected" /\ outcome = "rejected"
RetryIncludesPreviouslyAcceptedAndFreshIds == retryWithPriorAndFresh => incomingFileIds = <<InitialFileId, FileB>>
FreshRetryIgnoresPriorInvocationAcceptance == retryWithPriorAndFresh => priorAcceptedAtRetry = {InitialFileId}
FreshRetryAddsPreviouslyAcceptedFileAgain == retryWithPriorAndFresh /\ outcome = "success" => InitialFileId \in publishedFileIds
RetryClearsPriorPublicationUntilNewCommit == retryWithPriorAndFresh => (phase \in {"received", "validated"} /\ outcome = "none" /\ publishedRows = <<>>) \/ (phase = "published" /\ outcome = "success")
ReachedEdge == Scenario = "edge" /\ outcome = "success" /\ evidence = "independent-source-export-not-provided" /\ publishedRows = <<EdgeCharge, EdgeCredit>> /\ publishedGroups = ExpectedGroupTotals(<<EdgeCharge, EdgeCredit>>) /\ publishedTotal["USD"] = 0 /\ resultCharges["USD"] = ModelMoneyScale /\ resultCredits["USD"] = -ModelMoneyScale /\ resultTotal["USD"] = 0
NotReachedEdge == ~ReachedEdge
PublishedEdgeSignedSplitReconciles ==
  Scenario = "edge" /\ outcome = "success" =>
    /\ publishedRows = <<EdgeCharge, EdgeCredit>>
    /\ publishedTotal = SignedTotals(<<EdgeCharge, EdgeCredit>>)
    /\ resultCharges = ChargeTotals(<<EdgeCharge, EdgeCredit>>)
    /\ resultCredits = CreditTotals(<<EdgeCharge, EdgeCredit>>)
    /\ resultTotal = SignedTotals(<<EdgeCharge, EdgeCredit>>)
ReachedOverflow == Scenario = "overflow" /\ phase = "rejected" /\ outcome = "rejected" /\ stagedRows = <<>> /\ publishedRows = <<>> /\ publishedGroups = {} /\ publishedFileIds = {} /\ resultTotal = NoAmounts
NotReachedOverflow == ~ReachedOverflow
OverflowIsRejectedWithoutPublication ==
  Scenario = "overflow" =>
    /\ outcome # "success"
    /\ (phase = "rejected" =>
         stagedRows = <<>>
         /\ publishedRows = <<>>
         /\ publishedGroups = {}
         /\ publishedFileIds = {}
         /\ publishedTotal = ZeroAmounts
         /\ resultCharges = NoAmounts
         /\ resultCredits = NoAmounts
         /\ resultTotal = NoAmounts)
ReachedBoundaryWitness == Scenario = "bounds" /\ boundaryState.index = Len(BoundaryCases) /\ boundaryState.results = BoundaryExpectedResults
NotReachedBoundaryWitness == ~ReachedBoundaryWitness
ReachedBoundaryIncompleteIngestionWitness == Scenario = "bounds" /\ boundaryState.index >= 8 /\ BoundaryIncompleteIngestionIsRejected
NotReachedBoundaryIncompleteIngestionWitness == ~ReachedBoundaryIncompleteIngestionWitness
ReachedBoundaryEvidenceFailuresWitness == Scenario = "bounds" /\ boundaryState.index >= 10 /\ BoundaryEvidenceFailuresWitness
NotReachedBoundaryEvidenceFailuresWitness == ~ReachedBoundaryEvidenceFailuresWitness
ReachedBoundaryAdapterFailureWitness == Scenario = "bounds" /\ boundaryState.index >= Len(BoundaryCases) /\ BoundaryAdapterFailureWitness
NotReachedBoundaryAdapterFailureWitness == ~ReachedBoundaryAdapterFailureWitness
ReachedBoundarySourceEvidenceQualificationWitness == Scenario = "bounds" /\ boundaryState.index >= 11 /\ BoundarySameLengthCandidateIsExplicitlyUnqualified
NotReachedBoundarySourceEvidenceQualificationWitness == ~ReachedBoundarySourceEvidenceQualificationWitness
ReachedBoundaryMissingRequiredFieldWitness == Scenario = "bounds" /\ boundaryState.index >= 12 /\ BoundaryMissingRequiredFieldWitness
NotReachedBoundaryMissingRequiredFieldWitness == ~ReachedBoundaryMissingRequiredFieldWitness
ReachedBoundaryDuplicateSourceRowWitness == Scenario = "bounds" /\ boundaryState.index >= 10 /\ BoundaryDuplicateSourceRowWitness
NotReachedBoundaryDuplicateSourceRowWitness == ~ReachedBoundaryDuplicateSourceRowWitness
ReachedBoundaryDuplicateChecksumWitness == Scenario = "bounds" /\ boundaryState.index = Len(BoundaryCases) /\ BoundaryDuplicateChecksumWitness
NotReachedBoundaryDuplicateChecksumWitness == ~ReachedBoundaryDuplicateChecksumWitness
ReachedFreshRetry == Scenario = "failure" /\ retryWithPriorAndFresh /\ priorCallSucceeded /\ independentCallSucceeded /\ independentCallResultTotal = SignedTotals(HappyRows) /\ priorAcceptedAtRetry = {InitialFileId} /\ outcome = "success" /\ phase = "published" /\ incomingFileIds = <<InitialFileId, FileB>> /\ publishedFileIds = {InitialFileId, FileB} /\ publishedRows = RetryRows /\ BatchExports(incomingFileIds, incomingRows) = <<HappyRows, <<RetryFreshCharge>>>> /\ BatchSourceValidationResult(incomingFileIds, BatchExports(incomingFileIds, incomingRows)) = "Accepted" /\ publishedTotal["USD"] = 16 * ModelMoneyScale /\ publishedTotal["EUR"] = ModelMoneyScale /\ resultTotal["USD"] = 16 * ModelMoneyScale /\ resultTotal["EUR"] = ModelMoneyScale
NotReachedFreshRetryWitness == ~ReachedFreshRetry

ReachedAPIChargeWithoutResource ==
  /\ Scenario = "happy"
  /\ outcome = "success"
  /\ \E i \in 1..Len(publishedRows) :
       /\ publishedRows[i].usage = "APICall"
       /\ publishedRows[i].amount = 3 * ModelMoneyScale
       /\ publishedRows[i].resource_id = NoResource
       /\ <<FullIdentity(publishedRows[i]), 3 * ModelMoneyScale>> \in publishedGroups

PublishedAPIChargeWithoutResourceIsExact ==
  outcome = "success" /\ Scenario = "happy" =>
    /\ \E i \in 1..Len(publishedRows) :
         /\ publishedRows[i].usage = "APICall"
         /\ publishedRows[i].amount = 3 * ModelMoneyScale
         /\ publishedRows[i].resource_id = NoResource
    /\ APIChargeTotal(publishedRows, "USD") = 3 * ModelMoneyScale
    /\ resultCharges["USD"] = 17 * ModelMoneyScale

PublishedAPIChargeWithoutResourceBoundary ==
  outcome = "success" /\ Scenario = "happy" =>
    /\ \E i \in 1..Len(publishedRows) :
         publishedRows[i].usage = "APICall" /\ publishedRows[i].resource_id = NoResource
    /\ APIChargeTotal(publishedRows, "USD") = 3 * ModelMoneyScale

PublishedAPIChargeContributesExactly ==
  outcome = "success" /\ Scenario = "happy" =>
    /\ ChargeTotal(publishedRows, "USD") = 17 * ModelMoneyScale
    /\ APIChargeTotal(publishedRows, "USD") = 3 * ModelMoneyScale
    /\ resultTotal["USD"] = resultCharges["USD"] + resultCredits["USD"]


====
