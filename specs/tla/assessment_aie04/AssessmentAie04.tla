---- MODULE AssessmentAie04 ----
EXTENDS Naturals, Integers, FiniteSets

MinAge == 5
MaxPhase == 20
MaxAttempt == 20
MaxReasonCount == 1

VARIABLES phase, current, committed, previous, reasonCounts, unknownCount, exclusions, selected, findings
vars == <<phase, current, committed, previous, reasonCounts, unknownCount, exclusions, selected, findings>>

ResourceKeys == {"k1", "k2", "k3", "k4", "k5", "k6", "k7", "k8", "k9", "k10", "k11", "k12", "k13", "k14", "k15"}
ScopeKeys == ResourceKeys \cup {"foreign", "none", "otherOperation"}
ScopeAccountRegion(scopeKey) ==
  IF scopeKey = "foreign" THEN "account-region-2"
  ELSE IF scopeKey = "none" THEN "none"
  ELSE "account-region-1"
ResourceAccountRegion(resourceKey) ==
  IF resourceKey = "none" THEN "none" ELSE "account-region-1"
ScopeOperation(scopeKey) ==
  IF scopeKey = "otherOperation" THEN "operation-other" ELSE "operation-resource"
ScopeIdentity(scopeKey) ==
  [accountRegion |-> ScopeAccountRegion(scopeKey),
   service |-> "service-1",
   operation |-> ScopeOperation(scopeKey),
   scopeId |-> scopeKey,
   parent |-> "none",
   branch |-> "none",
   context |-> "none"]
ScopeLookupMatches(sourceScope, observedScope) ==
  ScopeIdentity(sourceScope) = ScopeIdentity(observedScope)
ScopeKeyBound(scopeKey, resourceKey) ==
  ScopeAccountRegion(scopeKey) = ResourceAccountRegion(resourceKey)

Status == {"None", "Held", "Suppressed", "Eligible", "Unknown"}
AgeClass == {"none", "missing", "recent", "boundary", "mature", "invalid", "future"}
ResourceClass == {"none", "eligible", "default"}
ScopeClass == {"none", "complete", "partial", "failed", "missing", "mismatch"}
TagSource == {"none", "observed", "unobserved", "partial", "notApplicable"}
Reason == {"recent", "allowlistedTag", "expired", "missingTimestamp",
           "invalidTimestamp", "clockBeforeCreation", "operatorExcluded",
           "scopeUnknown", "scopeMissing", "scopeMismatch", "tagsUnobserved", "tagsPartial"}
ExclusionKind == {"finding", "rule", "explicit"}

NilResult ==
  [attempt |-> 0,
   inputId |-> 0,
   key |-> "none",
   status |-> "None",
   ageClass |-> "none",
   resource |-> "none",
   scope |-> "none",
   sourceScope |-> "none",
   scopeObserved |-> "none",
   scopeBound |-> FALSE,
   scopeMatched |-> FALSE,
   hasTimestamp |-> FALSE,
   createdAt |-> 0,
   evaluatedAt |-> 0,
   minAge |-> MinAge,
   tagSource |-> "none",
   tagCheckApplies |-> FALSE,
   reasons |-> {},
   selection |-> FALSE,
   fresh |-> FALSE]

NilInput ==
  [hasTimestamp |-> FALSE,
   createdAt |-> 0,
   evaluatedAt |-> 0,
   minAge |-> MinAge,
   key |-> "none",
   resource |-> "none",
   scope |-> "none",
   scopeKey |-> "none",
   tagSource |-> "none",
   tagCheckApplies |-> FALSE,
   suppression |-> "none",
   expiryPresent |-> FALSE,
   expiresAt |-> 0,
   explicitReason |-> "none"]

BaseInput(key, resource, scope, scopeKey, hasTimestamp, createdAt,
          evaluatedAt, tagSource, tagCheckApplies, suppression,
          expiryPresent, expiresAt, explicitReason) ==
  [hasTimestamp |-> hasTimestamp,
   createdAt |-> createdAt,
   evaluatedAt |-> evaluatedAt,
   minAge |-> MinAge,
   key |-> key,
   resource |-> resource,
   scope |-> scope,
   scopeKey |-> scopeKey,
   tagSource |-> tagSource,
   tagCheckApplies |-> tagCheckApplies,
   suppression |-> suppression,
   expiryPresent |-> expiryPresent,
   expiresAt |-> expiresAt,
   explicitReason |-> explicitReason]

RecentInput ==
  BaseInput("k1", "eligible", "complete", "k1", TRUE, 0, 2,
            "observed", TRUE, "none", FALSE, 0, "none")

Input(a) ==
  CASE a \in {1, 2} -> RecentInput
  [] a = 3 -> BaseInput("k2", "eligible", "complete", "k2", TRUE, 0, 10,
                        "observed", TRUE, "allowlisted", TRUE, 10, "none")
  [] a = 4 -> BaseInput("k2", "eligible", "complete", "k2", FALSE, 0, 0,
                        "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 5 -> BaseInput("k3", "default", "complete", "k3", TRUE, 0, MinAge,
                        "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 6 -> BaseInput("k4", "eligible", "complete", "k4", TRUE, 0, 6,
                        "observed", TRUE, "allowlisted", TRUE, 10, "none")
  [] a = 7 -> BaseInput("k5", "none", "partial", "k5", TRUE, 0, 6,
                        "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 8 -> BaseInput("k6", "eligible", "complete", "k6", TRUE, 0, 2,
                        "unobserved", TRUE, "allowlisted", TRUE, 10, "none")
  [] a = 9 -> BaseInput("k7", "default", "none", "foreign", TRUE, 0, 8,
                        "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 10 -> BaseInput("k8", "none", "failed", "k8", TRUE, 0, 6,
                         "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 11 -> BaseInput("k11", "eligible", "complete", "k11", TRUE, 0, 6,
                         "notApplicable", FALSE, "none", FALSE, 0, "operatorExcluded")
  [] a = 12 -> BaseInput("k9", "eligible", "complete", "k9", TRUE, -1, 0,
                         "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 13 -> BaseInput("k10", "eligible", "complete", "k10", TRUE, 10, 9,
                         "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 14 -> BaseInput("k12", "eligible", "complete", "k12", TRUE, 0, -1,
                         "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 15 -> BaseInput("k12", "eligible", "complete", "otherOperation", TRUE, 0, 6,
                         "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] a = 16 -> BaseInput("k12", "eligible", "complete", "k12", FALSE, 0, 0,
                         "unobserved", TRUE, "none", FALSE, 0, "none")
  [] a = 17 -> BaseInput("k13", "eligible", "complete", "k13", TRUE, 0, 6,
                         "notApplicable", FALSE, "allowlisted", TRUE, 20, "none")
  [] a = 18 -> BaseInput("k14", "eligible", "complete", "k14", TRUE, 0, 6,
                         "unobserved", TRUE, "none", FALSE, 0, "none")
  [] a = 19 -> BaseInput("k15", "eligible", "complete", "k15", TRUE, 0, 6,
                         "partial", TRUE, "none", FALSE, 0, "none")
  [] a = 20 -> BaseInput("k12", "eligible", "none", "otherOperation", TRUE, 0, 6,
                         "notApplicable", FALSE, "none", FALSE, 0, "none")
  [] OTHER -> NilInput

