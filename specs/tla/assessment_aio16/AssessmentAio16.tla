---------------- MODULE AssessmentAio16 ----------------
EXTENDS Naturals, Sequences

InputRecords == <<
    [code |-> "L-1", identityValid |-> TRUE, scope |-> "us-west-2", limitDigits |-> 5, limitScale |-> 2, usage |-> "known", usageDigits |-> 5, usageScale |-> 3, unit |-> "requests/second", unitValid |-> TRUE],
    [code |-> "L-1", identityValid |-> TRUE, scope |-> "us-west-2", limitDigits |-> 5, limitScale |-> 2, usage |-> "negative", usageDigits |-> 0, usageScale |-> 0, unit |-> "requests/second", unitValid |-> TRUE],
    [code |-> "L-1", identityValid |-> TRUE, scope |-> "us-west-2", limitDigits |-> 5, limitScale |-> 2, usage |-> "absent", usageDigits |-> 0, usageScale |-> 0, unit |-> "requests/second", unitValid |-> TRUE],
    [code |-> "L-1", identityValid |-> TRUE, scope |-> "global", limitDigits |-> 1, limitScale |-> 0, usage |-> "nonnumeric", usageDigits |-> 0, usageScale |-> 0, unit |-> "requests/second", unitValid |-> TRUE],
    [code |-> "L-1", identityValid |-> TRUE, scope |-> "us-west-2", limitDigits |-> 5, limitScale |-> 2, usage |-> "known", usageDigits |-> 6, usageScale |-> 7, unit |-> "requests/second", unitValid |-> TRUE],
    [code |-> "L-1", identityValid |-> TRUE, scope |-> "us-west-2", limitDigits |-> 5, limitScale |-> 2, usage |-> "known", usageDigits |-> 5, usageScale |-> 3, unit |-> "", unitValid |-> FALSE]
>>

VARIABLES phase, cursor, current, result, outputCode, outputScope, outputLimitDigits, outputLimitScale, outputUsage, outputUnit, sawValid
vars == <<phase, cursor, current, result, outputCode, outputScope, outputLimitDigits, outputLimitScale, outputUsage, outputUnit, sawValid>>

RecordValues == {InputRecords[i] : i \in 1..Len(InputRecords)}
NoCurrent == [present |-> FALSE, data |-> InputRecords[1]]
CurrentValues == { [present |-> TRUE, data |-> record] : record \in RecordValues }
CodeValues == {record.code : record \in RecordValues}
ScopeValues == {record.scope : record \in RecordValues}
UnitValues == {record.unit : record \in RecordValues}
NoQuantity == [present |-> FALSE, digits |-> 0, scale |-> 0]
LimitValues == { [present |-> TRUE, digits |-> record.limitDigits, scale |-> record.limitScale] : record \in RecordValues }
UsageValues == { [present |-> TRUE, kind |-> "known", digits |-> record.usageDigits, scale |-> record.usageScale] : record \in RecordValues }
NoUsage == [present |-> FALSE, kind |-> "none", digits |-> 0, scale |-> 0]
AbsentUsage == [present |-> FALSE, kind |-> "absent", digits |-> 0, scale |-> 0]

Init ==
    /\ phase = "load"
    /\ cursor = 1
    /\ current = NoCurrent
    /\ result = "none"
    /\ outputCode = "none"
    /\ outputScope = "none"
    /\ outputLimitDigits = 0
    /\ outputLimitScale = 0
    /\ outputUsage = NoUsage
    /\ outputUnit = "none"
    /\ sawValid = FALSE

Outcome(record) ==
    IF ~record.identityValid \/ ~record.unitValid THEN "rejected-unit"
    ELSE IF ~(record.limitDigits <= 38 /\ record.limitScale <= 6) THEN "rejected-limit"
    ELSE IF record.usage = "known" /\ (record.usageDigits > 38 \/ record.usageScale > 6) THEN "rejected-usage"
    ELSE IF record.usage = "known" THEN "known"
    ELSE IF record.usage = "absent" THEN "unknown"
    ELSE "rejected-usage"

Load ==
    /\ phase = "load"
    /\ cursor <= Len(InputRecords)
    /\ current' = [present |-> TRUE, data |-> InputRecords[cursor]]
    /\ phase' = "evaluate"
    /\ UNCHANGED <<cursor, result, outputCode, outputScope, outputLimitDigits, outputLimitScale, outputUsage, outputUnit, sawValid>>

