---------------------------- MODULE AssessmentAiq08 ----------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS KnownIds, SampleId, UnknownId, UnknownName, UnknownLocationName,
          SampleName, LocationName, NoneId, MaxCatalog, MaxSteps

ASSUME SampleId \in KnownIds
ASSUME UnknownId \notin KnownIds
ASSUME NoneId \notin KnownIds
ASSUME UnknownName \notin {SampleName, LocationName}
ASSUME UnknownLocationName \notin {SampleName, LocationName, UnknownName}
ASSUME Cardinality(KnownIds) = MaxCatalog

SampleSelector == "Q1"
UnknownSelector == "Q9"
MaxU32Selector == "Q4294967295"
MaxU32Id == 2147483647
ASSUME MaxU32Id \notin KnownIds
MalformedSelector == "Qx"
LeadingZeroSelector == "Q01"
ZeroSelector == "Q0"
OverflowSelector == "Q4294967296"
LongSelector == "Q12345678901"
NoneIdStr == "sel:none"
SampleIdStr == "sel:sample"
UnknownIdStr == "sel:unknown"
MaxU32IdStr == "sel:maxu32"
CandidateCount == MaxCatalog + 1

HasQueryPrefix(value) == Len(value) > 0 /\ SubSeq(value, 1, 1) = "Q"
IsAsciiDigit(value) == value \in {"0", "1", "2", "3", "4", "5", "6", "7", "8", "9"}
DigitValue(digit) ==
    CASE digit = "0" -> 0
      [] digit = "1" -> 1
      [] digit = "2" -> 2
      [] digit = "3" -> 3
      [] digit = "4" -> 4
      [] digit = "5" -> 5
      [] digit = "6" -> 6
      [] digit = "7" -> 7
      [] digit = "8" -> 8
      [] digit = "9" -> 9
DecimalAtMostU32(digits) ==
    LET maximum == "4294967295" IN
        \/ Len(digits) < 10
        \/ (Len(digits) = 10
            /\ (digits = maximum \/ \E position \in 1..10:
                  /\ \A prior \in 1..(position - 1): SubSeq(digits, prior, prior) = SubSeq(maximum, prior, prior)
                  /\ DigitValue(SubSeq(digits, position, position)) < DigitValue(SubSeq(maximum, position, position))))