ObservedScopeKey(a) == IF a = 20 THEN "k12" ELSE Input(a).scopeKey
ObservedScopeOutcome(a) == IF a = 20 THEN "complete" ELSE Input(a).scope
ScopeOutcomeClass(inp, a) ==
  IF ~ScopeKeyBound(inp.scopeKey, inp.key) THEN "mismatch"
  ELSE IF ~ScopeLookupMatches(inp.scopeKey, ObservedScopeKey(a)) THEN "missing"
  ELSE ObservedScopeOutcome(a)

InvalidTimestamp(inp) == inp.createdAt < 0 \/ inp.evaluatedAt < 0
ClockBeforeCreation(inp) == ~InvalidTimestamp(inp) /\ inp.evaluatedAt < inp.createdAt
AgeElapsed(inp) == inp.evaluatedAt - inp.createdAt

AgeClassOf(inp) ==
  IF ~inp.hasTimestamp THEN "missing"
  ELSE IF InvalidTimestamp(inp) THEN "invalid"
  ELSE IF ClockBeforeCreation(inp) THEN "future"
  ELSE IF AgeElapsed(inp) < inp.minAge THEN "recent"
  ELSE IF AgeElapsed(inp) = inp.minAge THEN "boundary"
  ELSE "mature"

SuppressionActive(inp) ==
  inp.suppression = "allowlisted" /\
    (~inp.expiryPresent \/ inp.evaluatedAt < inp.expiresAt)
SuppressionExpired(inp) ==
  inp.suppression = "allowlisted" /\ inp.expiryPresent /\
    inp.evaluatedAt >= inp.expiresAt
SuppressionNeedsUnobservedTags(inp) ==
  SuppressionActive(inp) /\ inp.tagSource = "notApplicable"
PostAgeStatus(inp) ==
  IF inp.tagSource \in {"unobserved", "partial"} \/ SuppressionNeedsUnobservedTags(inp) THEN "Unknown"
  ELSE IF SuppressionActive(inp) THEN "Suppressed"
  ELSE "Eligible"

ReasonsFor(inp) ==
  {r \in Reason :
      \/ (r = "recent" /\ AgeElapsed(inp) < inp.minAge)
      \/ (r = "allowlistedTag" /\ SuppressionActive(inp) /\
          inp.tagSource = "observed")
      \/ (r = "expired" /\ SuppressionExpired(inp))
      \/ (r = "invalidTimestamp" /\ InvalidTimestamp(inp))
      \/ (r = "clockBeforeCreation" /\ ClockBeforeCreation(inp))}

Decision(inp, a) ==
  IF ~ScopeKeyBound(inp.scopeKey, inp.key) THEN
    [status |-> "Unknown", ageClass |-> "none", reasons |-> {"scopeMismatch"}]
  ELSE IF ~ScopeLookupMatches(inp.scopeKey, ObservedScopeKey(a)) THEN
    [status |-> "Unknown", ageClass |-> "none", reasons |-> {"scopeMissing"}]
  ELSE IF ObservedScopeOutcome(a) # "complete" THEN
    [status |-> "Unknown", ageClass |-> "none", reasons |-> {"scopeUnknown"}]
  ELSE IF ~inp.hasTimestamp THEN
    [status |-> "Held", ageClass |-> "missing", reasons |-> {"missingTimestamp"}]
  ELSE IF InvalidTimestamp(inp) THEN
    [status |-> "Held", ageClass |-> "invalid", reasons |-> {"invalidTimestamp"}]
  ELSE IF ClockBeforeCreation(inp) THEN
    [status |-> "Held", ageClass |-> "future", reasons |-> {"clockBeforeCreation"}]
  ELSE IF AgeElapsed(inp) < inp.minAge THEN
    [status |-> "Held", ageClass |-> AgeClassOf(inp), reasons |-> ReasonsFor(inp)]
  ELSE IF inp.tagSource = "unobserved" THEN
    [status |-> "Unknown", ageClass |-> AgeClassOf(inp), reasons |-> {"tagsUnobserved"}]
  ELSE IF inp.tagSource = "partial" THEN
    [status |-> "Unknown", ageClass |-> AgeClassOf(inp), reasons |-> {"tagsPartial"}]
  ELSE IF SuppressionNeedsUnobservedTags(inp) THEN
    [status |-> "Unknown", ageClass |-> AgeClassOf(inp), reasons |-> {"tagsUnobserved"}]
  ELSE IF SuppressionActive(inp) THEN
    [status |-> "Suppressed", ageClass |-> AgeClassOf(inp), reasons |-> ReasonsFor(inp)]
  ELSE
    [status |-> "Eligible", ageClass |-> AgeClassOf(inp), reasons |-> ReasonsFor(inp)]

ResultFor(inp, a) ==
  LET d == Decision(inp, a)
  IN  [attempt |-> a,
       inputId |-> a,
       key |-> inp.key,
       status |-> d.status,
       ageClass |-> d.ageClass,
       resource |-> inp.resource,
       scope |-> ScopeOutcomeClass(inp, a),
       sourceScope |-> inp.scopeKey,
       scopeObserved |-> ObservedScopeKey(a),
       scopeBound |-> ScopeKeyBound(inp.scopeKey, inp.key),
       scopeMatched |-> ScopeLookupMatches(inp.scopeKey, ObservedScopeKey(a)),
       hasTimestamp |-> inp.hasTimestamp,
       createdAt |-> inp.createdAt,
       evaluatedAt |-> inp.evaluatedAt,
       minAge |-> inp.minAge,
       tagSource |-> inp.tagSource,
       tagCheckApplies |-> inp.tagCheckApplies,
       reasons |-> d.reasons,
       selection |-> d.status = "Eligible",
       fresh |-> TRUE]

Publish(r) == r
ZeroCounts ==
  [recent |-> 0,
   missingTimestamp |-> 0,
   allowlistedTag |-> 0,
   expired |-> 0,
   invalidTimestamp |-> 0,
   clockBeforeCreation |-> 0,
   operatorExcluded |-> 0,
   scopeMissing |-> 0,
   scopeMismatch |-> 0,
   scopePartial |-> 0,
   scopeFailed |-> 0,
   tagEvidenceUnobserved |-> 0,
   tagEvidenceIncomplete |-> 0]
