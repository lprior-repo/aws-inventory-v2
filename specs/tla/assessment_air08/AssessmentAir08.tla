---- MODULE AssessmentAir08 ----
EXTENDS Integers, Sequences, FiniteSets

Scenarios == {"happy", "failure", "empty", "partial", "partial-empty", "unknown-empty", "partial-observed"}
Phases == {"ready", "fresh", "encoded", "consumed"}
SizePhases == {"ready", "success", "too-large", "rejected", "overflowing", "overflow-rejected", "recovery", "recovered"}
SizeRequests == {"exact", "oversized", "overflow", "recover"}
MAX_BYTES == 16
USIZE_MAX == 31
Header == "account,resource_type,resource_id,region,cost_micros,risk_score,coverage\r\n"

ResourceA == [account |-> "123456789012", kind |-> "AWS::EC2::Instance",
              id |-> "i-1", region |-> "us-east-1"]
ResourceB == [account |-> "123456789012", kind |-> "AWS::EC2::Instance",
              id |-> "disk,\"blue\"", region |-> "us-west-2"]
ResourceC == [account |-> "123456789012", kind |-> "AWS::EC2::Instance",
              id |-> "i-unknown", region |-> "us-east-1"]

CompleteRows ==
  <<[resource |-> ResourceB, cost |-> "", risk |-> "", section_status |-> "complete",
     eligibility |-> "eligible", observed |-> TRUE],
    [resource |-> ResourceA, cost |-> "", risk |-> "", section_status |-> "complete",
     eligibility |-> "eligible", observed |-> TRUE]>>
PartialRows ==
  <<[resource |-> ResourceA, cost |-> "", risk |-> "", section_status |-> "partial",
     eligibility |-> "eligible", observed |-> TRUE],
    [resource |-> ResourceC, cost |-> "", risk |-> "", section_status |-> "partial",
     eligibility |-> "unknown", observed |-> FALSE],
    [resource |-> [account |-> "123456789012", kind |-> "AWS::EC2::Instance",
                   id |-> "i-unobserved", region |-> "us-east-1"],
     cost |-> "", risk |-> "", section_status |-> "partial",
     eligibility |-> "eligible", observed |-> FALSE]>>
FailedRows == <<>>
EmptyRows == <<>>
PartialObservedRows ==
  <<[resource |-> ResourceA, cost |-> "", risk |-> "", section_status |-> "partial",
     eligibility |-> "eligible", observed |-> TRUE]>>
RowsDomain == {CompleteRows, PartialRows, FailedRows, EmptyRows, PartialObservedRows}

NeedsQuotes(value) ==
  value \in {"disk,\"blue\"", "acct,one", "AWS::Test\r\nThing",
             "=x,\"y\"", "us\"east", "雪\r\nnext", "\r1"}

EscapeQuotes(value) ==
  CASE value = "disk,\"blue\"" -> "disk,\"\"blue\"\""
    [] value = "=x,\"y\"" -> "=x,\"\"y\"\""
    [] value = "'=x,\"y\"" -> "'=x,\"\"y\"\""
    [] value = "us\"east" -> "us\"\"east"
    [] OTHER -> value

FormulaLike(value) ==
  value \in {"=x,\"y\"", "=1", "+1", "-1", "@SUM(1)",
             " =1", " =1", " =1", "\t1", "\r1"}

CsvField(value) ==
  LET protected == IF FormulaLike(value) THEN "'" \o value ELSE value
  IN IF NeedsQuotes(value)
     THEN "\"" \o EscapeQuotes(protected) \o "\""
     ELSE protected

ResourceCoverage(eligibility, observed) ==
  IF eligibility \in {"eligible", "default_resource"} /\ observed = TRUE
  THEN "complete"
  ELSE "unknown"

CsvRow(row) ==
  CsvField(row.resource.account) \o "," \o CsvField(row.resource.kind)
    \o "," \o CsvField(row.resource.id) \o "," \o CsvField(row.resource.region)
    \o "," \o row.cost \o "," \o row.risk \o ","
    \o ResourceCoverage(row.eligibility, row.observed) \o "\r\n"

RECURSIVE JoinRows(_, _)

SectionStatusRow(status) ==
  IF status = "complete" THEN "" ELSE ",,,,,," \o status \o "\r\n"
RowsCsv(rows, status) ==
  Header \o JoinRows(rows, 1) \o SectionStatusRow(status)
JoinRows(rows, index) ==
  IF index > Len(rows)
  THEN ""
  ELSE CsvRow(rows[index]) \o JoinRows(rows, index + 1)

