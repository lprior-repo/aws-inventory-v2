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
Scenarios == {"happy", "failure", "edge", "overflow", "bounds", "amount"}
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
SourceExportA == <<Charge, Credit>>
ChangedSourceExportA == <<AmountVariantCharge, Credit>>
DuplicateExports == <<SourceExportA, SourceExportA>>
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
ChargeTotal(rows, currency) ==
  ChargeAmount(rows, 1, currency) + ChargeAmount(rows, 2, currency)
  + ChargeAmount(rows, 3, currency) + ChargeAmount(rows, 4, currency)
  + ChargeAmount(rows, 5, currency) + ChargeAmount(rows, 6, currency)
  + ChargeAmount(rows, 7, currency) + ChargeAmount(rows, 8, currency)
  + ChargeAmount(rows, 9, currency) + ChargeAmount(rows, 10, currency)
  + ChargeAmount(rows, 11, currency) + ChargeAmount(rows, 12, currency)
  + ChargeAmount(rows, 13, currency) + ChargeAmount(rows, 14, currency)
  + ChargeAmount(rows, 15, currency)
CreditTotal(rows, currency) ==
  CreditAmount(rows, 1, currency) + CreditAmount(rows, 2, currency)
  + CreditAmount(rows, 3, currency) + CreditAmount(rows, 4, currency)
  + CreditAmount(rows, 5, currency) + CreditAmount(rows, 6, currency)
  + CreditAmount(rows, 7, currency) + CreditAmount(rows, 8, currency)
  + CreditAmount(rows, 9, currency) + CreditAmount(rows, 10, currency)
  + CreditAmount(rows, 11, currency) + CreditAmount(rows, 12, currency)
  + CreditAmount(rows, 13, currency) + CreditAmount(rows, 14, currency)
  + CreditAmount(rows, 15, currency)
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
GroupCreditTotal(rows, identity) ==
  GroupCreditAmount(rows, 1, identity) + GroupCreditAmount(rows, 2, identity)
  + GroupCreditAmount(rows, 3, identity) + GroupCreditAmount(rows, 4, identity)
  + GroupCreditAmount(rows, 5, identity) + GroupCreditAmount(rows, 6, identity)
  + GroupCreditAmount(rows, 7, identity) + GroupCreditAmount(rows, 8, identity)
  + GroupCreditAmount(rows, 9, identity) + GroupCreditAmount(rows, 10, identity)
  + GroupCreditAmount(rows, 11, identity) + GroupCreditAmount(rows, 12, identity)
  + GroupCreditAmount(rows, 13, identity) + GroupCreditAmount(rows, 14, identity)
  + GroupCreditAmount(rows, 15, identity)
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
                   "substituted-input", "missing-required-field", "adapter-failure" >>
BoundaryExpectedResults == <<<<"empty-input", "EmptyInput">>,
     <<"at-limits", "AcceptedUnqualified">>, <<"too-many-files", "TooManyFiles">>,
     <<"too-many-lines", "TooManyLines">>,      <<"overlong-file-id", "FileIdTooLong">>,
     <<"blank-file-id", "InvalidFileId">>, <<"control-file-id", "FileIdControlCharacter">>,
     <<"incomplete-file", "IncompleteFile">>, <<"empty-file", "EmptyFile">>,
     <<"duplicate-source-row", "DuplicateSourceRow">>, <<"substituted-input", "AcceptedUnqualified">>,
     <<"missing-required-field", "MissingRequiredField">>, <<"adapter-failure", "AdapterFailure">>>>
BoundaryIngestedRows(testCase) ==
   CASE testCase = "incomplete-file" -> <<Charge, Credit>>
    [] testCase = "duplicate-source-row" -> <<Charge, Charge>>
    [] testCase = "substituted-input" -> <<Charge, ResourceVariant>>
    [] testCase = "missing-required-field" -> <<Charge, MissingAmountCharge>>
    [] testCase = "adapter-failure" -> <<Charge, InvalidAmountCharge>>
    [] testCase = "empty-file" -> <<>>
    [] OTHER -> HappyRows
BoundaryCandidateRows(testCase) ==
  CASE testCase = "incomplete-file" -> <<Charge, Credit, Unallocated>>
    [] OTHER -> BoundaryIngestedRows(testCase)