AddCounts(c, rs, scope) ==
  [recent |-> c.recent + (IF "recent" \in rs THEN 1 ELSE 0),
   missingTimestamp |-> c.missingTimestamp + (IF "missingTimestamp" \in rs THEN 1 ELSE 0),
   allowlistedTag |-> c.allowlistedTag + (IF "allowlistedTag" \in rs THEN 1 ELSE 0),
   expired |-> c.expired + (IF "expired" \in rs THEN 1 ELSE 0),
   invalidTimestamp |-> c.invalidTimestamp + (IF "invalidTimestamp" \in rs THEN 1 ELSE 0),
   clockBeforeCreation |-> c.clockBeforeCreation + (IF "clockBeforeCreation" \in rs THEN 1 ELSE 0),
   operatorExcluded |-> c.operatorExcluded + (IF "operatorExcluded" \in rs THEN 1 ELSE 0),
   scopeMissing |-> c.scopeMissing + (IF "scopeMissing" \in rs THEN 1 ELSE 0),
   scopeMismatch |-> c.scopeMismatch + (IF "scopeMismatch" \in rs THEN 1 ELSE 0),
   scopePartial |-> c.scopePartial + (IF scope = "partial" THEN 1 ELSE 0),
   scopeFailed |-> c.scopeFailed + (IF scope = "failed" THEN 1 ELSE 0),
   tagEvidenceUnobserved |-> c.tagEvidenceUnobserved + (IF "tagsUnobserved" \in rs THEN 1 ELSE 0),
   tagEvidenceIncomplete |-> c.tagEvidenceIncomplete + (IF "tagsPartial" \in rs THEN 1 ELSE 0)]
CountsFor(p, r) ==
  IF p = 11 THEN AddCounts(ZeroCounts, {"operatorExcluded"}, "none")
  ELSE AddCounts(ZeroCounts, r.reasons, r.scope)
ExpectedCounts(p) ==
  CASE p \in {0, 5, 15} -> ZeroCounts
    [] p \in {1, 2, 8} -> [ZeroCounts EXCEPT !.recent = 1]
    [] p = 3 -> [ZeroCounts EXCEPT !.expired = 1]
    [] p \in {4, 16} -> [ZeroCounts EXCEPT !.missingTimestamp = 1]
    [] p = 6 -> [ZeroCounts EXCEPT !.allowlistedTag = 1]
    [] p = 7 -> [ZeroCounts EXCEPT !.scopePartial = 1]
    [] p = 9 -> [ZeroCounts EXCEPT !.scopeMismatch = 1]
    [] p = 10 -> [ZeroCounts EXCEPT !.scopeFailed = 1]
    [] p = 11 -> [ZeroCounts EXCEPT !.operatorExcluded = 1]
    [] p \in {12, 14} -> [ZeroCounts EXCEPT !.invalidTimestamp = 1]
    [] p = 13 -> [ZeroCounts EXCEPT !.clockBeforeCreation = 1]
    [] p \in {17, 18} -> [ZeroCounts EXCEPT !.tagEvidenceUnobserved = 1]
    [] p = 19 -> [ZeroCounts EXCEPT !.tagEvidenceIncomplete = 1]
    [] p = 20 -> [ZeroCounts EXCEPT !.scopeMissing = 1]
ExpectedUnknown(p) == IF p \in {7, 9, 10, 17, 18, 19, 20} THEN 1 ELSE 0

ExclusionsFor(p) ==
  IF p = 1 THEN
    {[phase |-> 1, kind |-> "finding", key |-> "k1", sourceScope |-> "k1",
      resource |-> "eligible", status |-> "Held", reason |-> "recent"]}
  ELSE IF p = 2 THEN
    {[phase |-> 2, kind |-> "finding", key |-> "k1", sourceScope |-> "k1",
      resource |-> "eligible", status |-> "Held", reason |-> "recent"]}
  ELSE IF p = 3 THEN
    {[phase |-> 3, kind |-> "rule", key |-> "k2", sourceScope |-> "k2",
      resource |-> "eligible", status |-> "Eligible", reason |-> "expired"]}
  ELSE IF p = 4 THEN
    {[phase |-> 4, kind |-> "finding", key |-> "k2", sourceScope |-> "k2",
      resource |-> "eligible", status |-> "Held", reason |-> "missingTimestamp"]}
  ELSE IF p = 6 THEN
    {[phase |-> 6, kind |-> "finding", key |-> "k4", sourceScope |-> "k4",
      resource |-> "eligible", status |-> "Suppressed", reason |-> "allowlistedTag"]}
  ELSE IF p = 7 THEN
    {[phase |-> 7, kind |-> "finding", key |-> "k5", sourceScope |-> "k5",
      resource |-> "none", status |-> "Unknown", reason |-> "scopeUnknown"]}
  ELSE IF p = 8 THEN
    {[phase |-> 8, kind |-> "finding", key |-> "k6", sourceScope |-> "k6",
      resource |-> "eligible", status |-> "Held", reason |-> "recent"]}
  ELSE IF p = 9 THEN
    {[phase |-> 9, kind |-> "finding", key |-> "k7", sourceScope |-> "foreign",
      resource |-> "default", status |-> "Unknown", reason |-> "scopeMismatch"]}
  ELSE IF p = 10 THEN
    {[phase |-> 10, kind |-> "finding", key |-> "k8", sourceScope |-> "k8",
      resource |-> "none", status |-> "Unknown", reason |-> "scopeUnknown"]}
  ELSE IF p = 11 THEN
    {[phase |-> 11, kind |-> "explicit", key |-> "k11", sourceScope |-> "k11",
      resource |-> "eligible", status |-> "None", reason |-> "operatorExcluded"]}
  ELSE IF p = 12 THEN
    {[phase |-> 12, kind |-> "finding", key |-> "k9", sourceScope |-> "k9",
      resource |-> "eligible", status |-> "Held", reason |-> "invalidTimestamp"]}
  ELSE IF p = 13 THEN
    {[phase |-> 13, kind |-> "finding", key |-> "k10", sourceScope |-> "k10",
      resource |-> "eligible", status |-> "Held", reason |-> "clockBeforeCreation"]}
  ELSE IF p = 14 THEN
    {[phase |-> 14, kind |-> "finding", key |-> "k12", sourceScope |-> "k12",
      resource |-> "eligible", status |-> "Held", reason |-> "invalidTimestamp"]}
  ELSE IF p = 16 THEN
    {[phase |-> 16, kind |-> "finding", key |-> "k12", sourceScope |-> "k12",
      resource |-> "eligible", status |-> "Held", reason |-> "missingTimestamp"]}
  ELSE IF p = 17 THEN
    {[phase |-> 17, kind |-> "finding", key |-> "k13", sourceScope |-> "k13",
      resource |-> "eligible", status |-> "Unknown", reason |-> "tagsUnobserved"]}
  ELSE IF p = 18 THEN
    {[phase |-> 18, kind |-> "finding", key |-> "k14", sourceScope |-> "k14",
      resource |-> "eligible", status |-> "Unknown", reason |-> "tagsUnobserved"]}
  ELSE IF p = 19 THEN
    {[phase |-> 19, kind |-> "finding", key |-> "k15", sourceScope |-> "k15",
      resource |-> "eligible", status |-> "Unknown", reason |-> "tagsPartial"]}
  ELSE IF p = 20 THEN
    {[phase |-> 20, kind |-> "finding", key |-> "k12", sourceScope |-> "otherOperation",
      resource |-> "eligible", status |-> "Unknown", reason |-> "scopeMissing"]}
  ELSE {}