GoodCsv == RowsCsv(CompleteRows, "complete")
FailedCsv == RowsCsv(FailedRows, "unavailable")
EmptyCsv == RowsCsv(EmptyRows, "complete")
PartialCsv == RowsCsv(PartialRows, "partial")
PartialEmptyCsv == RowsCsv(EmptyRows, "partial")
UnknownEmptyCsv == RowsCsv(EmptyRows, "unknown")
PartialObservedCsv == RowsCsv(PartialObservedRows, "partial")
SpecialRow == [resource |-> [account |-> "acct,one", kind |-> "AWS::Test\r\nThing",
                             id |-> "=x,\"y\"", region |-> "us\"east"],
               cost |-> "", risk |-> "", section_status |-> "partial",
               eligibility |-> "eligible", observed |-> TRUE]
SpecialCsv == RowsCsv(<<SpecialRow>>, "partial")

VARIABLES scenario, phase, rows, status, output, consumed,
          size_phase, size_request, returned_bytes
vars == <<scenario, phase, rows, status, output, consumed,
          size_phase, size_request, returned_bytes>>

TypeOK ==
  /\ scenario \in Scenarios
  /\ phase \in Phases
  /\ rows \in RowsDomain
  /\ status \in {"complete", "partial", "unavailable", "unknown"}
  /\ output \in {"", GoodCsv, FailedCsv, EmptyCsv, PartialCsv, PartialEmptyCsv, UnknownEmptyCsv, PartialObservedCsv, SpecialCsv}
  /\ consumed \in {"", GoodCsv, FailedCsv, EmptyCsv, PartialCsv, PartialEmptyCsv, UnknownEmptyCsv, PartialObservedCsv, SpecialCsv}
  /\ size_phase \in SizePhases
  /\ size_request \in SizeRequests
  /\ returned_bytes \in 0..MAX_BYTES

RowsPreserveExtent ==
  /\ Len(CompleteRows) = 2
  /\ Len(PartialRows) = 3
  /\ Len(FailedRows) = 0
  /\ Len(EmptyRows) = 0
  /\ Cardinality({CsvRow(CompleteRows[1]), CsvRow(CompleteRows[2])}) = 2
  /\ Cardinality({CsvRow(PartialRows[1]), CsvRow(PartialRows[2]), CsvRow(PartialRows[3])}) = 3
  /\ GoodCsv = Header \o CsvRow(CompleteRows[1]) \o CsvRow(CompleteRows[2])
  /\ PartialCsv = Header \o CsvRow(PartialRows[1]) \o CsvRow(PartialRows[2])
      \o CsvRow(PartialRows[3]) \o SectionStatusRow("partial")
  /\ PartialObservedCsv = Header \o CsvRow(PartialObservedRows[1])
      \o SectionStatusRow("partial")

PartialEmptyPreservesSectionStatus ==
  /\ PartialEmptyCsv = Header \o ",,,,,,partial\r\n"
  /\ PartialEmptyCsv # EmptyCsv

UnknownEmptyPreservesSectionStatus ==
  /\ UnknownEmptyCsv = Header \o ",,,,,,unknown\r\n"
  /\ UnknownEmptyCsv # EmptyCsv

CoverageIsNeverPromoted ==
  /\ FailedCsv # EmptyCsv
  /\ FailedCsv = Header \o ",,,,,,unavailable\r\n"
  /\ EmptyCsv = Header
  /\ ResourceCoverage(PartialRows[1].eligibility, PartialRows[1].observed) = "complete"
  /\ ResourceCoverage(PartialRows[2].eligibility, PartialRows[2].observed) = "unknown"
  /\ ResourceCoverage(PartialRows[3].eligibility, PartialRows[3].observed) = "unknown"
  /\ CsvField(ResourceCoverage(PartialRows[3].eligibility,
      PartialRows[3].observed)) = "unknown"
  /\ PartialRows[2].eligibility = "unknown"
  /\ PartialRows[2].observed = FALSE
  /\ CsvRow(PartialRows[2]) = "123456789012,AWS::EC2::Instance,i-unknown,us-east-1,,,unknown\r\n"
  /\ PartialRows[3].eligibility = "eligible"
  /\ PartialRows[3].observed = FALSE
  /\ CsvRow(PartialRows[3]) = "123456789012,AWS::EC2::Instance,i-unobserved,us-east-1,,,unknown\r\n"

RowCoverageIsEvidenceDriven ==
  /\ ResourceCoverage("eligible", TRUE) = "complete"
  /\ ResourceCoverage("eligible", FALSE) = "unknown"
  /\ ResourceCoverage("default_resource", TRUE) = "complete"
  /\ ResourceCoverage("default_resource", FALSE) = "unknown"
  /\ ResourceCoverage("unknown", TRUE) = "unknown"
  /\ ResourceCoverage("unknown", FALSE) = "unknown"
  /\ CsvField(ResourceCoverage("unknown", FALSE)) = "unknown"