IsCanonicalQueryIdShape(value) ==
    /\ Len(value) >= 2
    /\ Len(value) <= 11
    /\ HasQueryPrefix(value)
    /\ \A position \in 2..Len(value): IsAsciiDigit(SubSeq(value, position, position))
    /\ (Len(value) = 2 \/ SubSeq(value, 2, 2) # "0")
IsNonzeroQueryIdShape(value) ==
    /\ IsCanonicalQueryIdShape(value)
    /\ DecimalAtMostU32(SubSeq(value, 2, Len(value)))
    /\ value # ZeroSelector
SelectorResolvesToId(value, id) ==
    (value = SampleSelector /\ id = SampleId)
    \/ (value = UnknownSelector /\ id = UnknownId)
    \/ (value = MaxU32Selector /\ id = MaxU32Id)

VARIABLES selected, selector, status, rejectKind, rows, provenance,
          effectCount, effectAtReject, recovered, steps, loadedCount, attemptedCount
vars == <<selected, selector, status, rejectKind, rows, provenance,
          effectCount, effectAtReject, recovered, steps, loadedCount, attemptedCount>>

Init ==
    /\ selected = NoneIdStr
    /\ selector = ""
    /\ status = "idle"
    /\ rejectKind = "none"
    /\ rows = <<>>
    /\ provenance = "none"
    /\ effectCount = 0
    /\ effectAtReject = 0
    /\ recovered = FALSE
    /\ steps = 0
    /\ loadedCount = 0
    /\ attemptedCount = 0

LoadLocalCatalog ==
    /\ status = "idle"
    /\ steps < MaxSteps
    /\ Cardinality(KnownIds) = MaxCatalog
    /\ MaxU32Id = 2147483647
    /\ MaxU32Selector = "Q4294967295"
    /\ UnknownSelector = "Q9"
    /\ loadedCount' = Cardinality(KnownIds)
    /\ status' = "listed"
    /\ steps' = steps + 1
    /\ UNCHANGED <<selected, selector, rejectKind, rows, provenance,
                    effectCount, effectAtReject, recovered, attemptedCount>>

RejectOversizedCatalog ==
    /\ status = "idle"
    /\ steps < MaxSteps
    /\ CandidateCount > MaxCatalog
    /\ attemptedCount' = CandidateCount
    /\ status' = "capacity-rejected"
    /\ rejectKind' = "capacity"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<selected, selector, effectCount, recovered, loadedCount>>

ResolveKnownId ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ IsNonzeroQueryIdShape(SampleSelector)
    /\ SelectorResolvesToId(SampleSelector, SampleId)
    /\ SampleId \in KnownIds
    /\ selected' = SampleIdStr
    /\ selector' = SampleSelector
    /\ status' = "resolved"
    /\ rejectKind' = "none"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ recovered' = (recovered \/ (status = "rejected"))
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, effectAtReject, loadedCount, attemptedCount>>

ResolveMaxU32Id ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ IsNonzeroQueryIdShape(MaxU32Selector)
    /\ SelectorResolvesToId(MaxU32Selector, MaxU32Id)
    /\ MaxU32Id \notin KnownIds
    /\ selected' = MaxU32IdStr
    /\ selector' = MaxU32Selector
    /\ status' = "rejected"
    /\ rejectKind' = "unknown-id"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

ResolveKnownName ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ ~HasQueryPrefix(SampleName)
    /\ selected' = SampleName
    /\ selector' = SampleName
    /\ status' = "resolved"
    /\ rejectKind' = "none"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ recovered' = (recovered \/ (status = "rejected"))
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, effectAtReject, loadedCount, attemptedCount>>

ResolveLocationName ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ ~HasQueryPrefix(LocationName)
    /\ selected' = LocationName
    /\ selector' = LocationName
    /\ status' = "resolved"
    /\ rejectKind' = "none"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ recovered' = (recovered \/ (status = "rejected"))
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, effectAtReject, loadedCount, attemptedCount>>

ShowResolved ==
    /\ status = "resolved"
    /\ steps < MaxSteps
    /\ status' = "shown"
    /\ steps' = steps + 1
    /\ UNCHANGED <<selected, selector, rejectKind, rows, provenance,
                    effectCount, effectAtReject, recovered, loadedCount, attemptedCount>>

ExecuteSample ==
    /\ status = "resolved"
    /\ selected \in {SampleIdStr, SampleName, LocationName}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ status' = "complete"
    /\ rows' = IF selected = LocationName
                   THEN <<"i-1@us-east-1", "i-2@us-east-1">>
                   ELSE <<"i-1", "i-2">>
    /\ provenance' = "revision-1:digest-7"
    /\ effectCount' = effectCount + 1
    /\ rejectKind' = "none"
    /\ steps' = steps + 1
    /\ UNCHANGED <<selected, selector, effectAtReject, recovered, loadedCount, attemptedCount>>

RejectUnknownId ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ IsNonzeroQueryIdShape(UnknownSelector)
    /\ SelectorResolvesToId(UnknownSelector, UnknownId)
    /\ UnknownId \notin KnownIds
    /\ selected' = UnknownIdStr
    /\ selector' = UnknownSelector
    /\ status' = "rejected"
    /\ rejectKind' = "unknown-id"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

RejectUnknownName ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ ~HasQueryPrefix(UnknownName)
    /\ UnknownName \notin {SampleName, LocationName}
    /\ selected' = UnknownName
    /\ selector' = UnknownName
    /\ status' = "rejected"
    /\ rejectKind' = "unknown-name"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

RejectUnknownLocationName ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ ~HasQueryPrefix(UnknownLocationName)
    /\ UnknownLocationName \notin {SampleName, LocationName, UnknownName}
    /\ selected' = UnknownLocationName
    /\ selector' = UnknownLocationName
    /\ status' = "rejected"
    /\ rejectKind' = "unknown-name"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

RejectMalformedId ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ HasQueryPrefix(MalformedSelector)
    /\ ~IsCanonicalQueryIdShape(MalformedSelector)
    /\ selected' = MalformedSelector
    /\ selector' = MalformedSelector
    /\ status' = "rejected"
    /\ rejectKind' = "syntax"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

RejectNonCanonicalId ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ HasQueryPrefix(LeadingZeroSelector)
    /\ ~IsCanonicalQueryIdShape(LeadingZeroSelector)
    /\ selected' = LeadingZeroSelector
    /\ selector' = LeadingZeroSelector
    /\ status' = "rejected"
    /\ rejectKind' = "syntax"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

RejectZeroId ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ IsCanonicalQueryIdShape(ZeroSelector)
    /\ ~IsNonzeroQueryIdShape(ZeroSelector)
    /\ selected' = ZeroSelector
    /\ selector' = ZeroSelector
    /\ status' = "rejected"
    /\ rejectKind' = "syntax"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

RejectU32OverflowId ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ IsCanonicalQueryIdShape(OverflowSelector)
    /\ ~IsNonzeroQueryIdShape(OverflowSelector)
    /\ selected' = OverflowSelector
    /\ selector' = OverflowSelector
    /\ status' = "rejected"
    /\ rejectKind' = "number"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

RejectLongId ==
    /\ status \in {"listed", "shown", "complete", "rejected"}
    /\ loadedCount = MaxCatalog
    /\ steps < MaxSteps
    /\ HasQueryPrefix(LongSelector)
    /\ Len(LongSelector) > 11
    /\ selected' = LongSelector
    /\ selector' = LongSelector
    /\ status' = "rejected"
    /\ rejectKind' = "format"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount, attemptedCount>>

Finished ==
    \/ (steps = MaxSteps /\ UNCHANGED vars)
    \/ (status \in {"shown", "complete", "rejected", "capacity-rejected"} /\ UNCHANGED vars)

Next == LoadLocalCatalog \/ RejectOversizedCatalog \/ ResolveKnownId \/ ResolveKnownName \/ ResolveLocationName
        \/ ShowResolved \/ ExecuteSample \/ RejectUnknownId \/ RejectUnknownName \/ RejectUnknownLocationName
        \/ RejectMalformedId \/ RejectNonCanonicalId \/ RejectZeroId \/ RejectU32OverflowId \/ RejectLongId \/ Finished

TypeOK ==
    /\ selected \in {NoneIdStr, SampleIdStr, UnknownIdStr, MaxU32IdStr, UnknownName,
                     UnknownLocationName, SampleName, LocationName, MalformedSelector,
                     LeadingZeroSelector, ZeroSelector, OverflowSelector, LongSelector}
    /\ selector \in {"", SampleSelector, UnknownSelector, MaxU32Selector, UnknownName, UnknownLocationName,
                      SampleName, LocationName, MalformedSelector, LeadingZeroSelector,
                      ZeroSelector, OverflowSelector, LongSelector}
    /\ status \in {"idle", "listed", "resolved", "shown", "complete", "rejected", "capacity-rejected"}
    /\ rejectKind \in {"none", "unknown-id", "unknown-name", "syntax", "number", "format", "capacity"}
    /\ rows \in Seq({"i-1", "i-2", "i-1@us-east-1", "i-2@us-east-1"})
    /\ provenance \in {"none", "revision-1:digest-7"}
    /\ effectCount \in Nat
    /\ effectAtReject \in Nat
    /\ recovered \in BOOLEAN
    /\ steps \in 0..MaxSteps
    /\ loadedCount \in 0..MaxCatalog
    /\ attemptedCount \in 0..CandidateCount

UnknownHasNoPublication == status = "rejected" =>
    /\ rows = <<>>
    /\ provenance = "none"
    /\ effectCount = effectAtReject
    /\ rejectKind \in {"unknown-id", "unknown-name", "syntax", "number", "format"}
    /\ selected \in {UnknownIdStr, MaxU32IdStr, UnknownName, UnknownLocationName,
                      MalformedSelector, LeadingZeroSelector, ZeroSelector,
                      OverflowSelector, LongSelector}

CapacityRejectPreservesState == status = "capacity-rejected" =>
    /\ rejectKind = "capacity"
    /\ attemptedCount > MaxCatalog
    /\ loadedCount <= MaxCatalog
    /\ rows = <<>>
    /\ provenance = "none"
    /\ effectCount = effectAtReject

CompleteHasObservedEvidence == status = "complete" =>
    /\ selected \in {SampleIdStr, SampleName, LocationName}
    /\ rows = IF selected = LocationName
                  THEN <<"i-1@us-east-1", "i-2@us-east-1">>
                  ELSE <<"i-1", "i-2">>
    /\ provenance = "revision-1:digest-7"
    /\ effectCount > 0

CatalogBounded ==
    /\ loadedCount <= MaxCatalog
    /\ (status = "listed" => loadedCount = Cardinality(KnownIds))

NotReachedHappy == ~(status = "complete" /\ selected = SampleIdStr /\ rows = <<"i-1", "i-2">>)
NotReachedNamedHappy == ~(status = "complete" /\ selected = SampleName /\ rows = <<"i-1", "i-2">>)
NotReachedLocationHappy == ~(status = "complete" /\ selected = LocationName /\ rows = <<"i-1@us-east-1", "i-2@us-east-1">>)
NotReachedUnknownId == ~(status = "rejected" /\ rejectKind = "unknown-id" /\ selected = UnknownIdStr /\ rows = <<>> /\ provenance = "none")
NotReachedMaxU32UnknownId ==     ~(status = "rejected" /\ rejectKind = "unknown-id" /\ selected = MaxU32IdStr /\ rows = <<>> /\ provenance = "none")
NotReachedUnknownAfterSuccess ==
    ~(status = "rejected" /\ rejectKind = "unknown-id" /\ selected = UnknownIdStr
      /\ effectAtReject = 1 /\ effectCount = 1 /\ rows = <<>> /\ provenance = "none")
NotReachedUnknownName == ~(status = "rejected" /\ rejectKind = "unknown-name" /\ selected = UnknownName /\ rows = <<>> /\ provenance = "none")
NotReachedUnknownLocationName == ~(status = "rejected" /\ rejectKind = "unknown-name" /\ selected = UnknownLocationName /\ rows = <<>> /\ provenance = "none")
NotReachedMalformedId == ~(status = "rejected" /\ rejectKind = "syntax" /\ selected = MalformedSelector /\ rows = <<>> /\ provenance = "none")
NotReachedNonCanonicalId == ~(status = "rejected" /\ rejectKind = "syntax" /\ selected = LeadingZeroSelector /\ rows = <<>> /\ provenance = "none")
NotReachedZeroId == ~(status = "rejected" /\ rejectKind = "syntax" /\ selected = ZeroSelector /\ rows = <<>> /\ provenance = "none")
NotReachedU32OverflowId == ~(status = "rejected" /\ rejectKind = "number" /\ selected = OverflowSelector /\ rows = <<>> /\ provenance = "none")
NotReachedLongId == ~(status = "rejected" /\ rejectKind = "format" /\ selected = LongSelector /\ rows = <<>> /\ provenance = "none")
NotReachedRecovery == ~(recovered /\ status = "complete" /\ selected = SampleIdStr /\ rows = <<"i-1", "i-2">>)
NotReachedNamedRecovery == ~(recovered /\ status = "complete" /\ selected = SampleName /\ rows = <<"i-1", "i-2">>)
NotReachedBoundary == ~(status = "listed" /\ loadedCount = MaxCatalog)
NotReachedCapacityRejection == ~(status = "capacity-rejected" /\ attemptedCount > MaxCatalog /\ rows = <<>> /\ effectCount = effectAtReject)

Spec == Init /\ [][Next]_vars
=============================================================================