FindingsFor(p) ==
  IF p = 0 \/ p = 11 THEN {} ELSE {ResultFor(Input(p), p)}
WithdrawFor(sel, key, r) ==
  {s \in sel : s.key # key} \cup (IF r.selection THEN {r} ELSE {})
CurrentSelections ==
  IF phase = 3 THEN {ResultFor(Input(3), 3)}
  ELSE IF phase \in 5..14 THEN {ResultFor(Input(5), 5)}
  ELSE IF phase = 15 THEN {ResultFor(Input(5), 5), ResultFor(Input(15), 15)}
  ELSE IF phase \in 16..20 THEN {ResultFor(Input(5), 5)}
  ELSE {}

Init ==
  /\ phase = 0
  /\ current = NilResult
  /\ committed = NilResult
  /\ previous = NilResult
  /\ reasonCounts = ZeroCounts
  /\ unknownCount = 0
  /\ exclusions = {}
  /\ selected = {}
  /\ findings = {}

Step(p) ==
  LET n == IF p = 11 THEN NilResult ELSE ResultFor(Input(p), p)
  IN  /\ p \in 1..MaxPhase
      /\ phase = p - 1
      /\ current' = n
      /\ previous' = committed
      /\ committed' = Publish(n)
      /\ reasonCounts' = CountsFor(p, n)
      /\ unknownCount' = ExpectedUnknown(p)
      /\ exclusions' = ExclusionsFor(p)
      /\ selected' = WithdrawFor(selected, Input(p).key, n)
      /\ findings' = FindingsFor(p)
      /\ phase' = p
Terminal == /\ phase = MaxPhase /\ UNCHANGED vars
Next == (\E p \in 1..MaxPhase : Step(p)) \/ Terminal
Spec == Init /\ [][Next]_vars

ResultTypeOK(r) ==
  /\ r.attempt \in 0..MaxAttempt
  /\ r.inputId \in 0..MaxAttempt
  /\ r.key \in ResourceKeys \cup {"none"}
  /\ r.status \in Status
  /\ r.ageClass \in AgeClass
  /\ r.resource \in ResourceClass
  /\ r.scope \in ScopeClass
  /\ r.sourceScope \in ScopeKeys
  /\ r.scopeObserved \in ScopeKeys
  /\ r.scopeBound \in BOOLEAN
  /\ r.scopeMatched \in BOOLEAN
  /\ r.hasTimestamp \in BOOLEAN
  /\ r.createdAt \in Int
  /\ r.evaluatedAt \in Int
  /\ r.minAge \in Nat
  /\ r.tagSource \in TagSource
  /\ r.tagCheckApplies \in BOOLEAN
  /\ r.reasons \subseteq Reason
  /\ r.selection \in BOOLEAN
  /\ r.fresh \in BOOLEAN
IsExclusion(e) ==
  /\ e.phase \in 1..MaxPhase
  /\ e.kind \in ExclusionKind
  /\ e.key \in ResourceKeys \cup {"none"}
  /\ e.sourceScope \in ScopeKeys
  /\ e.resource \in ResourceClass
  /\ e.status \in Status
  /\ e.reason \in Reason
TypeOK ==
  /\ phase \in 0..MaxPhase
  /\ ResultTypeOK(current)
  /\ ResultTypeOK(committed)
  /\ ResultTypeOK(previous)
  /\ reasonCounts.recent \in 0..MaxReasonCount
  /\ reasonCounts.missingTimestamp \in 0..MaxReasonCount
  /\ reasonCounts.allowlistedTag \in 0..MaxReasonCount
  /\ reasonCounts.expired \in 0..MaxReasonCount
  /\ reasonCounts.invalidTimestamp \in 0..MaxReasonCount
  /\ reasonCounts.clockBeforeCreation \in 0..MaxReasonCount
  /\ reasonCounts.operatorExcluded \in 0..MaxReasonCount
  /\ reasonCounts.scopeMissing \in 0..MaxReasonCount
  /\ reasonCounts.scopeMismatch \in 0..MaxReasonCount
  /\ reasonCounts.scopePartial \in 0..MaxReasonCount
  /\ reasonCounts.scopeFailed \in 0..MaxReasonCount
  /\ reasonCounts.tagEvidenceUnobserved \in 0..MaxReasonCount
  /\ reasonCounts.tagEvidenceIncomplete \in 0..MaxReasonCount
  /\ unknownCount \in 0..MaxPhase
  /\ \A r \in selected : ResultTypeOK(r)
  /\ \A r \in findings : ResultTypeOK(r)
  /\ \A e \in exclusions : IsExclusion(e)
NilShape ==
  /\ ((current.status = "None") <=> (current = NilResult))
  /\ ((committed.status = "None") <=> (committed = NilResult))
WellFormed(r) ==
  /\ ((r.status = "Eligible") <=> r.selection)
  /\ (r.selection => r.fresh)
  /\ (r.status = "None" => ~r.selection /\ ~r.fresh)
WellFormedResults ==
  \A r \in ({current, committed, previous} \cup selected \cup findings) : WellFormed(r)
OutcomeCorrect ==
  \/ (phase = 0 /\ current = NilResult)
  \/ (phase \in 1..10 /\ current = ResultFor(Input(phase), phase))
  \/ (phase = 11 /\ current = NilResult)
  \/ (phase \in 12..20 /\ current = ResultFor(Input(phase), phase))
CommittedCorrect == committed = Publish(current)
SelectedExact == selected = CurrentSelections
SelectedBound == selected \subseteq {ResultFor(Input(3), 3), ResultFor(Input(5), 5), ResultFor(Input(15), 15)}
FindingsExact == findings = FindingsFor(phase)
CountsExact == /\ reasonCounts = ExpectedCounts(phase) /\ unknownCount = ExpectedUnknown(phase)
ExclusionsExact == exclusions = ExclusionsFor(phase)

NoStaleResult ==
  /\ ((phase = 0 \/ phase = 11) => current = NilResult)
  /\ (phase \in (1..10 \cup 12..20) =>
       /\ current.fresh
       /\ current.attempt = phase
       /\ current.inputId = phase)
  /\ committed = current

RegisterPhaseOutcomes ==
  /\ (phase = 15 =>
       /\ current.key = "k12" /\ current.status = "Eligible"
       /\ previous = ResultFor(Input(14), 14)
       /\ previous.key = current.key
       /\ previous.status = "Held"
       /\ previous.scope = "complete"
       /\ previous.sourceScope = "k12"
       /\ current.sourceScope = "otherOperation")
  /\ (phase = 16 =>
       /\ current.key = "k12" /\ current.status = "Held"
       /\ current.ageClass = "missing"
       /\ current.tagSource = "unobserved" /\ current.tagCheckApplies
       /\ current.reasons = {"missingTimestamp"}
       /\ previous = ResultFor(Input(15), 15)
       /\ previous.selection
       /\ ~current.selection
       /\ committed = current)

Provenance ==
  /\ (phase = 0 => current = NilResult)
  /\ (phase \in {1, 2} =>
       /\ current.key = "k1" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k1")
  /\ (phase \in {3, 4} =>
       /\ current.key = "k2" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k2")
  /\ (phase = 5 =>
       /\ current.key = "k3" /\ current.resource = "default"
       /\ current.scope = "complete" /\ current.sourceScope = "k3")
  /\ (phase = 6 =>
       /\ current.key = "k4" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k4")
  /\ (phase = 7 =>
       /\ current.key = "k5" /\ current.resource = "none"
       /\ current.scope = "partial" /\ current.sourceScope = "k5")
  /\ (phase = 8 =>
       /\ current.key = "k6" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k6")
  /\ (phase = 9 =>
       /\ current.key = "k7" /\ current.resource = "default"
       /\ current.scope = "mismatch" /\ current.sourceScope = "foreign")
  /\ (phase = 10 =>
       /\ current.key = "k8" /\ current.resource = "none"
       /\ current.scope = "failed" /\ current.sourceScope = "k8")
  /\ (phase = 11 => current = NilResult)
  /\ (phase = 12 =>
       /\ current.key = "k9" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k9")
  /\ (phase = 13 =>
       /\ current.key = "k10" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k10")
  /\ (phase = 16 =>
       /\ current.key = "k12" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k12")
  /\ (phase = 17 =>
       /\ current.key = "k13" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k13")
  /\ (phase = 15 =>
       /\ current.key = "k12" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "otherOperation"
       /\ current.scopeBound)
  /\ (phase = 16 =>
       /\ current.key = "k12" /\ current.resource = "eligible"
       /\ current.scope = "complete" /\ current.sourceScope = "k12")

RecentHeld ==
  /\ (phase \in {1, 2} =>
       /\ current.status = "Held" /\ current.ageClass = "recent"
       /\ current.reasons = {"recent"} /\ ~current.selection)
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       (r.ageClass = "recent" => r.status = "Held")
MissingTimestampHeld ==
  /\ (phase \in {4, 16} =>
       /\ current.status = "Held" /\ current.ageClass = "missing"
       /\ current.reasons = {"missingTimestamp"} /\ ~current.selection)
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       (r.ageClass = "missing" => r.status = "Held")
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       ("missingTimestamp" \in r.reasons => r.status = "Held")
BoundaryIncluded ==
  /\ (phase = 5 =>
       /\ current.status = "Eligible" /\ current.ageClass = "boundary"
       /\ current.reasons = {} /\ current.selection
       /\ reasonCounts.expired = 0
       /\ reasonCounts.invalidTimestamp = 0
       /\ reasonCounts.clockBeforeCreation = 0)
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       (r.ageClass = "boundary" => r.status = "Eligible" /\ r.selection /\ r.reasons = {})
ExpiryExcluded ==
  /\ (phase = 3 =>
       /\ Input(3).suppression = "allowlisted"
       /\ Input(3).expiryPresent
       /\ Input(3).evaluatedAt = Input(3).expiresAt
       /\ current.status = "Eligible"
       /\ current.ageClass = "mature"
       /\ "expired" \in current.reasons
       /\ current.selection
       /\ committed = current)
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       (("expired" \in r.reasons /\ r.ageClass = "mature") =>
          r.status = "Eligible" /\ r.selection)
ScopeIntegrity ==
  \A r \in ({current, committed} \cup selected \cup findings) :
    /\ (r.scope \in {"partial", "failed"} =>
          r.status = "Unknown" /\ "scopeUnknown" \in r.reasons /\ ~r.selection)
    /\ (r.key # "none" /\ ~r.scopeBound =>
          r.status = "Unknown" /\ "scopeMismatch" \in r.reasons /\ ~r.selection)
    /\ (r.key # "none" /\ ~r.scopeMatched =>
          r.status = "Unknown" /\ "scopeMissing" \in r.reasons /\ ~r.selection)
    /\ (r.tagSource = "unobserved" /\ r.ageClass \in {"boundary", "mature"} =>
          ~r.selection /\ r.status = "Unknown" /\ "tagsUnobserved" \in r.reasons)
    /\ (r.tagSource = "partial" /\ r.ageClass \in {"boundary", "mature"} =>
          ~r.selection /\ r.status = "Unknown" /\ "tagsPartial" \in r.reasons)
SelectionVerified ==
  \A r \in ({current, committed} \cup selected \cup findings) :
    (r.selection =>
       /\ r.status = "Eligible"
       /\ r.scope = "complete"
       /\ r.scopeBound
       /\ r.scopeMatched
       /\ ~(r.tagCheckApplies /\ r.tagSource = "unobserved")
       /\ r.fresh)
NoUnverifiedPublication ==
  /\ committed = current
  /\ (committed.selection =>
       /\ committed.status = "Eligible"
       /\ committed.scope = "complete"
       /\ committed.scopeBound
       /\ committed.scopeMatched
       /\ ~(committed.tagCheckApplies /\ committed.tagSource = "unobserved"))
  /\ (committed.status \in {"Held", "Suppressed", "Unknown"} => ~committed.selection)
NoStalePublication == committed = current
NoStaleSelection ==
  /\ (phase >= 4 => \A s \in selected : s.key # "k2")
  /\ (phase = 4 => committed = current /\ current.key = "k2" /\ current.status = "Held")
  /\ (phase \in 11..14 => selected = {ResultFor(Input(5), 5)})
  /\ (phase = 15 => selected = {ResultFor(Input(5), 5), ResultFor(Input(15), 15)})
  /\ (phase \in 16..20 => selected = {ResultFor(Input(5), 5)})
NoStaleCounts ==
  phase = 4 => reasonCounts = ExpectedCounts(phase)

ExclusionAuditable ==
  \A r \in ({current, committed} \cup selected \cup findings) :
    (r.status \in {"Held", "Suppressed", "Unknown"} =>
       \E e \in exclusions :
         /\ e.kind = "finding"
         /\ e.phase = r.attempt
         /\ e.key = r.key
         /\ e.sourceScope = r.sourceScope
         /\ e.resource = r.resource
         /\ e.status = r.status
         /\ e.reason \in r.reasons)
ExpiredRuleAudited ==
  (phase = 3 =>
     \E e \in exclusions :
       /\ e.kind = "rule" /\ e.phase = 3
       /\ e.key = "k2" /\ e.sourceScope = "k2"
       /\ e.resource = "eligible" /\ e.status = "Eligible"
       /\ e.reason = "expired")
ExpectedResource(p) ==
  CASE p \in {1, 2, 3, 4, 6, 8, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20} -> "eligible"
  [] p \in {5, 9} -> "default"
  [] OTHER -> "none"
ExclusionKinds ==
  \A e \in exclusions :
    /\ (e.kind = "rule" => e.status = "Eligible" /\ e.reason = "expired")
    /\ (e.kind = "finding" => e.status \in {"Held", "Suppressed", "Unknown"})
    /\ (e.kind = "explicit" => e.status = "None" /\ e.reason = "operatorExcluded")
ResourceClassPreserved ==
  \A r \in ({current, committed} \cup selected \cup findings) :
    r.resource = ExpectedResource(r.inputId)

UnknownAudited ==
  /\ reasonCounts.scopePartial = (IF phase = 7 THEN 1 ELSE 0)
  /\ reasonCounts.scopeFailed = (IF phase = 10 THEN 1 ELSE 0)
  /\ (phase = 7 =>
       /\ current.status = "Unknown" /\ current.scope = "partial"
       /\ current.resource = "none" /\ current.sourceScope = "k5"
       /\ "scopeUnknown" \in current.reasons /\ unknownCount = 1
       /\ \E e \in exclusions :
            /\ e.phase = 7 /\ e.key = "k5" /\ e.sourceScope = "k5"
            /\ e.resource = "none" /\ e.status = "Unknown" /\ e.reason = "scopeUnknown")
  /\ (phase = 18 =>
       /\ current.status = "Unknown" /\ current.tagSource = "unobserved"
       /\ current.tagCheckApplies /\ "tagsUnobserved" \in current.reasons
       /\ unknownCount = 1
       /\ \E e \in exclusions :
            /\ e.phase = 18 /\ e.key = "k14" /\ e.sourceScope = "k14"
            /\ e.resource = "eligible" /\ e.status = "Unknown" /\ e.reason = "tagsUnobserved")
  /\ (phase = 9 =>
       /\ current.status = "Unknown" /\ current.scope = "mismatch"
       /\ current.sourceScope = "foreign" /\ current.key = "k7"
       /\ "scopeMismatch" \in current.reasons /\ unknownCount = 1
       /\ \E e \in exclusions :
            /\ e.phase = 9 /\ e.key = "k7" /\ e.sourceScope = "foreign"
            /\ e.resource = "default" /\ e.status = "Unknown" /\ e.reason = "scopeMismatch")
  /\ (phase = 10 =>
       /\ current.status = "Unknown" /\ current.scope = "failed"
       /\ current.resource = "none" /\ current.sourceScope = "k8"
       /\ "scopeUnknown" \in current.reasons /\ unknownCount = 1
       /\ \E e \in exclusions :
            /\ e.phase = 10 /\ e.key = "k8" /\ e.sourceScope = "k8"
            /\ e.resource = "none" /\ e.status = "Unknown" /\ e.reason = "scopeUnknown")
  /\ (phase = 19 =>
       /\ current.status = "Unknown" /\ current.tagSource = "partial"
       /\ "tagsPartial" \in current.reasons /\ unknownCount = 1
       /\ \E e \in exclusions :
            /\ e.phase = 19 /\ e.key = "k15" /\ e.sourceScope = "k15"
            /\ e.resource = "eligible" /\ e.status = "Unknown" /\ e.reason = "tagsPartial")
  /\ (phase = 20 =>
       /\ current.status = "Unknown" /\ current.scope = "missing"
       /\ current.sourceScope = "otherOperation" /\ current.scopeObserved = "k12"
       /\ Input(20).scope = "none" /\ ObservedScopeOutcome(20) = "complete"
       /\ ~current.scopeMatched /\ "scopeMissing" \in current.reasons
       /\ unknownCount = 1
       /\ \E e \in exclusions :
            /\ e.phase = 20 /\ e.key = "k12" /\ e.sourceScope = "otherOperation"
            /\ e.resource = "eligible" /\ e.status = "Unknown" /\ e.reason = "scopeMissing")

FindingKeys == {r.key : r \in findings}
ExplicitExclusionOutcome ==
  /\ phase = 11
  /\ Input(11).key = "k11"
  /\ Input(11).resource = "eligible"
  /\ Input(11).scope = "complete"
  /\ Input(11).scopeKey = Input(11).key
  /\ Input(11).explicitReason = "operatorExcluded"
  /\ findings = {}
  /\ FindingKeys = {}
  /\ current = NilResult
  /\ committed = NilResult
  /\ selected = {ResultFor(Input(5), 5)}
  /\ exclusions =
       {[phase |-> 11, kind |-> "explicit", key |-> Input(11).key,
         sourceScope |-> Input(11).scopeKey, resource |-> Input(11).resource,
         status |-> "None", reason |-> Input(11).explicitReason]}
  /\ reasonCounts.operatorExcluded = 1
ExplicitExclusionOmitted == phase = 11 => ExplicitExclusionOutcome

ActiveSuppressionOutcome ==
  /\ phase = 6
  /\ SuppressionActive(Input(6))
  /\ current.status = "Suppressed"
  /\ current.reasons = {"allowlistedTag"}
  /\ ~current.selection
  /\ committed = current
  /\ \E e \in exclusions :
       /\ e.phase = 6 /\ e.kind = "finding"
       /\ e.status = "Suppressed" /\ e.reason = "allowlistedTag"

ActiveSuppressionInvariant == phase = 6 => ActiveSuppressionOutcome

NotApplicableActiveSuppressionOutcome ==
  /\ phase = 17
  /\ SuppressionNeedsUnobservedTags(Input(17))
    /\ current.key = "k13"
    /\ current.ageClass = "mature"
    /\ current.tagSource = "notApplicable"
    /\ current.status = "Unknown"
    /\ current.reasons = {"tagsUnobserved"}
    /\ ~current.selection
    /\ committed = current
    /\ findings = {current}
    /\ selected = {ResultFor(Input(5), 5)}
    /\ unknownCount = 1
    /\ \E e \in exclusions :
         /\ e.phase = 17 /\ e.kind = "finding"
         /\ e.key = "k13" /\ e.status = "Unknown"
         /\ e.reason = "tagsUnobserved"

NotApplicableActiveSuppressionInvariant ==
  phase = 17 => NotApplicableActiveSuppressionOutcome

NotApplicableActiveSuppressionIsUnknown ==
  \A r \in ({current, committed, previous} \cup selected \cup findings) :
    (r.ageClass \in {"boundary", "mature"} /\
     r.tagSource = "notApplicable" /\
     SuppressionNeedsUnobservedTags(Input(r.inputId)) =>
       /\ r.status = "Unknown"
       /\ r.reasons = {"tagsUnobserved"}
       /\ ~r.selection)

ActiveSuppressionIsSuppressed ==
  \A r \in ({current, committed} \cup selected \cup findings) :
    (r.ageClass \in {"boundary", "mature"} /\ "allowlistedTag" \in r.reasons =>
       r.status = "Suppressed" /\ ~r.selection)

AgeNeverAcceptsInvalidOrMissing ==
  \A r \in ({current, committed, previous} \cup selected \cup findings) :
    (r.selection =>
       /\ r.hasTimestamp
       /\ r.createdAt >= 0
       /\ r.evaluatedAt >= 0
       /\ r.evaluatedAt >= r.createdAt
       /\ r.evaluatedAt - r.createdAt >= r.minAge)

TagEvidenceReasonCounts ==
  /\ (phase = 8 =>
       /\ current.status = "Held" /\ current.ageClass = "recent"
       /\ current.tagSource = "unobserved" /\ current.reasons = {"recent"}
       /\ reasonCounts.tagEvidenceUnobserved = 0
       /\ reasonCounts.tagEvidenceIncomplete = 0)
  /\ (phase = 16 =>
       /\ current.status = "Held" /\ current.ageClass = "missing"
       /\ current.tagSource = "unobserved" /\ current.reasons = {"missingTimestamp"}
       /\ reasonCounts.tagEvidenceUnobserved = 0
       /\ reasonCounts.tagEvidenceIncomplete = 0)
  /\ (phase = 17 => reasonCounts.tagEvidenceUnobserved = 1)
  /\ (phase = 18 =>
       /\ current.status = "Unknown" /\ current.reasons = {"tagsUnobserved"}
       /\ reasonCounts.tagEvidenceUnobserved = 1
       /\ reasonCounts.tagEvidenceIncomplete = 0)
  /\ (phase = 19 =>
       /\ current.status = "Unknown" /\ current.reasons = {"tagsPartial"}
       /\ reasonCounts.tagEvidenceUnobserved = 0
       /\ reasonCounts.tagEvidenceIncomplete = 1)
  /\ (phase = 17 =>
       /\ current.status = "Unknown" /\ current.ageClass = "mature"
       /\ current.tagSource = "notApplicable"
       /\ current.reasons = {"tagsUnobserved"}
       /\ reasonCounts.tagEvidenceUnobserved = 1
       /\ reasonCounts.tagEvidenceIncomplete = 0)

AgeDecisionCorrect ==
  \A p \in 1..MaxPhase :
    LET inp == Input(p)
        result == ResultFor(inp, p)
    IN
      /\ (result.ageClass = "missing" =>
            ~inp.hasTimestamp /\ result.status = "Held")
      /\ (result.ageClass = "invalid" =>
            InvalidTimestamp(inp) /\ result.status = "Held")
      /\ (result.ageClass = "future" =>
            ClockBeforeCreation(inp) /\ result.status = "Held")
      /\ (result.ageClass = "recent" =>
            AgeElapsed(inp) < inp.minAge /\ result.status = "Held")
      /\ (result.ageClass = "boundary" =>
            AgeElapsed(inp) = inp.minAge /\
            result.status = PostAgeStatus(inp))
      /\ (result.ageClass = "mature" =>
            AgeElapsed(inp) > inp.minAge /\
            result.status = PostAgeStatus(inp))

InvalidTimestampOutcome ==
  /\ phase = 12
  /\ Input(12).createdAt = -1
  /\ current.status = "Held" /\ current.ageClass = "invalid"
  /\ current.reasons = {"invalidTimestamp"} /\ ~current.selection
  /\ committed = current /\ findings = {current}
  /\ ~\E s \in selected : s.key = current.key
InvalidTimestampHeld ==
  /\ (phase = 12 => InvalidTimestampOutcome)
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       (r.ageClass = "invalid" => r.status = "Held" /\ ~r.selection)
ClockBeforeCreationOutcome ==
  /\ phase = 13
  /\ Input(13).evaluatedAt < Input(13).createdAt
  /\ current.status = "Held" /\ current.ageClass = "future"
  /\ current.reasons = {"clockBeforeCreation"} /\ ~current.selection
  /\ committed = current /\ findings = {current}
  /\ ~\E s \in selected : s.key = Input(13).key
NegativeEvaluationTimestampOutcome ==
  /\ phase = 14
  /\ Input(14).evaluatedAt = -1
  /\ current.key = Input(14).key
  /\ current.inputId = 14
  /\ current.status = "Held" /\ current.ageClass = "invalid"
  /\ current.reasons = {"invalidTimestamp"} /\ ~current.selection
  /\ committed = current
  /\ findings = {current}
  /\ selected = {ResultFor(Input(5), 5)}

MissingTimestampRetryOutcome ==
  /\ phase = 16
  /\ current.inputId = 16
  /\ current.key = Input(16).key
  /\ previous = ResultFor(Input(15), 15)
  /\ previous.selection
  /\ previous.key = current.key
  /\ previous.status = "Eligible"
  /\ previous.scope = "complete"
  /\ previous.scopeBound
  /\ current.status = "Held" /\ current.ageClass = "missing"
  /\ reasonCounts.missingTimestamp = 1
  /\ reasonCounts.scopePartial = 0 /\ reasonCounts.scopeFailed = 0
  /\ current.reasons = {"missingTimestamp"} /\ ~current.selection
  /\ committed = current
  /\ "missingTimestamp" \in current.reasons
  /\ selected = {ResultFor(Input(5), 5)}
  /\ ~\E s \in selected : s.key = current.key
MissingTimestampRetryHeld ==
  /\ (phase = 16 => MissingTimestampRetryOutcome)
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       (r.inputId = 16 =>
          r.status = "Held" /\ r.ageClass = "missing" /\
          "missingTimestamp" \in r.reasons /\ ~r.selection)
NegativeEvaluationTimestampHeld ==
  /\ (phase = 14 => NegativeEvaluationTimestampOutcome)
  /\ \A r \in ({current, committed, previous} \cup selected \cup findings) :
       (r.evaluatedAt < 0 =>
           r.status = "Held" /\ r.ageClass = "invalid" /\
           "invalidTimestamp" \in r.reasons /\ ~r.selection)

ClockBeforeCreationHeld ==
  /\ (phase = 13 => ClockBeforeCreationOutcome)
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       (r.ageClass = "future" => r.status = "Held" /\ ~r.selection)
ScopeOperationOutcome ==
  /\ phase = 15
  /\ Input(15).scopeKey # Input(15).key
  /\ Input(15).scope = "complete"
  /\ ObservedScopeOutcome(15) = "complete"
  /\ ScopeAccountRegion(Input(15).scopeKey) = ResourceAccountRegion(Input(15).key)
  /\ ScopeLookupMatches(Input(15).scopeKey, ObservedScopeKey(15))
  /\ current.status = "Eligible"
  /\ current.selection
  /\ current.sourceScope = "otherOperation"
  /\ current.scopeObserved = "otherOperation"
  /\ current.scopeBound /\ current.scopeMatched
  /\ previous = ResultFor(Input(14), 14)
  /\ previous.status = "Held"
  /\ previous.key = current.key
  /\ selected = {ResultFor(Input(5), 5), current}
ScopeOperationMissingOutcome ==
  /\ phase = 20
  /\ Input(20).key = Input(15).key
  /\ Input(20).scopeKey = Input(15).scopeKey
  /\ Input(20).scope = "none"
  /\ ObservedScopeKey(20) = "k12"
  /\ ObservedScopeOutcome(20) = "complete"
  /\ ScopeOperation(Input(20).scopeKey) # ScopeOperation(ObservedScopeKey(20))
  /\ ScopeAccountRegion(Input(20).scopeKey) = ResourceAccountRegion(Input(20).key)
  /\ current.status = "Unknown" /\ current.scope = "missing"
  /\ current.reasons = {"scopeMissing"} /\ ~current.selection
  /\ reasonCounts.scopeMissing = 1
  /\ selected = {ResultFor(Input(5), 5)}
ScopeOperationDistinct ==
  /\ (phase = 15 => ScopeOperationOutcome)
  /\ (phase = 20 => ScopeOperationMissingOutcome)
  /\ \A r \in ({current, committed} \cup selected \cup findings) :
       (r.selection => r.scopeBound /\ r.scopeMatched)

Safety ==
  /\ TypeOK
  /\ AgeDecisionCorrect
  /\ AgeNeverAcceptsInvalidOrMissing
  /\ NilShape
  /\ WellFormedResults
  /\ OutcomeCorrect
  /\ CommittedCorrect
  /\ SelectedExact
  /\ SelectedBound
  /\ FindingsExact
  /\ CountsExact
  /\ ExclusionsExact
  /\ NoStaleResult
  /\ Provenance
  /\ RegisterPhaseOutcomes
  /\ RecentHeld
  /\ MissingTimestampHeld
  /\ NegativeEvaluationTimestampHeld
  /\ MissingTimestampRetryHeld
  /\ ScopeOperationDistinct
  /\ TagEvidenceReasonCounts
  /\ BoundaryIncluded
  /\ ActiveSuppressionIsSuppressed
  /\ ActiveSuppressionInvariant
  /\ NotApplicableActiveSuppressionIsUnknown
  /\ NotApplicableActiveSuppressionInvariant
  /\ ExpiryExcluded
  /\ ResourceClassPreserved
  /\ ScopeIntegrity
  /\ SelectionVerified
  /\ NoUnverifiedPublication
  /\ NoStalePublication
  /\ NoStaleSelection
  /\ NoStaleCounts
  /\ ExclusionKinds
  /\ ExclusionAuditable
  /\ ExpiredRuleAudited
  /\ ExplicitExclusionOmitted
  /\ InvalidTimestampHeld
  /\ ClockBeforeCreationHeld
  /\ UnknownAudited

HappyOutcome ==
  /\ phase = 2
  /\ current.attempt = 2 /\ current.inputId = 2 /\ current.key = "k1"
  /\ current.status = "Held" /\ current.ageClass = "recent"
  /\ current.resource = "eligible" /\ current.scope = "complete"
  /\ current.reasons = {"recent"} /\ ~current.selection
  /\ committed = current /\ findings = {current} /\ selected = {}
  /\ unknownCount = 0 /\ reasonCounts.recent = 1
  /\ reasonCounts.allowlistedTag = 0
FailureOutcome ==
  /\ phase = 4
  /\ current.attempt = 4 /\ current.inputId = 4 /\ current.key = "k2"
  /\ current.status = "Held" /\ current.ageClass = "missing"
  /\ current.resource = "eligible" /\ current.scope = "complete"
  /\ current.reasons = {"missingTimestamp"} /\ ~current.selection
  /\ committed = current /\ findings = {current} /\ selected = {}
  /\ unknownCount = 0 /\ reasonCounts.recent = 0
  /\ reasonCounts.allowlistedTag = 0 /\ reasonCounts.expired = 0
  /\ reasonCounts.missingTimestamp = 1
EdgeOutcome ==
  /\ phase = 5
  /\ current.attempt = 5 /\ current.inputId = 5 /\ current.key = "k3"
  /\ current.status = "Eligible" /\ current.ageClass = "boundary"
  /\ current.resource = "default" /\ current.scope = "complete"
  /\ current.reasons = {} /\ current.selection
  /\ committed = current /\ findings = {current}
  /\ selected = {ResultFor(Input(5), 5)} /\ unknownCount = 0
  /\ reasonCounts.operatorExcluded = 0

NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
NotReachedExplicitExclusion == ~ExplicitExclusionOutcome
NotReachedInvalidTimestamp == ~InvalidTimestampOutcome
NotReachedMissingTimestampRetry == ~MissingTimestampRetryOutcome
NotReachedNegativeEvaluationTimestamp == ~NegativeEvaluationTimestampOutcome
NotReachedClockBeforeCreation == ~ClockBeforeCreationOutcome
NotReachedScopeOperation == ~ScopeOperationOutcome
NotReachedActiveSuppression == ~ActiveSuppressionOutcome
NotReachedNotApplicableActiveSuppression == ~NotApplicableActiveSuppressionOutcome

====