CsvEscapingIsDeterministic ==
  /\ CsvField("disk,\"blue\"") = "\"disk,\"\"blue\"\"\""
  /\ CsvField("=x,\"y\"") = "\"'=x,\"\"y\"\"\""
  /\ CsvField("=1") = "'=1"
  /\ CsvField("+1") = "'+1"
  /\ CsvField("-1") = "'-1"
  /\ CsvField("@SUM(1)") = "'@SUM(1)"
  /\ CsvField(" =1") = "' =1"
  /\ CsvField(" =1") = "' =1"
  /\ CsvField(" =1") = "' =1"
  /\ CsvField("\t1") = "'\t1"
  /\ CsvField("\r1") = "\"'\r1\""
  /\ CsvField("雪\r\nnext") = "\"雪\r\nnext\""
  /\ SpecialCsv = Header \o "\"acct,one\",\"AWS::Test\r\nThing\",\"'=x,\"\"y\"\"\",\"us\"\"east\",,,complete\r\n"
      \o ",,,,,,partial\r\n"

SizeResult(request) ==
  CASE request = "exact" -> MAX_BYTES - 4
    [] request = "oversized" -> MAX_BYTES - 3
    [] request = "overflow" -> 1
    [] request = "recover" -> 5

AdditionAdmitted(existing, additional, limit) ==
  /\ existing <= USIZE_MAX
  /\ additional <= USIZE_MAX
  /\ existing + additional <= USIZE_MAX
  /\ existing + additional <= limit

SizeInvariant ==
  /\ returned_bytes <= MAX_BYTES
  /\ (size_phase = "success" => returned_bytes = MAX_BYTES)
  /\ (size_phase \in {"rejected", "overflow-rejected"} => returned_bytes = MAX_BYTES)
  /\ (size_phase = "recovered" => returned_bytes = 9)
  /\ ~AdditionAdmitted(USIZE_MAX, 1, USIZE_MAX)

Safety == TypeOK /\ RowsPreserveExtent /\ CoverageIsNeverPromoted
  /\ PartialEmptyPreservesSectionStatus /\ UnknownEmptyPreservesSectionStatus
  /\ RowCoverageIsEvidenceDriven
  /\ CsvEscapingIsDeterministic /\ SizeInvariant
  /\ (phase = "consumed" => consumed = RowsCsv(rows, status))

Init ==
  /\ scenario \in Scenarios
  /\ phase = "ready"
  /\ rows = EmptyRows
  /\ status = "complete"
  /\ output = ""
  /\ consumed = ""
  /\ size_phase = "ready"
  /\ size_request = "exact"
  /\ returned_bytes = 0

ReceiveGood ==
  /\ scenario = "happy" /\ phase = "ready"
  /\ rows' = CompleteRows /\ status' = "complete" /\ phase' = "fresh"
  /\ output' = "" /\ consumed' = ""
  /\ UNCHANGED <<scenario, size_phase, size_request, returned_bytes>>

ReceiveFailure ==
  /\ scenario = "failure" /\ phase = "ready"
  /\ rows' = FailedRows /\ status' = "unavailable" /\ phase' = "fresh"
  /\ output' = "" /\ consumed' = ""
  /\ UNCHANGED <<scenario, size_phase, size_request, returned_bytes>>

ReceiveEmpty ==
  /\ scenario = "empty" /\ phase = "ready"
  /\ rows' = EmptyRows /\ status' = "complete" /\ phase' = "fresh"
  /\ output' = "" /\ consumed' = ""
  /\ UNCHANGED <<scenario, size_phase, size_request, returned_bytes>>

ReceivePartial ==
  /\ scenario = "partial" /\ phase = "ready"
  /\ rows' = PartialRows /\ status' = "partial" /\ phase' = "fresh"
  /\ output' = "" /\ consumed' = ""
  /\ UNCHANGED <<scenario, size_phase, size_request, returned_bytes>>

ReceivePartialEmpty ==
  /\ scenario = "partial-empty" /\ phase = "ready"
  /\ rows' = EmptyRows /\ status' = "partial" /\ phase' = "fresh"
  /\ output' = "" /\ consumed' = ""
  /\ UNCHANGED <<scenario, size_phase, size_request, returned_bytes>>

ReceiveUnknownEmpty ==
  /\ scenario = "unknown-empty" /\ phase = "ready"
  /\ rows' = EmptyRows /\ status' = "unknown" /\ phase' = "fresh"
  /\ output' = "" /\ consumed' = ""
  /\ UNCHANGED <<scenario, size_phase, size_request, returned_bytes>>

