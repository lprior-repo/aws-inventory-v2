---- MODULE AssessmentAir24 ----
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS PrivateValues, PublicValues, NoValue, Scenario
VARIABLES phase, requested, filtered, selected, safeFindings, linkedEvidence,
    coverage, redacted, rendered, rejected, recovered, publicValues, previous
vars == <<phase, requested, filtered, selected, safeFindings, linkedEvidence,
    coverage, redacted, rendered, rejected, recovered, publicValues, previous>>

Scenarios == {"happy", "adverse", "boundary", "recovery"}
ASSUME PrivateValues = {"private"}
ASSUME PublicValues = {"safe"}
ASSUME NoValue = "none"
ASSUME Scenario \in Scenarios

RecoveryReplacement ==
    Scenario = "recovery" /\ rejected /\ requested = <<"inventory">>

Init == /\ phase = "ready"
    /\ requested = <<>>
    /\ filtered = <<>>
    /\ selected = <<>>
    /\ safeFindings = <<>>
    /\ linkedEvidence = <<>>
    /\ coverage = "partial"
    /\ redacted = FALSE
    /\ rendered = FALSE
    /\ rejected = FALSE
    /\ recovered = FALSE
    /\ publicValues = PrivateValues
    /\ previous = NoValue

ChooseSections(ids) == /\ phase = "ready"
    /\ (~rendered
        \/ (Scenario = "adverse" /\ rendered /\ previous = "safe" /\ filtered # <<>>)
        \/ (Scenario = "recovery" /\ rendered /\ ~rejected /\ previous = "safe")
        \/ (Scenario = "recovery" /\ rejected /\ ~recovered))
    /\ ids \in {<<>>, <<"inventory">>, <<"findings">>, <<"inventory", "findings">>}
    /\ ((Scenario = "happy" /\ ids = <<"inventory", "findings">>)
        \/ (Scenario = "adverse" /\ previous \in {NoValue, "safe"} /\ ids = <<"inventory">>)
        \/ (Scenario = "boundary" /\ ids = <<>>)
        \/ (Scenario = "recovery" /\ ~rejected /\ previous = NoValue /\ ids = <<"inventory">>)
        \/ (Scenario = "recovery" /\ ~rejected /\ previous = "safe" /\ ids = <<"findings">>)
        \/ (Scenario = "recovery" /\ rejected /\ ids = <<"inventory">>))
    /\ requested' = ids /\ phase' = "chosen" /\ rendered' = FALSE
    /\ ((previous # NoValue /\ selected' = <<>> /\ safeFindings' = <<>> /\ linkedEvidence' = <<>>)
        \/ (previous = NoValue /\ selected' = selected /\ safeFindings' = safeFindings /\ linkedEvidence' = linkedEvidence))
    /\ UNCHANGED <<filtered, coverage, redacted, rejected, recovered, publicValues, previous>>

ApplyFilterEmpty == /\ phase = "chosen"
    /\ ~(Scenario = "recovery" /\ requested = <<"findings">>)
    /\ Scenario = "adverse" /\ previous = "safe"
    /\ filtered' = <<>>
    /\ phase' = "filtered"
    /\ requested' = requested
    /\ selected' = selected
    /\ safeFindings' = safeFindings
    /\ linkedEvidence' = linkedEvidence
    /\ coverage' = coverage
    /\ redacted' = redacted
    /\ rendered' = FALSE
    /\ rejected' = rejected
    /\ recovered' = recovered
    /\ publicValues' = publicValues
    /\ previous' = previous

ApplyFilterWithMatch == /\ phase = "chosen"
    /\ ~(Scenario = "recovery" /\ requested = <<"findings">>)
    /\ ~(Scenario = "adverse" /\ previous = "safe")
    /\ filtered' = <<"r1">>
    /\ phase' = "filtered"
    /\ requested' = requested
    /\ selected' = selected
    /\ safeFindings' = safeFindings
    /\ linkedEvidence' = linkedEvidence
    /\ coverage' = coverage
    /\ redacted' = redacted
    /\ rendered' = FALSE
    /\ rejected' = rejected
    /\ recovered' = recovered
    /\ publicValues' = publicValues
    /\ previous' = previous

RejectUnavailable == /\ Scenario = "recovery" /\ phase = "chosen"
    /\ requested = <<"findings">> /\ previous = "safe"
    /\ phase' = "ready" /\ rejected' = TRUE /\ rendered' = FALSE
    /\ filtered' = <<>>
    /\ selected' = <<>> /\ safeFindings' = <<>> /\ linkedEvidence' = <<>>
    /\ UNCHANGED <<requested, coverage, redacted, recovered, publicValues, previous>>

Redact == /\ phase = "filtered" /\ redacted' = TRUE /\ phase' = "shared"
    /\ publicValues' = PublicValues
    /\ filtered' = filtered
    /\ selected' = selected
    /\ safeFindings' = safeFindings
    /\ linkedEvidence' = linkedEvidence
    /\ requested' = requested
    /\ coverage' = coverage
    /\ rendered' = FALSE
    /\ rejected' = rejected
    /\ recovered' = recovered
    /\ previous' = previous

ComposeEmpty == /\ phase = "shared"
    /\ requested \in {<<>>, <<"inventory">>, <<"inventory", "findings">>}
    /\ (filtered = <<>> \/ requested = <<>>)
    /\ selected' = requested
    /\ safeFindings' = <<>>
    /\ linkedEvidence' = <<>>
    /\ phase' = "composed"
    /\ ((RecoveryReplacement /\ rejected' = FALSE /\ recovered' = TRUE)
        \/ (~RecoveryReplacement /\ rejected' = rejected /\ recovered' = recovered))
    /\ UNCHANGED <<requested, filtered, coverage, redacted, rendered, publicValues, previous>>

ComposeWithFinding == /\ phase = "shared"
    /\ requested \in {<<"inventory">>, <<"inventory", "findings">>}
    /\ filtered # <<>>
    /\ selected' = requested
    /\ safeFindings' = <<"f1">>
    /\ linkedEvidence' = <<"e1">>
    /\ phase' = "composed"
    /\ ((RecoveryReplacement /\ rejected' = FALSE /\ recovered' = TRUE)
        \/ (~RecoveryReplacement /\ rejected' = rejected /\ recovered' = recovered))
    /\ UNCHANGED <<requested, filtered, coverage, redacted, rendered, publicValues, previous>>

Render == /\ phase = "composed" /\ rendered' = TRUE /\ phase' = "ready"
    /\ rejected' = rejected
    /\ recovered' = recovered
    /\ previous' = (IF selected = <<>> THEN NoValue ELSE "safe")
    /\ UNCHANGED <<requested, filtered, selected, safeFindings, linkedEvidence,
        coverage, redacted, publicValues>>

TypeOK == /\ Scenario \in Scenarios
    /\ phase \in {"ready", "chosen", "filtered", "shared", "composed"}
    /\ requested \in {<<>>, <<"inventory">>, <<"findings">>, <<"inventory", "findings">>}
    /\ filtered \in {<<>>, <<"r1">>}
    /\ selected \in {<<>>, <<"inventory">>, <<"findings">>, <<"inventory", "findings">>}
    /\ safeFindings \in {<<>>, <<"f1">>}
    /\ linkedEvidence \in {<<>>, <<"e1">>}
    /\ coverage = "partial"
    /\ redacted \in BOOLEAN
    /\ rendered \in BOOLEAN
    /\ rejected \in BOOLEAN
    /\ recovered \in BOOLEAN
    /\ publicValues \in {PrivateValues, PublicValues}
    /\ previous \in {NoValue, "safe"}

NoPrivateAfterShare == redacted => publicValues \cap PrivateValues = {}
AssociationPreserved ==
    (safeFindings = <<>> /\ linkedEvidence = <<>>)
    \/ (safeFindings = <<"f1">> /\ linkedEvidence = <<"e1">>)
CoverageNeverInvented == coverage = "partial"
EmptyAfterFilterPreservesCoverage == phase = "composed" /\ (filtered = <<>> \/ requested = <<>>)
    => selected = requested /\ safeFindings = <<>> /\ linkedEvidence = <<>> /\ coverage = "partial"
RejectClearsOutput == rejected /\ phase = "ready"
    => selected = <<>> /\ safeFindings = <<>> /\ linkedEvidence = <<>>
StableSelection == phase = "composed" => selected = requested

ReachedHappy == Scenario = "happy" /\ phase = "ready" /\ previous = "safe"
    /\ selected = <<"inventory", "findings">> /\ safeFindings = <<"f1">>
    /\ linkedEvidence = <<"e1">> /\ ~rejected
ReachedAdverse == Scenario = "adverse" /\ filtered = <<>> /\ phase = "ready"
    /\ previous = "safe" /\ selected = <<"inventory">> /\ rendered
    /\ safeFindings = <<>> /\ linkedEvidence = <<>>
ReachedBoundary == Scenario = "boundary" /\ phase = "ready" /\ previous = NoValue
    /\ selected = <<>> /\ safeFindings = <<>> /\ linkedEvidence = <<>> /\ rendered
ReachedRecovery == Scenario = "recovery" /\ recovered /\ ~rejected /\ phase = "ready"
    /\ previous = "safe" /\ selected = <<"inventory">> /\ rendered
TerminalStutter == (ReachedHappy \/ ReachedAdverse \/ ReachedBoundary \/ ReachedRecovery)
    /\ UNCHANGED vars
Next == \E ids \in {<<>>, <<"inventory">>, <<"findings">>, <<"inventory", "findings">>}: ChooseSections(ids)
    \/ ApplyFilterEmpty
    \/ ApplyFilterWithMatch
    \/ RejectUnavailable
    \/ Redact
    \/ ComposeEmpty
    \/ ComposeWithFinding
    \/ Render
    \/ TerminalStutter

Spec == Init /\ [][Next]_vars

NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary
NotReachedRecovery == ~ReachedRecovery

THEOREM SpecImpliesTypeOK == Spec => []TypeOK
====