EvaluateKnown ==
    /\ phase = "evaluate" /\ Outcome(current.data) = "known"
    /\ result' = "known"
    /\ outputCode' = current.data.code
    /\ outputScope' = current.data.scope
    /\ outputLimitDigits' = current.data.limitDigits
    /\ outputLimitScale' = current.data.limitScale
    /\ outputUsage' = [present |-> TRUE, kind |-> "known", digits |-> current.data.usageDigits, scale |-> current.data.usageScale]
    /\ outputUnit' = current.data.unit
    /\ phase' = IF cursor = Len(InputRecords) THEN "done" ELSE "load"
    /\ cursor' = cursor + 1
    /\ current' = current
    /\ sawValid' = TRUE

EvaluateUnknown ==
    /\ phase = "evaluate" /\ Outcome(current.data) = "unknown"
    /\ result' = "unknown"
    /\ outputCode' = current.data.code
    /\ outputScope' = current.data.scope
    /\ outputLimitDigits' = current.data.limitDigits
    /\ outputLimitScale' = current.data.limitScale
    /\ outputUsage' = [present |-> FALSE, kind |-> "absent", digits |-> 0, scale |-> 0]
    /\ outputUnit' = current.data.unit
    /\ phase' = IF cursor = Len(InputRecords) THEN "done" ELSE "load"
    /\ cursor' = cursor + 1
    /\ current' = current
    /\ sawValid' = TRUE

EvaluateRejected ==
    /\ phase = "evaluate" /\ Outcome(current.data) \notin {"known", "unknown"}
    /\ result' = "rejected"
    /\ outputCode' = "none"
    /\ outputScope' = "none"
    /\ outputLimitDigits' = 0
    /\ outputLimitScale' = 0
    /\ outputUsage' = [present |-> FALSE, kind |-> "none", digits |-> 0, scale |-> 0]
    /\ outputUnit' = "none"
    /\ phase' = IF cursor = Len(InputRecords) THEN "done" ELSE "load"
    /\ cursor' = cursor + 1
    /\ current' = current
    /\ sawValid' = sawValid

Next == Load \/ EvaluateKnown \/ EvaluateUnknown \/ EvaluateRejected \/ UNCHANGED vars
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"load", "evaluate", "done"}
    /\ cursor \in 1..(Len(InputRecords) + 1)
    /\ current \in {NoCurrent} \cup CurrentValues
    /\ result \in {"none", "known", "unknown", "rejected"}
    /\ outputCode \in {"none"} \cup CodeValues
    /\ outputScope \in {"none"} \cup ScopeValues
    /\ outputUnit \in {"none"} \cup UnitValues
    /\ outputLimitDigits \in 0..38 /\ outputLimitScale \in 0..6
    /\ outputUsage \in {NoUsage, AbsentUsage} \cup UsageValues
    /\ sawValid \in BOOLEAN

LimitPreserved == (phase \in {"load", "done"}) /\ result \in {"known", "unknown"} =>
    /\ outputLimitDigits = current.data.limitDigits
    /\ outputLimitScale = current.data.limitScale
KnownValuesPreserved == (phase \in {"load", "done"}) /\ result = "known" =>
    /\ outputUsage.present = TRUE
    /\ outputUsage.digits = current.data.usageDigits
    /\ outputUsage.scale = current.data.usageScale
UnknownIsNotZero == (phase \in {"load", "done"}) /\ result = "unknown" =>
    /\ outputUsage.present = FALSE
    /\ outputUsage.kind = "absent"
    /\ outputLimitDigits = 1 \/ outputLimitDigits = 5
NoStaleFailure == result = "rejected" =>
    /\ outputCode = "none"
    /\ outputScope = "none"
    /\ outputUnit = "none"
    /\ outputUsage.present = FALSE
    /\ outputLimitDigits = 0
    /\ outputLimitScale = 0
FailureAfterSuccess == result = "rejected" => sawValid
Terminal == phase = "done" => cursor = Len(InputRecords) + 1
NotReachedHappy == result # "known"
NotReachedFailure == result # "rejected"
NotReachedEdge == result # "unknown"

====