ReceivePartialObserved ==
  /\ scenario = "partial-observed" /\ phase = "ready"
  /\ rows' = PartialObservedRows /\ status' = "partial" /\ phase' = "fresh"
  /\ output' = "" /\ consumed' = ""
  /\ UNCHANGED <<scenario, size_phase, size_request, returned_bytes>>

Encode ==
  /\ phase = "fresh"
  /\ output' = RowsCsv(rows, status) /\ phase' = "encoded"
  /\ UNCHANGED <<scenario, rows, status, consumed,
                 size_phase, size_request, returned_bytes>>

Consume ==
  /\ phase = "encoded"
  /\ consumed' = output /\ phase' = "consumed"
  /\ UNCHANGED <<scenario, rows, status, output,
                 size_phase, size_request, returned_bytes>>

SizeSuccess ==
  /\ size_phase = "ready" /\ size_request = "exact"
  /\ AdditionAdmitted(4, SizeResult(size_request), MAX_BYTES)
  /\ size_phase' = "success" /\ returned_bytes' = 4 + SizeResult(size_request)
  /\ UNCHANGED <<scenario, phase, rows, status, output, consumed, size_request>>

RequestTooLarge ==
  /\ size_phase = "success"
  /\ size_phase' = "too-large" /\ size_request' = "oversized"
  /\ UNCHANGED <<scenario, phase, rows, status, output, consumed, returned_bytes>>

RejectTooLarge ==
  /\ size_phase = "too-large" /\ size_request = "oversized"
  /\ ~AdditionAdmitted(4, SizeResult(size_request), MAX_BYTES)
  /\ size_phase' = "rejected"
  /\ UNCHANGED <<scenario, phase, rows, status, output, consumed, size_request, returned_bytes>>

RequestOverflow ==
  /\ size_phase = "rejected"
  /\ size_phase' = "overflowing" /\ size_request' = "overflow"
  /\ UNCHANGED <<scenario, phase, rows, status, output, consumed, returned_bytes>>

RejectOverflow ==
  /\ size_phase = "overflowing" /\ size_request = "overflow"
  /\ ~AdditionAdmitted(USIZE_MAX, SizeResult(size_request), USIZE_MAX)
  /\ size_phase' = "overflow-rejected"
  /\ UNCHANGED <<scenario, phase, rows, status, output, consumed, size_request, returned_bytes>>

RequestRecovery ==
  /\ size_phase = "overflow-rejected"
  /\ size_phase' = "recovery" /\ size_request' = "recover"
  /\ UNCHANGED <<scenario, phase, rows, status, output, consumed, returned_bytes>>

AcceptRecovery ==
  /\ size_phase = "recovery" /\ size_request = "recover"
  /\ AdditionAdmitted(4, SizeResult(size_request), MAX_BYTES)
  /\ size_phase' = "recovered" /\ returned_bytes' = 4 + SizeResult(size_request)
  /\ UNCHANGED <<scenario, phase, rows, status, output, consumed, size_request>>

Terminal ==
  /\ phase = "consumed" /\ size_phase = "recovered"
  /\ UNCHANGED vars

Next == ReceiveGood \/ ReceiveFailure \/ ReceiveEmpty \/ ReceivePartial \/ ReceivePartialEmpty
  \/ ReceiveUnknownEmpty \/ ReceivePartialObserved \/ Encode \/ Consume
  \/ SizeSuccess \/ RequestTooLarge \/ RejectTooLarge \/ RequestOverflow \/ RejectOverflow
  \/ RequestRecovery \/ AcceptRecovery \/ Terminal
Spec == Init /\ [][Next]_vars

HappyOutcome == scenario = "happy" /\ phase = "consumed" /\ consumed = GoodCsv
FailureOutcome == scenario = "failure" /\ phase = "consumed" /\ consumed = FailedCsv
EmptyOutcome == scenario = "empty" /\ phase = "consumed" /\ consumed = Header
PartialOutcome == scenario = "partial" /\ phase = "consumed" /\ consumed = PartialCsv
PartialObservedOutcome ==
  scenario = "partial-observed" /\ phase = "consumed" /\ consumed = PartialObservedCsv
NotReachedPartialObserved == ~PartialObservedOutcome
PartialEmptyOutcome == scenario = "partial-empty" /\ phase = "consumed" /\ consumed = PartialEmptyCsv
UnknownEmptyOutcome == scenario = "unknown-empty" /\ phase = "consumed" /\ consumed = UnknownEmptyCsv
NotReachedUnknownEmpty == ~UnknownEmptyOutcome
NotReachedPartialEmpty == ~PartialEmptyOutcome
NotReachedPartial == ~PartialOutcome
SizeRecoveryOutcome == size_phase = "recovered" /\ returned_bytes = 9
NotReachedSizeRecovery == ~SizeRecoveryOutcome
NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEmpty == ~EmptyOutcome
====