BoundaryCandidateLineCount(testCase, lineCount) == Len(BoundaryCandidateRows(testCase))
BoundaryIngestedLineCount(testCase, lineCount) == Len(BoundaryIngestedRows(testCase))
BoundarySourceQualification(testCase) == "independent-source-export-not-provided"
BoundaryInput(testCase) ==
  CASE testCase = "empty-input" ->
    [fileCount |-> 0, lineCount |-> 0, fileIdBytes |-> 0,
     visibleCharacter |-> FALSE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "at-limits" ->
    [fileCount |-> MaxBillFiles, lineCount |-> MaxBillLines, fileIdBytes |-> MaxBillFileIdBytes,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "too-many-files" ->
    [fileCount |-> MaxBillFiles + 1, lineCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "too-many-lines" ->
    [fileCount |-> 1, lineCount |-> MaxBillLines + 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "overlong-file-id" ->
    [fileCount |-> 1, lineCount |-> 1, fileIdBytes |-> MaxBillFileIdBytes + 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "blank-file-id" ->
    [fileCount |-> 1, lineCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> FALSE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "control-file-id" ->
    [fileCount |-> 1, lineCount |-> 1, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> TRUE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "incomplete-file" ->
    [fileCount |-> 1, lineCount |-> 3, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "empty-file" ->
    [fileCount |-> 1, lineCount |-> 0, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> FALSE, duplicateSourceRow |-> FALSE]
    [] testCase = "duplicate-source-row" ->
    [fileCount |-> 1, lineCount |-> 2, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> TRUE]
    [] testCase = "substituted-input" ->
    [fileCount |-> 1, lineCount |-> 2, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "missing-required-field" ->
    [fileCount |-> 1, lineCount |-> 2, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
    [] testCase = "adapter-failure" ->
    [fileCount |-> 1, lineCount |-> 2, fileIdBytes |-> 1,
     visibleCharacter |-> TRUE, controlCharacter |-> FALSE,
     ingestedRows |-> BoundaryIngestedRows(testCase), candidateLineCount |-> BoundaryCandidateLineCount(testCase, lineCount), ingestedLineCount |-> BoundaryIngestedLineCount(testCase, lineCount),
     allFilesNonempty |-> TRUE, duplicateSourceRow |-> FALSE]
BoundaryFileIdValid(input) ==
  input.fileIdBytes > 0 /\ input.fileIdBytes <= MaxBillFileIdBytes /\ input.visibleCharacter /\ ~input.controlCharacter
BoundaryFileCountValid(input) == input.fileCount > 0 /\ input.fileCount <= MaxBillFiles
BoundaryLineCountValid(input) == input.lineCount > 0 /\ input.lineCount <= MaxBillLines
BillFileIngestResult(input) ==
  IF input.lineCount # input.candidateLineCount \/ input.lineCount # input.ingestedLineCount THEN "IncompleteFile"
  ELSE IF \E i \in 1..Len(input.ingestedRows) : input.ingestedRows[i].amount_state = "missing" THEN "MissingRequiredField"
  ELSE IF \E i \in 1..Len(input.ingestedRows) : input.ingestedRows[i].amount_state = "invalid" THEN "AdapterFailure"
  ELSE IF HasDuplicateSourceRows(input.ingestedRows) THEN "DuplicateSourceRow"
  ELSE "Accepted"
BoundaryIngestResult(testCase) ==
  LET input == BoundaryInput(testCase)
      ingestion == BillFileIngestResult(input)
  IN IF ingestion # "Accepted" THEN ingestion
     ELSE IF input.fileCount = 0 THEN "EmptyInput"
     ELSE IF ~BoundaryFileCountValid(input) THEN "TooManyFiles"
     ELSE IF input.fileIdBytes > MaxBillFileIdBytes THEN "FileIdTooLong"
     ELSE IF input.fileIdBytes = 0 \/ ~input.visibleCharacter THEN "InvalidFileId"
     ELSE IF input.controlCharacter THEN "FileIdControlCharacter"
     ELSE IF ~input.allFilesNonempty THEN "EmptyFile"
     ELSE IF input.lineCount > MaxBillLines THEN "TooManyLines"
     ELSE "AcceptedUnqualified"
BoundaryValidationError(input) ==
  IF input.fileCount = 0 THEN "EmptyInput"
  ELSE IF input.fileCount > MaxBillFiles THEN "TooManyFiles"
  ELSE IF input.fileIdBytes > MaxBillFileIdBytes THEN "FileIdTooLong"
  ELSE IF input.fileIdBytes = 0 \/ ~input.visibleCharacter THEN "InvalidFileId"
  ELSE IF input.controlCharacter THEN "FileIdControlCharacter"
  ELSE IF BillFileIngestResult(input) = "IncompleteFile" THEN "IncompleteFile"
  ELSE IF BillFileIngestResult(input) = "MissingRequiredField" THEN "MissingRequiredField"
  ELSE IF BillFileIngestResult(input) = "AdapterFailure" THEN "AdapterFailure"
  ELSE IF ~input.allFilesNonempty THEN "EmptyFile"
  ELSE IF input.lineCount > MaxBillLines THEN "TooManyLines"
  ELSE IF BillFileIngestResult(input) = "DuplicateSourceRow" THEN "DuplicateSourceRow"
  ELSE "AcceptedUnqualified"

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
  /\ boundaryState = [index |-> 0, results |-> <<>>, ingestionResult |-> "none"]
ValidateNewFile ==
  /\ Scenario # "bounds"
  /\ phase = "received"
  /\ ~HasDuplicateFileIds(incomingFileIds)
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
  /\ ~HasDuplicateFileIds(incomingFileIds)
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
  /\ independentCallSucceeded' = independentCallSucceeded \/ independentCallPending
  /\ priorCallSucceeded' = TRUE
  /\ independentCallPending' = FALSE
  /\ independentCallResultTotal' =
       IF independentCallPending THEN SignedTotals(stagedRows)
       ELSE independentCallResultTotal
  /\ UNCHANGED <<incomingFileIds, incomingRows, stagedRows, evidence,
                  duplicateWasRejected, retryWithPriorAndFresh, independentCallSucceeded,
                  independentCallPriorIds, independentCallFileIds, priorAcceptedAtRetry,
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
  /\ priorAcceptedFileIds' = {}
  /\ UNCHANGED <<incomingFileIds, incomingRows,
                  priorCallSucceeded, duplicateWasRejected,
                  retryWithPriorAndFresh, independentCallSucceeded, boundaryState>>
PrepareDuplicateBatch ==
  /\ Scenario = "failure"
  /\ phase = "published"
  /\ incomingFileIds = <<InitialFileId>>
  /\ incomingRows = HappyRows
  /\ independentCallSucceeded
  /\ phase' = "received"
    /\ incomingFileIds' = <<InitialFileId, InitialFileId>>
    /\ priorCallSucceeded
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
  /\ UNCHANGED <<priorCallSucceeded, duplicateWasRejected,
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
  /\ UNCHANGED <<priorCallSucceeded, duplicateWasRejected, independentCallPending,
                  priorAcceptedAtRetry, independentCallSucceeded, independentCallPriorIds,
                  independentCallFileIds, independentCallResultTotal, boundaryState>>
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
  /\ Scenario = "failure"
  /\ phase = "received"
  /\ HasDuplicateFileIds(incomingFileIds)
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
                              <<testCase, BoundaryValidationError(BoundaryInput(testCase))>>),
           ingestionResult |-> IF testCase = "incomplete-file"
                                THEN BillFileIngestResult(BoundaryInput(testCase))
                                ELSE boundaryState.ingestionResult]
        /\ IF BoundaryIngestResult(testCase) \in {"Accepted", "AcceptedUnqualified"}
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
Next == ValidateNewFile \/ CommitValidatedFile \/ PrepareIndependentCall \/ PrepareDuplicateBatch \/ RejectDuplicateBatch \/ PrepareFreshRetry \/ RejectOverflowBatch \/ BoundaryValidationStep \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ Scenario \in Scenarios
  /\ ValidBatch(incomingRows)
  /\ phase \in {"received", "validated", "published", "rejected"}
  /\ incomingFileIds \in Seq({FileA, FileB, FileC})
  /\ Len(incomingFileIds) \in 1..3
  /\ Len(stagedRows) \in 0..15
  /\ Len(publishedRows) \in 0..14
  /\ publishedGroups \subseteq ExpectedGroupTotals(RowsFor(Scenario)) \/ Scenario = "failure"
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
  /\ independentCallResultTotal \in [CurrencyDomain -> (((-5 * ModelMoneyScale)..(18 * ModelMoneyScale)) \\cup {NoAmount})]
  /\ BoundaryIngestResult("at-limits") = "AcceptedUnqualified"
  /\ BoundaryIngestResult("incomplete-file") = "IncompleteFile"
  /\ (Scenario # "bounds" => boundaryState.index = 0)
  /\ boundaryState.index \in 0..Len(BoundaryCases)
  /\ boundaryState.results \in Seq({<<BoundaryCases[i], BoundaryExpectedResults[i][2]>> : i \in 1..Len(BoundaryCases)})
  /\ Len(boundaryState.results) = boundaryState.index
  /\ boundaryState.ingestionResult \in {"none", "IncompleteFile"}
  /\ (Scenario = "bounds" => incomingRows = HappyRows)
  /\ (Scenario = "happy" => Len(incomingRows) = 13)
  /\ (Scenario = "amount" => incomingRows = AmountVariantRows)
  /\ (Scenario = "edge" => Len(incomingRows) = 2)
  /\ (Scenario = "overflow" => incomingRows = OverflowRows)
  /\ (Scenario = "failure" => incomingRows \in {HappyRows, DuplicateFileRows, RetryRows})
  /\ (Scenario = "happy" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "amount" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "edge" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "overflow" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "bounds" => incomingFileIds = <<InitialFileId>>)
  /\ (Scenario = "failure" => incomingFileIds \in {<<InitialFileId>>, <<InitialFileId, FileB>>, <<InitialFileId, InitialFileId>>})
  /\ (outcome = "none" => resultCharges = NoAmounts /\ resultCredits = NoAmounts /\ resultTotal = NoAmounts)
  /\ (outcome = "success" => phase = "published" /\ resultCharges = ChargeTotals(publishedRows) /\ resultCredits = CreditTotals(publishedRows) /\ resultTotal = SignedTotals(publishedRows))
  /\ (outcome = "rejected" => phase = "rejected" /\ resultCharges = NoAmounts /\ resultCredits = NoAmounts /\ resultTotal = NoAmounts)
  /\ (publishedRows # <<>> => publishedGroups = ExpectedGroupTotals(publishedRows))
  /\ (publishedRows = <<>> => publishedGroups = {})
  /\ (outcome = "success" => publishedFileIds # {})
  /\ (outcome # "success" => publishedFileIds = {})
  /\ (evidence \in {"unverified", "rejected"} => outcome # "success")
  /\ (duplicateRejected => outcome = "rejected" /\ phase = "rejected" /\ stagedRows = <<>> /\ publishedFileIds = {} /\ publishedRows = <<>> /\ publishedGroups = {} /\ publishedTotal = ZeroAmounts)
  /\ (priorCallSucceeded => phase # "validated")
  /\ (independentCallSucceeded => independentCallPriorIds = {})
  /\ (retryWithPriorAndFresh => priorAcceptedAtRetry = {InitialFileId})
  /\ (Scenario = "overflow" /\ outcome = "success" => BatchFitsModelScaledTotal(publishedRows))
  /\ (boundaryState.index >= 8 /\ Scenario = "bounds" => phase = "rejected" /\ outcome = "rejected")
  /\ (boundaryState.index >= 1 /\ Scenario = "bounds" => boundaryState.results = SubSeq(BoundaryExpectedResults, 1, boundaryState.index))
  /\ (independentCallPending => phase = "received" /\ outcome = "none")
  /\ (independentCallSucceeded => independentCallFileIds = <<InitialFileId>>)
  /\ (priorCallSucceeded => publishedFileIds \subseteq priorAcceptedFileIds \cup {FileA, FileB})
  /\ (Scenario # "failure" => ~priorCallSucceeded /\ ~duplicateWasRejected /\ ~retryWithPriorAndFresh /\ ~independentCallPending /\ ~independentCallSucceeded /\ ~duplicateRejected)
TypeInvariant == TypeOK
PublicationConservesRows == (outcome = "success" => publishedRows = RowsPublishedFor(Scenario, publishedFileIds))
PublishedRowsPreserveBillingKey == (outcome = "success" => \A i \in 1..Len(publishedRows) : BillingKey(publishedRows[i]) = BillingKey(RowsPublishedFor(Scenario, publishedFileIds)[i]))
PublishedRowsPreserveGroupIdentity == (outcome = "success" => \A i \in 1..Len(publishedRows) : GroupIdentity(publishedRows[i]) = GroupIdentity(RowsPublishedFor(Scenario, publishedFileIds)[i]))
PublishedRowsPreserveFullIdentity == (outcome = "success" => \A i \in 1..Len(publishedRows) : FullIdentity(publishedRows[i]) = FullIdentity(RowsPublishedFor(Scenario, publishedFileIds)[i]))
PublishedGroupTotalsConserveAmounts == (outcome = "success" => publishedGroups = ExpectedGroupTotals(publishedRows))
PublishedGroupIdentitiesAreDistinct == (outcome = "success" => Cardinality(publishedGroups) = Cardinality(ExpectedIdentitySet(publishedRows)))
PublishedGroupAmountsMatchEachFullKey == (outcome = "success" => \A identity \in ExpectedIdentitySet(publishedRows) : <<identity, ExpectedIdentityTotal(publishedRows, identity)>> \in publishedGroups)
PublishedKeyDimensionsHaveExactTotals == (outcome = "success" => \A i \in 1..Len(KeyDimensionRows) : <<FullIdentity(KeyDimensionRows[i]), ExpectedIdentityTotal(publishedRows, FullIdentity(KeyDimensionRows[i]))>> \in publishedGroups)
PublicationRowsAndGroupsStaySynchronized == (outcome = "success" => publishedRows # <<>> /\ publishedGroups = ExpectedGroupTotals(publishedRows))
ResultOnlyForAdmittedCalculation == (outcome = "success" => evidence = "independent-source-export-not-provided" /\ BatchFitsModelScaledTotal(publishedRows) /\ resultTotal = resultCharges + resultCredits)
NoUnverifiedPublication == (evidence \in {"unverified", "rejected"} => outcome # "success") /\ (outcome = "success" => evidence = "independent-source-export-not-provided")
CurrencyTotalsReconcileIndependently == (outcome = "success" => resultTotal = SignedTotals(publishedRows) /\ \A currency \in CurrencyDomain : resultTotal[currency] = resultCharges[currency] + resultCredits[currency])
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
ScaledArithmeticAbstraction ==
  /\ ModelMoneyScale = 1000
  /\ MinModelScaledUnits = -19999
  /\ MaxModelScaledUnits = 19999
  /\ MaxTlcSafeInteger > ModelArithmeticLimit
  /\ -ModelArithmeticLimit > -MaxTlcSafeInteger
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
  /\ MaxModelIntermediateMagnitude < MaxTlcSafeInteger
  /\ \A currency \in CurrencyDomain :
       /\ ModelArithmeticFits(ChargeTotal(OverflowRows, currency))
       /\ ModelArithmeticFits(CreditTotal(OverflowRows, currency))
       /\ ModelArithmeticFits(SignedTotal(OverflowRows, currency))
  /\ \A identity \in ExpectedIdentitySet(OverflowRows) :
       /\ ModelArithmeticFits(GroupChargeTotal(OverflowRows, identity))
       /\ ModelArithmeticFits(GroupCreditTotal(OverflowRows, identity))
       /\ ModelArithmeticFits(GroupChargeTotal(OverflowRows, identity) + GroupCreditTotal(OverflowRows, identity))
  /\ BatchFitsModelScaledTotal(OverflowRows)
BoundaryValidationMatchesContract == boundaryState.index = Len(BoundaryCases) /\ boundaryState.results = BoundaryExpectedResults
BoundaryThresholdsAndErrorsAreDistinct ==
  /\ BoundaryValidationError(BoundaryInput("empty-input")) = "EmptyInput"
  /\ BoundaryValidationError(BoundaryInput("at-limits")) = "AcceptedUnqualified"
  /\ BoundaryValidationError(BoundaryInput("too-many-files")) = "TooManyFiles"
  /\ BoundaryValidationError(BoundaryInput("too-many-lines")) = "TooManyLines"
  /\ BoundaryValidationError(BoundaryInput("overlong-file-id")) = "FileIdTooLong"
  /\ BoundaryValidationError(BoundaryInput("blank-file-id")) = "InvalidFileId"
  /\ BoundaryValidationError(BoundaryInput("control-file-id")) = "FileIdControlCharacter"
  /\ BoundaryValidationError(BoundaryInput("incomplete-file")) = "IncompleteFile"
  /\ BoundaryValidationError(BoundaryInput("empty-file")) = "EmptyFile"
  /\ BoundaryValidationError(BoundaryInput("duplicate-source-row")) = "DuplicateSourceRow"
  /\ BoundaryValidationError(BoundaryInput("substituted-input")) = "AcceptedUnqualified"
  /\ BoundaryValidationError(BoundaryInput("missing-required-field")) = "MissingRequiredField"
  /\ BoundaryValidationError(BoundaryInput("adapter-failure")) = "AdapterFailure"
BoundaryValidationDoesNotPublish == Scenario = "bounds" => /\ stagedRows = <<>> /\ publishedFileIds = {} /\ publishedRows = <<>> /\ publishedGroups = {} /\ publishedTotal = ZeroAmounts /\ resultCharges = NoAmounts /\ resultCredits = NoAmounts /\ resultTotal = NoAmounts
BoundaryIncompleteIngestionIsRejected == (Scenario = "bounds" /\ boundaryState.index >= 8) => phase = "rejected" /\ evidence = "rejected" /\ outcome = "rejected"
BoundarySameLengthSubstitutionIsUnqualified == (Scenario = "bounds" /\ boundaryState.index >= 11) => BoundaryIngestResult("substituted-input") = "AcceptedUnqualified" /\ boundaryState.results[11] = BoundaryExpectedResults[11]
BoundaryInvalidRowsAreRejected == (Scenario = "bounds" /\ boundaryState.index >= 12) => BoundaryIngestResult("missing-required-field") = "MissingRequiredField" /\ BoundaryIngestResult("adapter-failure") = "AdapterFailure"
BoundaryEvidenceFailuresWitness ==
  /\ BoundaryIngestResult("empty-input") = "EmptyInput"
  /\ BoundaryIngestResult("incomplete-file") = "IncompleteFile"
  /\ BoundaryIngestResult("duplicate-source-row") = "DuplicateSourceRow"
  /\ BoundaryIngestResult("empty-file") = "EmptyFile"
BoundarySameLengthCandidateIsExplicitlyUnqualified ==
  /\ BoundaryIngestResult("substituted-input") = "AcceptedUnqualified"
  /\ BoundarySourceQualification("substituted-input") = "independent-source-export-not-provided"
  /\ BoundaryInput("substituted-input").lineCount = 2
  /\ BoundaryInput("substituted-input").candidateLineCount = 2
  /\ Len(BoundaryCandidateRows("substituted-input")) = 2
BoundaryAdapterFailureWitness ==
  /\ BoundaryIngestResult("adapter-failure") = "AdapterFailure"
  /\ BoundaryIngestResult("missing-required-field") = "MissingRequiredField"
BoundaryMissingRequiredFieldWitness ==
  /\ BoundaryIngestResult("missing-required-field") = "MissingRequiredField"
BoundaryDuplicateSourceRowWitness ==
  /\ BoundaryIngestResult("duplicate-source-row") = "DuplicateSourceRow"
  /\ HasDuplicateSourceRows(BoundaryIngestedRows("duplicate-source-row"))
BoundaryRepeatedFileIdWitness ==
  /\ HasDuplicateFileIds(<<"same-path", "same-path">>)
  /\ SourceExportA # ChangedSourceExportA
  /\ BatchSourceValidationResult(<<"same-path", "same-path">>, <<SourceExportA, ChangedSourceExportA>>) = "DuplicateFileId"
BoundaryDuplicateChecksumWitness ==
  /\ ~HasDuplicateFileIds(<<"first-name", "retry-name">>)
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
ReachedFailure == Scenario = "failure" /\ duplicateRejected /\ duplicateWasRejected /\ retryWithPriorAndFresh /\ phase = "rejected" /\ outcome = "rejected" /\ publishedRows = <<>> /\ publishedFileIds = {} /\ resultTotal = NoAmounts /\ priorAcceptedAtRetry = {InitialFileId}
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
FreshRetryAddsPreviouslyAcceptedFileAgain == retryWithPriorAndFresh => InitialFileId \in publishedFileIds
RetryClearsPriorPublicationUntilNewCommit == retryWithPriorAndFresh => (phase = "received" /\ outcome = "none" /\ publishedRows = <<>>) \/ (phase = "published" /\ outcome = "success")
ReachedEdge == Scenario = "edge" /\ outcome = "success" /\ evidence = "independent-source-export-not-provided" /\ publishedRows = <<EdgeCharge, EdgeCredit>> /\ publishedGroups = ExpectedGroupTotals(<<EdgeCharge, EdgeCredit>>) /\ publishedTotal["USD"] = 0 /\ resultCharges["USD"] = ModelMoneyScale /\ resultCredits["USD"] = -ModelMoneyScale /\ resultTotal["USD"] = 0
NotReachedEdge == ~ReachedEdge
ReachedOverflow == Scenario = "overflow" /\ phase = "rejected" /\ outcome = "rejected" /\ stagedRows = <<>> /\ publishedRows = <<>> /\ publishedGroups = {} /\ publishedFileIds = {} /\ resultTotal = NoAmounts
NotReachedOverflow == ~ReachedOverflow
ReachedBoundaryWitness == Scenario = "bounds" /\ boundaryState.index = Len(BoundaryCases) /\ boundaryState.results = BoundaryExpectedResults
NotReachedBoundaryWitness == ~ReachedBoundaryWitness
ReachedBoundaryIncompleteIngestionWitness == Scenario = "bounds" /\ boundaryState.index >= 8 /\ BoundaryIncompleteIngestionIsRejected
NotReachedBoundaryIncompleteIngestionWitness == ~ReachedBoundaryIncompleteIngestionWitness
ReachedBoundaryEvidenceFailuresWitness == Scenario = "bounds" /\ BoundaryEvidenceFailuresWitness
NotReachedBoundaryEvidenceFailuresWitness == ~ReachedBoundaryEvidenceFailuresWitness
ReachedBoundaryAdapterFailureWitness == Scenario = "bounds" /\ BoundaryAdapterFailureWitness
NotReachedBoundaryAdapterFailureWitness == ~ReachedBoundaryAdapterFailureWitness
ReachedBoundarySourceEvidenceQualificationWitness == Scenario = "bounds" /\ BoundarySameLengthCandidateIsExplicitlyUnqualified
NotReachedBoundarySourceEvidenceQualificationWitness == ~ReachedBoundarySourceEvidenceQualificationWitness
ReachedBoundaryMissingRequiredFieldWitness == Scenario = "bounds" /\ BoundaryMissingRequiredFieldWitness
NotReachedBoundaryMissingRequiredFieldWitness == ~ReachedBoundaryMissingRequiredFieldWitness
ReachedBoundaryDuplicateSourceRowWitness == Scenario = "bounds" /\ BoundaryDuplicateSourceRowWitness
NotReachedBoundaryDuplicateSourceRowWitness == ~ReachedBoundaryDuplicateSourceRowWitness
ReachedBoundaryRepeatedFileIdWitness == Scenario = "bounds" /\ boundaryState.index = Len(BoundaryCases) /\ BoundaryRepeatedFileIdWitness
NotReachedBoundaryRepeatedFileIdWitness == ~ReachedBoundaryRepeatedFileIdWitness
ReachedBoundaryDuplicateChecksumWitness == Scenario = "bounds" /\ boundaryState.index = Len(BoundaryCases) /\ BoundaryDuplicateChecksumWitness
NotReachedBoundaryDuplicateChecksumWitness == ~ReachedBoundaryDuplicateChecksumWitness
ReachedFreshRetry == Scenario = "failure" /\ retryWithPriorAndFresh /\ outcome = "success" /\ incomingFileIds = <<InitialFileId, FileB>> /\ publishedFileIds = {InitialFileId, FileB} /\ publishedRows = RetryRows /\ publishedTotal["USD"] = 17 * ModelMoneyScale /\ resultTotal["USD"] = 17 * ModelMoneyScale
NotReachedFreshRetryWitness == ~ReachedFreshRetry
ReachedPriorAndFreshRetry == ReachedFreshRetry /\ priorAcceptedAtRetry = {InitialFileId}
NotReachedPriorAndFreshRetryWitness == ~ReachedPriorAndFreshRetry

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
