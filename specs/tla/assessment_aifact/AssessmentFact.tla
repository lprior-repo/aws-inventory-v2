---- MODULE AssessmentFact ----
EXTENDS Naturals, FiniteSets, Sequences

Identities == {"rule1:v1:subject1", "rule2:v1:subject1"}
Periods == {0, 1}
CoreTimes == 0..3
Times == 0..6
InvalidTime == 7
OtherInvalidTime == 8
InvalidTimes == {InvalidTime, OtherInvalidTime}
ObservedTimes == Times \cup InvalidTimes
NoCutoff == 9
ScopedZeroReview == "zero-rule-review-other-scope"
ScopedStaleReview == "stale-suppression-review-other-scope"
CoreFreshReviews == {"rule-review", "suppression-review"}
FreshReviews == CoreFreshReviews \cup {ScopedZeroReview}
LowerConfidenceAbsence == "absent-low-confidence"
OtherScopeLowConfidenceAbsence == "absent-other-scope-low-confidence"
RuleMismatchAbsence == "absent-rule-mismatch"
CutoffLowConfidenceAbsence == "cutoff-absent-low-confidence"
ConfidenceNearMiss == "cutoff-absent-changed-confidence"
ReasonNearMiss == "cutoff-absent-changed-reason"
ReferenceNearMiss == "cutoff-absent-changed-reference"
LowConfidenceReferenceNearMiss == "cutoff-absent-low-confidence-changed-reference"
AbsenceSources == {"absent", "absent-other-scope", LowerConfidenceAbsence, OtherScopeLowConfidenceAbsence,
                   RuleMismatchAbsence, CutoffLowConfidenceAbsence, ConfidenceNearMiss, ReasonNearMiss,
                   ReferenceNearMiss, LowConfidenceReferenceNearMiss}
CoreEnvelopes == {"gross", "zero", "absent", "absent-other-scope", "malformed-absent", "low-confidence", "uncertain"}
                 \cup CoreFreshReviews
StaleSuppressionReviews == {"stale-suppression-review", ScopedStaleReview}
Reviews == FreshReviews \cup StaleSuppressionReviews
StaleGross == "stale-gross"
StaleEvidence == {StaleGross} \cup StaleSuppressionReviews
ScopedPartialIncremental == "partial-incremental-other-scope"
ScopedUnreadableUncertain == "unreadable-uncertain-other-scope"
Unassessable == Reviews \cup {StaleGross, "uncertain", "incremental", ScopedPartialIncremental, ScopedUnreadableUncertain}
Gross200 == {"gross-other", "gross-other-scope"}
EqualGrossOtherScope == "gross-equal-other-scope"
MalformedGrossA == "malformed-gross"
MalformedGrossB == "malformed-gross-other-scope"
MalformedGrossInputs == {MalformedGrossA, MalformedGrossB}
MalformedInputs == {"malformed-absent"} \cup MalformedGrossInputs
Publishable == {"gross", "zero", "low-confidence", EqualGrossOtherScope} \cup Gross200
Envelopes == CoreEnvelopes \cup Unassessable \cup Publishable \cup AbsenceSources \cup MalformedGrossInputs
AdmittedEnvelopes == Envelopes \ MalformedInputs
NonAbsent == AdmittedEnvelopes \ AbsenceSources
RevocationInputs == Unassessable \cup AbsenceSources \cup {"malformed-absent"}
AddedEvidence == {"added", "replaced", "accepted-degraded-absence", "adverse-no-evidence", "merged-absence", "retained-provenance"}
Outcomes == AddedEvidence \cup {"initial", "conflict", "duplicate", "rejected-malformed-absence",
                              "rejected-malformed-gross", "rejected-clock", "rejected-stale-replay",
                              "rejected-unverified-zero"}
EvidenceTimes(pairs) == {pair[2] : pair \in pairs}
Keys == Identities \X Periods
Primary == <<"rule1:v1:subject1", 0>>
Adjacent == <<"rule1:v1:subject1", 1>>
ReviewKey == <<"rule2:v1:subject1", 0>>
ReviewAdjacent == <<"rule2:v1:subject1", 1>>
NoObservation == <<"empty", NoCutoff>>

VARIABLES selected, priorSelected, published, priorPublished, key, incoming, outcome, provenance,
          provenanceTimes, priorProvenance, cutoff, priorCutoff, tombstoneScope, priorTombstoneScope, observedAt,
          invalidReplays, priorInvalidReplays, lostScope, priorLostScope, lastOutcome, lastIncoming, lastKey, lastAt, step, scopeOrder
vars == <<selected, priorSelected, published, priorPublished, key, incoming, outcome, provenance,
          provenanceTimes, priorProvenance, cutoff, priorCutoff, tombstoneScope, priorTombstoneScope, observedAt,
          invalidReplays, priorInvalidReplays, lostScope, priorLostScope, lastOutcome, lastIncoming, lastKey, lastAt, step, scopeOrder>>
log == [k \in Keys |-> selected[k][1]]
prior == [k \in Keys |-> priorSelected[k][1]]

IsAbsence(e) == e \in AbsenceSources
SourceScope(e) ==
    IF e \in {"gross-other-scope", EqualGrossOtherScope, "absent-other-scope", OtherScopeLowConfidenceAbsence,
              ScopedZeroReview, ScopedStaleReview, ScopedPartialIncremental, ScopedUnreadableUncertain,
              MalformedGrossB} THEN "B" ELSE "A"
SourceScopes(pairs) == {SourceScope(pair[1]) : pair \in pairs}
AggregateScope(pairs) ==
    IF Cardinality(SourceScopes(pairs)) = 1
    THEN CHOOSE scope \in SourceScopes(pairs) : TRUE
    ELSE "unknown"
FindingScope(pairs, scopeLost) == IF scopeLost THEN "unknown" ELSE AggregateScope(pairs)
EffectiveScope(pairs, tombstone, scopeLost) == IF pairs = {} THEN tombstone ELSE FindingScope(pairs, scopeLost)
CurrentScope(k) == FindingScope(provenance[k], k \in lostScope)
RevocableRejection(e, scope) == e \in RevocationInputs \/ (e \in MalformedGrossInputs /\ SourceScope(e) # scope)
ScopeMismatch(pairs, e) == \E pair \in pairs : SourceScope(pair[1]) # SourceScope(e)
MergeAbsence(pairs, e, timestamp) ==
    IsAbsence(e) /\ \E pair \in pairs :
        IsAbsence(pair[1]) /\ pair[2] = timestamp /\ SourceScope(pair[1]) # SourceScope(e)
AbsenceConfidence(e) ==
    CASE e \in {LowerConfidenceAbsence, OtherScopeLowConfidenceAbsence, RuleMismatchAbsence,
                CutoffLowConfidenceAbsence, ReasonNearMiss, LowConfidenceReferenceNearMiss} -> 0
      [] e = ConfidenceNearMiss -> 899
      [] OTHER -> 900
AbsenceReason(e) == IF e \in {RuleMismatchAbsence, ReasonNearMiss} THEN "rule-mismatch" ELSE "field-absent"
Review(e) ==
    CASE e \in {"rule-review", ScopedZeroReview} -> <<"fresh", "rule">>
      [] e = "suppression-review" -> <<"fresh", "suppression">>
      [] e \in StaleSuppressionReviews -> <<"stale", "suppression">>
      [] IsAbsence(e) /\ AbsenceReason(e) = "rule-mismatch" -> <<"no-coverage", "rule">>
      [] OTHER -> <<"none", "none">>
RequiresReview(e) == Review(e)[2] # "none"
AbsenceAttributionOrder(e) ==
    CASE e = OtherScopeLowConfidenceAbsence -> 2
      [] e \in {"absent-other-scope", LowerConfidenceAbsence, RuleMismatchAbsence} -> 1
      [] OTHER -> 0
AbsenceReferenceOrder(e) == IF e \in {ReferenceNearMiss, LowConfidenceReferenceNearMiss} THEN 1 ELSE 0
PreferAbsence(old, selectedAt, e, timestamp) ==
    IF AbsenceReason(old) # AbsenceReason(e) THEN AbsenceReason(e) = "rule-mismatch"
    ELSE \/ AbsenceConfidence(e) < AbsenceConfidence(old)
         \/ /\ AbsenceConfidence(e) = AbsenceConfidence(old)
            /\ \/ timestamp < selectedAt
               \/ /\ timestamp = selectedAt
                  /\ \/ AbsenceAttributionOrder(e) < AbsenceAttributionOrder(old)
                     \/ /\ AbsenceAttributionOrder(e) = AbsenceAttributionOrder(old)
                        /\ AbsenceReferenceOrder(e) < AbsenceReferenceOrder(old)
RetainedAbsences(pairs) == {pair \in pairs : IsAbsence(pair[1])}
PreferredRetainedAbsence(absences) ==
    CHOOSE pair \in absences :
        \A other \in absences : ~PreferAbsence(pair[1], pair[2], other[1], other[2])
RanksScopedAbsences(through, pairs, scopeLost) ==
    /\ through # NoCutoff
    /\ FindingScope(pairs, scopeLost) = "unknown"
    /\ RetainedAbsences(pairs) # {}
ScopedSelection(through, pairs, provisional, scopeLost) ==
    IF RanksScopedAbsences(through, pairs, scopeLost)
    THEN PreferredRetainedAbsence(RetainedAbsences(pairs))
    ELSE provisional
CutoffAbsence(old, selectedAt, e, timestamp, through) ==
    /\ timestamp = through /\ IsAbsence(e)
    /\ \/ old = "empty"
       \/ IsAbsence(old) /\ selectedAt = through
AssessmentBasis == Publishable
Assessable(k) == log[k] \in AssessmentBasis /\ CurrentScope(k) # "unknown"
RevocationEligible(k) == log[k] \in AssessmentBasis
PriorAssessmentRevocationEligible == prior[key] \in AssessmentBasis
AssessmentWithdrawn == PriorAssessmentRevocationEligible /\ ~published[key] /\ log[key] # "empty"
AssessmentAction(k) ==
    IF log[k] = "empty" THEN "unavailable"
    ELSE IF CurrentScope(k) = "unknown" THEN "resolve-scope"
    ELSE IF log[k] = ScopedUnreadableUncertain THEN "restore-access"
    ELSE IF Review(log[k])[2] = "rule" THEN "review-rule"
    ELSE IF Review(log[k])[2] = "suppression" THEN "review-suppression"
    ELSE IF log[k] \in StaleEvidence THEN "refresh"
    ELSE IF Assessable(k) THEN "assess"
    ELSE "collect-missing"
AssessmentRevoked == PriorAssessmentRevocationEligible /\ ~published[key] /\ log[key] = "empty"
Basis(e) ==
    CASE e \in AbsenceSources -> <<"absent", 0>>
      [] e \in {"zero", ScopedZeroReview} -> <<"zero", 0>>
      [] e \in Reviews \cup {StaleGross, "gross", "low-confidence"} -> <<"gross", 100>>
      [] e \in Gross200 -> <<"gross", 200>>
      [] e = EqualGrossOtherScope -> <<"gross", 100>>
      [] e \in {"incremental", ScopedPartialIncremental} -> <<"incremental", 100>>
      [] e \in {"uncertain", ScopedUnreadableUncertain} -> <<"uncertain", 100>>
      [] OTHER -> <<e, 0>>
Conflict(old, new) ==
    \/ (old \in NonAbsent /\ new \in NonAbsent /\ Basis(old) # Basis(new))
    \/ (/\ old \in Reviews /\ new \in Reviews
        /\ Review(old)[1] = Review(new)[1]
        /\ Review(old)[2] # Review(new)[2])
RetainedConflict(pairs, e) == \E pair \in pairs : Conflict(pair[1], e)
MaxTime(left, right) == IF left >= right THEN left ELSE right
MaxObserved(left, right) ==
    IF left = NoCutoff THEN right
    ELSE IF right = NoCutoff THEN left
    ELSE MaxTime(left, right)
LatestTime(times) ==
    IF times = {} THEN NoCutoff
    ELSE CHOOSE timestamp \in times : \A other \in times : other <= timestamp
Replace(old, new) ==
    \/ (old \in Publishable /\ new \in FreshReviews)
    \/ (old \in Publishable \cup FreshReviews /\ new \in StaleEvidence)
    \/ (old = StaleGross /\ new \in StaleSuppressionReviews)
    \/ (old = "gross" /\ new = "low-confidence")

HistoricalAbsence(old, selectedAt, e, timestamp, through) ==
    /\ through # NoCutoff /\ old \in Publishable
    /\ IsAbsence(e) /\ AbsenceReason(e) = "field-absent" /\ timestamp < selectedAt

CompetingRecovery(old, selectedAt, e, timestamp, through) ==
    /\ through # NoCutoff /\ timestamp > through /\ timestamp # selectedAt
    /\ Basis(old) = Basis(e)
    /\ \/ old \in Publishable /\ e \in Publishable \cup {StaleGross}
       \/ old = StaleGross /\ e \in Publishable

RecoversAssessment(pairs, old, e, timestamp, through) ==
    /\ through # NoCutoff /\ timestamp > through
    /\ IsAbsence(old) /\ AbsenceReason(old) = "field-absent"
    /\ e \in Publishable /\ ~ScopeMismatch(pairs, e)
    /\ \A pair \in pairs : pair[2] < timestamp /\ ~RequiresReview(pair[1])

ProvisionalSelection(old, candidate, result, through) ==
    IF result = "retained-provenance" \/ HistoricalAbsence(old[1], old[2], candidate[1], candidate[2], through)
       \/ (IsAbsence(old[1]) /\ IsAbsence(candidate[1]) /\ ~PreferAbsence(old[1], old[2], candidate[1], candidate[2]))
    THEN old
    ELSE candidate

InitLedger(seededKeys) ==
    /\ selected = [k \in Keys |-> IF k \in seededKeys THEN <<"gross", 0>> ELSE NoObservation]
    /\ priorSelected = selected
    /\ provenance = [k \in Keys |-> IF k \in seededKeys THEN {<<"gross", 0>>} ELSE {}]
    /\ priorProvenance = provenance
    /\ provenanceTimes = [k \in Keys |-> EvidenceTimes(provenance[k])]
    /\ cutoff = [k \in Keys |-> NoCutoff] /\ priorCutoff = cutoff
    /\ tombstoneScope = [k \in Keys |-> "none"] /\ priorTombstoneScope = "none"
    /\ invalidReplays = {} /\ priorInvalidReplays = {}
    /\ lostScope = {} /\ priorLostScope = {}
    /\ published = [k \in Keys |-> k \in seededKeys] /\ priorPublished = published
    /\ key = Primary /\ incoming = "gross" /\ observedAt = 0
    /\ outcome = "initial" /\ lastOutcome = "initial"
    /\ lastIncoming = "gross" /\ lastKey = Primary /\ lastAt = 0 /\ step = 0
Init == InitLedger({Adjacent}) /\ scopeOrder = <<>>

Record(k, e, timestamp) ==
    LET old == selected[k][1]
        selectedAt == selected[k][2]
        through == cutoff[k]
        invalid == timestamp \in InvalidTimes
        malformed == e \in MalformedInputs
        scopeLost == k \in lostScope
        revocableRejection == RevocableRejection(e, EffectiveScope(provenance[k], tombstoneScope[k], scopeLost))
        replay == <<e, timestamp>> \in provenance[k]
        mergeAbsence == MergeAbsence(provenance[k], e, timestamp)
        historicalAbsence == HistoricalAbsence(old, selectedAt, e, timestamp, through)
        mergeHistoricalAbsence == historicalAbsence /\ ScopeMismatch(provenance[k], e)
        equalCutoffAbsence == CutoffAbsence(old, selectedAt, e, timestamp, through)
        candidate == <<e, timestamp>>
        admitted == provenance[k] \cup {candidate}
        admission ==
            IF invalid THEN "rejected-clock"
            ELSE IF e = "malformed-absent" THEN "rejected-malformed-absence"
            ELSE IF e \in MalformedGrossInputs THEN "rejected-malformed-gross"
            ELSE IF IsAbsence(e) /\ replay THEN "duplicate"
            ELSE IF through # NoCutoff /\ timestamp <= through /\ ~equalCutoffAbsence THEN "rejected-stale-replay"
            ELSE IF replay THEN "duplicate"
            ELSE IF RetainedConflict(provenance[k], e) THEN "conflict"
            ELSE IF mergeHistoricalAbsence THEN "merged-absence"
            ELSE IF historicalAbsence THEN "retained-provenance"
            ELSE IF mergeAbsence THEN "merged-absence"
            ELSE IF IsAbsence(e) /\ old \in Publishable THEN "adverse-no-evidence"
            ELSE IF IsAbsence(e) THEN "accepted-degraded-absence"
            ELSE IF old = "empty" THEN "added"
            ELSE IF CompetingRecovery(old, selectedAt, e, timestamp, through) THEN
                IF timestamp > selectedAt THEN "replaced" ELSE "retained-provenance"
            ELSE IF (~scopeLost /\ RecoversAssessment(provenance[k], old, e, timestamp, through)) \/ Replace(old, e)
                    \/ (through = NoCutoff /\ e = old /\ e \in Publishable /\ timestamp < selectedAt) THEN "replaced"
            ELSE "retained-provenance"
        selection ==
            IF admission \in AddedEvidence
            THEN ScopedSelection(through, admitted, ProvisionalSelection(selected[k], candidate, admission, through), scopeLost)
            ELSE selected[k]
        rejectsZero == admission \in AddedEvidence /\ Basis(selection[1]) = <<"zero", 0>>
                       /\ FindingScope(admitted, scopeLost) = "unknown"
        result == IF rejectsZero THEN "rejected-unverified-zero" ELSE admission
        fingerprint == <<k, e, timestamp>>
        tracksInvalid == invalid /\ revocableRejection /\ (old # "empty" \/ through # NoCutoff)
        survivingAbsences == RetainedAbsences(provenance[k])
        losesScope == /\ result = "conflict" /\ old \in AssessmentBasis /\ through # NoCutoff
                      /\ ScopeMismatch(provenance[k], e) /\ survivingAbsences # {}
        revokes == /\ ~losesScope /\ old \in AssessmentBasis
                   /\ \/ tracksInvalid /\ fingerprint \notin invalidReplays
                      \/ ~invalid /\ malformed /\ revocableRejection /\ (through = NoCutoff \/ timestamp > through)
                      \/ result \in {"conflict", "rejected-unverified-zero"}
                         /\ (e \in Unassessable \/ ScopeMismatch(provenance[k], e))
    IN
    /\ UNCHANGED scopeOrder
    /\ step' = step + 1
    /\ key' = k /\ incoming' = e /\ observedAt' = timestamp /\ priorSelected' = selected
    /\ priorPublished' = published /\ priorProvenance' = provenance /\ priorCutoff' = cutoff
    /\ priorTombstoneScope' = tombstoneScope[k]
    /\ priorInvalidReplays' = invalidReplays
    /\ invalidReplays' = IF tracksInvalid THEN invalidReplays \cup {fingerprint} ELSE invalidReplays
    /\ lastOutcome' = outcome /\ lastIncoming' = incoming /\ lastKey' = key /\ lastAt' = observedAt
    /\ outcome' = result
    /\ priorLostScope' = lostScope
    /\ lostScope' = IF losesScope THEN lostScope \cup {k} ELSE lostScope
    /\ provenance' = IF revokes THEN [provenance EXCEPT ![k] = {}]
                     ELSE IF result \in AddedEvidence THEN [provenance EXCEPT ![k] = admitted]
                     ELSE provenance
    /\ selected' = IF losesScope THEN [selected EXCEPT ![k] = PreferredRetainedAbsence(survivingAbsences)]
                   ELSE IF revokes THEN [selected EXCEPT ![k] = NoObservation]
                   ELSE IF result \in AddedEvidence THEN [selected EXCEPT ![k] = selection]
                   ELSE selected
    /\ published' = [published EXCEPT ![k] =
        (selected'[k][1] \in Publishable /\ FindingScope(provenance'[k], k \in lostScope') # "unknown")]
    /\ provenanceTimes' = IF revokes THEN [provenanceTimes EXCEPT ![k] = {}]
                          ELSE IF result \in AddedEvidence THEN [provenanceTimes EXCEPT ![k] = @ \cup {timestamp}]
                          ELSE provenanceTimes
    /\ tombstoneScope' = IF revokes THEN [tombstoneScope EXCEPT ![k] = CurrentScope(k)]
                        ELSE IF old = "empty" /\ through # NoCutoff /\ result \in AddedEvidence
                        THEN [tombstoneScope EXCEPT ![k] = "none"]
                        ELSE tombstoneScope
    /\ cutoff' = IF revokes
                 THEN [cutoff EXCEPT ![k] = MaxObserved(MaxObserved(through, LatestTime(provenanceTimes[k])),
                                                       IF invalid THEN NoCutoff ELSE timestamp)]
                 ELSE IF ~invalid /\ malformed /\ revocableRejection /\ through # NoCutoff
                 THEN [cutoff EXCEPT ![k] = MaxTime(through, timestamp)]
                 ELSE cutoff
Next ==
    \/ /\ step < 3
       /\ \E k \in Keys, e \in CoreEnvelopes, timestamp \in CoreTimes \cup {InvalidTime} : Record(k, e, timestamp)
    \/ step = 3 /\ UNCHANGED vars
Spec == Init /\ [][Next]_vars

HiddenConflictCases ==
    << <<Primary, "gross", 1, "added">>,
       <<Primary, "absent", 2, "adverse-no-evidence">>,
       <<Primary, "gross-other", 3, "conflict">>,
       <<Primary, "zero", 3, "conflict">>,
       <<Primary, "incremental", 3, "conflict">>,
       <<Primary, "uncertain", 3, "conflict">>,
       <<Primary, "gross", 1, "duplicate">>,
       <<Primary, "gross", 3, "retained-provenance">>,
       <<ReviewKey, "rule-review", 1, "added">>,
       <<ReviewKey, "absent", 2, "accepted-degraded-absence">>,
       <<ReviewKey, "stale-suppression-review", 3, "retained-provenance">>,
       <<ReviewKey, "suppression-review", 3, "conflict">>,
       <<ReviewKey, "rule-review", 1, "duplicate">>,
       <<ReviewAdjacent, "suppression-review", 1, "added">>,
       <<ReviewAdjacent, StaleGross, 2, "replaced">>,
       <<ReviewAdjacent, "stale-suppression-review", 3, "replaced">> >>
ThreeArrivalOrders(inputs) ==
    {order \in inputs \X inputs \X inputs : {order[i] : i \in 1..3} = inputs}
CrossScopeInputs == {"gross", "gross-other-scope", "absent"}
CrossScopeOrders == ThreeArrivalOrders(CrossScopeInputs)
CrossScopeReplays == <<"absent", "gross", "gross-other-scope">>
CrossScopeTime == 1
AbsenceCutoff == 3
AbsenceReselectionAt == 4
AbsenceRecoveryAt == 5
AbsenceMergeOrders ==
    {<<"absent", "absent-other-scope">>, <<"absent-other-scope", "absent">>,
     <<"absent", LowerConfidenceAbsence>>, <<CutoffLowConfidenceAbsence, RuleMismatchAbsence>>}
ReselectsAbsence(order) == order[2] \in {LowerConfidenceAbsence, RuleMismatchAbsence}
AbsenceNearMiss(order) == IF order[2] = LowerConfidenceAbsence THEN ConfidenceNearMiss ELSE ReasonNearMiss
AbsenceMergeCases(order) ==
    LET reselects == ReselectsAbsence(order)
        original == <<order[1], AbsenceCutoff>>
        second == <<order[2], IF reselects THEN AbsenceReselectionAt ELSE AbsenceCutoff>>
        attemptedRecovery == <<"zero", AbsenceRecoveryAt>>
        nearMiss == <<AbsenceNearMiss(order), AbsenceCutoff>>
        referenceNearMiss == <<IF order[1] = "absent" THEN ReferenceNearMiss ELSE LowConfidenceReferenceNearMiss,
                               AbsenceCutoff>>
        cutoffZero == <<"zero", AbsenceCutoff>>
        prefix == << <<"gross", 0>>, <<"gross-other-scope", AbsenceCutoff>>,
                    original, second, original, second,
                    <<"gross", 0>>, <<"gross-other-scope", AbsenceCutoff>>, cutoffZero >>
    IN IF reselects
       THEN prefix \o <<nearMiss, attemptedRecovery, original, second, attemptedRecovery, nearMiss,
                        cutoffZero, referenceNearMiss>>
       ELSE prefix
AbsenceMergeEnd == Len(AbsenceMergeCases(<<"absent", LowerConfidenceAbsence>>))
RetainedCutoffOrders == {<<"absent">>, <<RuleMismatchAbsence>>}
RetainedCutoffCases(absence) ==
    LET nearMiss == IF absence = "absent" THEN RuleMismatchAbsence ELSE "absent"
    IN << <<"zero", 1>>, <<"malformed-absent", 2>>, <<absence, 2>>, <<"malformed-absent", 4>>,
          <<absence, 2>>, <<nearMiss, 2>>, <<"zero", 3>>, <<"zero", 5>> >>
RetainedCutoffEnd == Len(RetainedCutoffCases("absent"))
ScopedTombstoneOrder == <<MalformedGrossB>>
ScopedTombstoneCases ==
    << <<"gross", 1>>, <<MalformedGrossB, 2>>, <<MalformedGrossA, 4>>, <<MalformedGrossB, 4>>,
       <<"gross", 3>>, <<"gross", 4>>, <<"gross", 5>> >>
ScopedTombstoneEnd == Len(ScopedTombstoneCases)
UnknownScopeConflictCases ==
    << <<"gross", 0>>, <<EqualGrossOtherScope, 1>>, <<"gross-other", 2>>,
       <<"gross", 3>>, <<EqualGrossOtherScope, 1>>, <<"gross-other", 2>>, <<"gross", 3>> >>
StaleGrossRecoveryOrders == {<<StaleGross, "gross">>, <<"gross", StaleGross>>}
PostRecoveryOrders == StaleGrossRecoveryOrders \cup {<<"zero", "absent">>, <<"absent", "zero">>}
RecoveryCutoffAbsence == <<"absent", 2>>
RecoveryTombstone(e) == << <<e, 1>>, <<"malformed-absent", 2>> >>
RecoveryPrefix(e) == RecoveryTombstone(e) \o <<RecoveryCutoffAbsence>>
PostRecoveryCases(order) ==
    LET grossRecovery == order \in StaleGrossRecoveryOrders
        fresh == IF grossRecovery THEN <<"gross", 4>> ELSE <<"zero", 5>>
        older == IF grossRecovery THEN <<StaleGross, 3>> ELSE <<"absent", 3>>
        arrivals == IF order[1] = fresh[1] THEN <<fresh, older>> ELSE <<older, fresh>>
    IN RecoveryPrefix(fresh[1]) \o arrivals \o <<older, <<older[1], 5>>>>
OlderRecovery == <<"zero", 3>>
OrdinaryAbsence == <<"absent", 4>>
NewerRecovery == <<"zero", 5>>
CompetingRecoveryArrivals == [early |-> OlderRecovery, absence |-> OrdinaryAbsence, late |-> NewerRecovery]
CompetingRecoveryOrders == ThreeArrivalOrders(DOMAIN CompetingRecoveryArrivals)
CompetingRecoveryCases(order) ==
    RecoveryPrefix("zero") \o [i \in 1..3 |-> CompetingRecoveryArrivals[order[i]]]
    \o <<OrdinaryAbsence, OlderRecovery, NewerRecovery, RecoveryCutoffAbsence>>
HistoricalCrossScopeOrders == {<<"zero", "absent-other-scope">>, <<"absent-other-scope", "zero">>}
HistoricalCrossScopeAbsence == <<"absent-other-scope", 3>>
HistoricalCrossScopeCases(order) ==
    LET arrivals == IF order[1] = "zero" THEN <<NewerRecovery, HistoricalCrossScopeAbsence>>
                    ELSE <<HistoricalCrossScopeAbsence, NewerRecovery>>
    IN RecoveryPrefix("zero") \o arrivals \o <<<<"zero", 6>>, HistoricalCrossScopeAbsence, NewerRecovery>>
ScopedRecoveryArrivals == [gross |-> << <<"gross", 3>>, <<EqualGrossOtherScope, 4>> >>,
                           review |-> << <<"zero", 3>>, <<ScopedZeroReview, 4>> >>,
                           stale |-> << <<"gross", 5>>, <<ScopedStaleReview, 5>> >>,
                           tie |-> << NewerRecovery, <<"absent-other-scope", 5>> >>]
RecoveryDirections == {"recovery-first", "scope-first"}
ScopedRecoveryOrders == (DOMAIN ScopedRecoveryArrivals) \X RecoveryDirections
RecoveryArrivesFirst(order) == order[2] = "recovery-first"
ReversePair(pair) == <<pair[2], pair[1]>>
OrderedArrivals(order, inputs) == IF RecoveryArrivesFirst(order) THEN inputs ELSE ReversePair(inputs)
ScopedRecoveryCases(order) ==
    LET inputs == ScopedRecoveryArrivals[order[1]]
        prefix == RecoveryPrefix(inputs[1][1])
        arrivals == OrderedArrivals(order, inputs)
        tiedAbsences == << <<LowerConfidenceAbsence, 5>>, <<OtherScopeLowConfidenceAbsence, 5>> >>
        preferences == IF order[1] # "tie" THEN <<>>
                       ELSE IF RecoveryArrivesFirst(order) THEN tiedAbsences ELSE ReversePair(tiedAbsences)
    IN prefix \o arrivals \o preferences \o <<RecoveryCutoffAbsence>> \o arrivals \o preferences \o <<prefix[1]>>
UnverifiedZeroOrder == <<"unverified-zero">>
UnverifiedZeroCases ==
    << <<"zero", 1>>, <<"malformed-absent", 2>>, <<"zero", 3>>, <<ScopedZeroReview, 4>>,
       <<"zero", 3>>, <<"zero", 5>>, <<"zero", 5>> >>
BareRecoveryInputs == << <<"gross", 4>>, <<StaleGross, 3>> >>
BareRecoveryOrders == {"bare-recovery"} \X RecoveryDirections
BareRecoveryCases(order) ==
    RecoveryTombstone("gross") \o OrderedArrivals(order, BareRecoveryInputs)
    \o BareRecoveryInputs \o << <<"gross", 2>> >>
ConflictRecovery == <<"gross", 5>>
ConflictScopeLossAdverse == [partial |-> <<ScopedPartialIncremental, 6>>, unreadable |-> <<ScopedUnreadableUncertain, 5>>]
ConflictScopeLossOrders == (DOMAIN ConflictScopeLossAdverse) \X RecoveryDirections \X {"single", "ranked"}
RankedCutoffAbsence == <<CutoffLowConfidenceAbsence, 2>>
ConflictScopeLossAbsences(order) ==
    IF order[3] = "ranked" THEN <<RecoveryCutoffAbsence, RankedCutoffAbsence>> ELSE <<RecoveryCutoffAbsence>>
ConflictScopeLossCases(order) ==
    LET arrivals == OrderedArrivals(order, <<ConflictRecovery, ConflictScopeLossAdverse[order[1]]>>)
        absences == ConflictScopeLossAbsences(order)
    IN RecoveryTombstone("gross") \o absences \o arrivals
       \o absences \o arrivals \o << <<"gross", 1>>, <<"gross", 2>> >>
AbsenceSuiteOrders ==
    {<<>>, ScopedTombstoneOrder, UnverifiedZeroOrder} \cup AbsenceMergeOrders \cup RetainedCutoffOrders
    \cup PostRecoveryOrders \cup CompetingRecoveryOrders \cup HistoricalCrossScopeOrders \cup ScopedRecoveryOrders
    \cup BareRecoveryOrders \cup ConflictScopeLossOrders
CrossScopeEnd == 3 + Len(CrossScopeReplays)
CrossScopeNext ==
    \/ step < 3 /\ Record(Primary, scopeOrder[step + 1], CrossScopeTime)
    \/ step \in 3..(CrossScopeEnd - 1) /\ Record(Primary, CrossScopeReplays[step - 2], CrossScopeTime)
    \/ step = CrossScopeEnd /\ UNCHANGED vars
CrossScopeInit == InitLedger({Adjacent}) /\ scopeOrder \in CrossScopeOrders
CrossScopeSpec == CrossScopeInit /\ [][CrossScopeNext]_vars /\ WF_vars(CrossScopeNext)
AbsenceMergeNext ==
    LET cases == CASE scopeOrder = <<>> -> UnknownScopeConflictCases
                   [] scopeOrder \in RetainedCutoffOrders -> RetainedCutoffCases(scopeOrder[1])
                   [] scopeOrder = ScopedTombstoneOrder -> ScopedTombstoneCases
                   [] scopeOrder \in PostRecoveryOrders -> PostRecoveryCases(scopeOrder)
                   [] scopeOrder \in CompetingRecoveryOrders -> CompetingRecoveryCases(scopeOrder)
                   [] scopeOrder \in HistoricalCrossScopeOrders -> HistoricalCrossScopeCases(scopeOrder)
                   [] scopeOrder \in ScopedRecoveryOrders -> ScopedRecoveryCases(scopeOrder)
                   [] scopeOrder \in BareRecoveryOrders -> BareRecoveryCases(scopeOrder)
                   [] scopeOrder \in ConflictScopeLossOrders -> ConflictScopeLossCases(scopeOrder)
                   [] scopeOrder = UnverifiedZeroOrder -> UnverifiedZeroCases
                   [] OTHER -> AbsenceMergeCases(scopeOrder)
    IN \/ /\ step < Len(cases)
          /\ LET input == cases[step + 1]
             IN Record(Primary, input[1], input[2])
       \/ step = Len(cases) /\ UNCHANGED vars
AbsenceMergeInit == InitLedger({Adjacent}) /\ scopeOrder \in AbsenceSuiteOrders
AbsenceMergeSpec == AbsenceMergeInit /\ [][AbsenceMergeNext]_vars /\ WF_vars(AbsenceMergeNext)
RetainedConflictInit == InitLedger({Adjacent}) /\ scopeOrder \in ({<<>>} \cup CrossScopeOrders)
RetainedConflictNext ==
    IF scopeOrder # <<>> THEN CrossScopeNext
    ELSE \/ /\ step < Len(HiddenConflictCases)
            /\ LET input == HiddenConflictCases[step + 1]
               IN Record(input[1], input[2], input[3])
         \/ step = Len(HiddenConflictCases) /\ UNCHANGED vars
RetainedConflictSpec ==
    RetainedConflictInit /\ [][RetainedConflictNext]_vars /\ WF_vars(RetainedConflictNext)
HiddenConflictWitnessCompletes == <> (scopeOrder # <<>> \/ step = Len(HiddenConflictCases))
CrossScopeWitnessCompletes == <> (scopeOrder = <<>> \/ step = CrossScopeEnd)
AbsenceMergeWitnessCompletes ==
    <> (IF scopeOrder \in AbsenceMergeOrders THEN step = Len(AbsenceMergeCases(scopeOrder)) ELSE TRUE)
RetainedCutoffWitnessCompletes ==
    <> (scopeOrder \notin RetainedCutoffOrders \/ step = RetainedCutoffEnd)
ScopedTombstoneWitnessCompletes ==
    <> (scopeOrder # ScopedTombstoneOrder \/ step = ScopedTombstoneEnd)
UnknownScopeConflictWitnessCompletes ==
    <> (scopeOrder # <<>> \/ step = Len(UnknownScopeConflictCases))
PostRecoveryWitnessCompletes ==
    <> (IF scopeOrder \in PostRecoveryOrders THEN step = Len(PostRecoveryCases(scopeOrder)) ELSE TRUE)
RecoveryOrderingWitnessCompletes ==
    <> (CASE scopeOrder \in CompetingRecoveryOrders -> step = Len(CompetingRecoveryCases(scopeOrder))
          [] scopeOrder \in HistoricalCrossScopeOrders -> step = Len(HistoricalCrossScopeCases(scopeOrder))
          [] OTHER -> TRUE)

TombstoneAdvancePath ==
    \/ step = 3 /\ incoming = "malformed-absent"
    \/ step = 4 /\ lastIncoming = "malformed-absent" /\ incoming = "zero" /\ observedAt = 3
    \/ step \in 5..6
PrimaryRecoveryNext ==
    /\ key = Primary
    /\ \/ step = 0 /\ Record(Primary, "gross", 1)
       \/ step = 1 /\ Record(Primary, "malformed-absent", 2)
       \/ step = 2 /\ \E e \in {"gross", "malformed-absent"} : Record(Primary, e, 3)
       \/ /\ step = 3
          /\ IF TombstoneAdvancePath THEN Record(Primary, "zero", 3)
             ELSE \/ \E e \in {"gross", "zero", "malformed-absent"}, timestamp \in 1..2 : Record(Primary, e, timestamp)
                  \/ Record(Primary, "gross", 3)
       \/ /\ step = 4
          /\ IF TombstoneAdvancePath THEN Record(Primary, "absent", 3) ELSE UNCHANGED vars
       \/ step = 5 /\ Record(Primary, "zero", 4)
       \/ step = 6 /\ UNCHANGED vars

SeedRecoveryNext ==
    \/ step = 0 /\ Record(Adjacent, "absent", InvalidTime)
    \/ /\ key = Adjacent
       /\ \/ step = 1 /\ Record(Adjacent, "gross", 3)
          \/ /\ step = 2
             /\ \/ Record(Adjacent, "absent", InvalidTime)
                \/ Record(Adjacent, "absent", OtherInvalidTime)
                \/ Record(Adjacent, "malformed-absent", InvalidTime)
          \/ /\ step = 3
             /\ IF incoming = "absent" /\ observedAt = InvalidTime
                THEN Record(Adjacent, "gross", 0)
                ELSE UNCHANGED vars
          \/ step = 4 /\ Record(Adjacent, "gross", 3)
          \/ step = 5 /\ UNCHANGED vars

RecoveryNext == PrimaryRecoveryNext \/ SeedRecoveryNext
RecoverySpec == Init /\ [][RecoveryNext]_vars

TypeOK ==
    /\ selected \in [Keys -> (AdmittedEnvelopes \X Times) \cup {NoObservation}]
    /\ priorSelected \in [Keys -> (AdmittedEnvelopes \X Times) \cup {NoObservation}]
    /\ provenance \in [Keys -> SUBSET (AdmittedEnvelopes \X Times)]
    /\ provenanceTimes \in [Keys -> SUBSET Times]
    /\ priorProvenance \in [Keys -> SUBSET (AdmittedEnvelopes \X Times)]
    /\ cutoff \in [Keys -> Times \cup {NoCutoff}]
    /\ priorCutoff \in [Keys -> Times \cup {NoCutoff}]
    /\ tombstoneScope \in [Keys -> {"none", "unknown", "A", "B"}]
    /\ priorTombstoneScope \in {"none", "unknown", "A", "B"}
    /\ invalidReplays \subseteq (Keys \X (RevocationInputs \cup MalformedGrossInputs) \X InvalidTimes)
    /\ priorInvalidReplays \subseteq (Keys \X (RevocationInputs \cup MalformedGrossInputs) \X InvalidTimes)
    /\ lostScope \subseteq Keys /\ priorLostScope \subseteq Keys
    /\ \A k \in Keys :
        /\ k \in lostScope => cutoff[k] # NoCutoff /\ IsAbsence(log[k])
        /\ (log[k] = "empty") <=> (provenance[k] = {})
        /\ log[k] # "empty" => selected[k] \in provenance[k]
        /\ (tombstoneScope[k] # "none") <=> (log[k] = "empty" /\ cutoff[k] # NoCutoff)
    /\ observedAt \in ObservedTimes /\ lastAt \in ObservedTimes
    /\ published \in [Keys -> BOOLEAN]
    /\ priorPublished \in [Keys -> BOOLEAN]
    /\ key \in Keys /\ incoming \in Envelopes
    /\ step \in 0..MaxTime(Len(HiddenConflictCases), MaxTime(AbsenceMergeEnd, RetainedCutoffEnd))
    /\ scopeOrder \in AbsenceSuiteOrders \cup CrossScopeOrders
    /\ outcome \in Outcomes /\ lastOutcome \in Outcomes
    /\ lastIncoming \in Envelopes /\ lastKey \in Keys
StoredKeyPresent ==
    outcome \in {"added", "replaced"} => log[key] # "empty"
AdmissibleInput ==
    /\ step > 0
    /\ observedAt \in Times
    /\ incoming \notin MalformedInputs
    /\ \/ priorCutoff[key] = NoCutoff
       \/ observedAt > priorCutoff[key]
       \/ IsAbsence(incoming) /\ <<incoming, observedAt>> \in priorProvenance[key]
       \/ CutoffAbsence(prior[key], priorSelected[key][2], incoming, observedAt, priorCutoff[key])
ExactReplayInput ==
    /\ AdmissibleInput
    /\ <<incoming, observedAt>> \in priorProvenance[key]
NewAbsenceInput ==
    /\ AdmissibleInput
    /\ IsAbsence(incoming)
    /\ <<incoming, observedAt>> \notin priorProvenance[key]
HistoricalAbsenceInput ==
    /\ NewAbsenceInput
    /\ HistoricalAbsence(prior[key], priorSelected[key][2], incoming, observedAt, priorCutoff[key])
MergedAbsenceInput ==
    /\ NewAbsenceInput
    /\ IF HistoricalAbsenceInput THEN ScopeMismatch(priorProvenance[key], incoming)
       ELSE MergeAbsence(priorProvenance[key], incoming, observedAt)
OrdinaryAssessmentSelectsEarliest ==
    AdmissibleInput /\ ~ExactReplayInput /\ priorCutoff[key] = NoCutoff
    /\ incoming = prior[key] /\ incoming \in Publishable =>
        selected[key] = <<incoming, IF observedAt < priorSelected[key][2] THEN observedAt ELSE priorSelected[key][2]>>
LedgerUnchanged ==
    /\ selected = priorSelected
    /\ published = priorPublished
    /\ provenance = priorProvenance
    /\ provenanceTimes = [k \in Keys |-> EvidenceTimes(priorProvenance[k])]
    /\ cutoff = priorCutoff
    /\ tombstoneScope[key] = priorTombstoneScope
    /\ invalidReplays = priorInvalidReplays
    /\ lostScope = priorLostScope
RanksCurrentAdmission ==
    RanksScopedAbsences(priorCutoff[key], priorProvenance[key] \cup {<<incoming, observedAt>>}, key \in priorLostScope)
ScopedRecoveryRanksRetainedAbsences ==
    \A k \in Keys :
        RanksScopedAbsences(cutoff[k], provenance[k], k \in lostScope) =>
            /\ IsAbsence(log[k]) /\ ~published[k] /\ AssessmentAction(k) = "resolve-scope"
            /\ \A pair \in RetainedAbsences(provenance[k]) :
                ~PreferAbsence(log[k], selected[k][2], pair[1], pair[2])
ConflictLosesScopeWithAbsences ==
    /\ outcome = "conflict" /\ PriorAssessmentRevocationEligible /\ priorCutoff[key] # NoCutoff
    /\ ScopeMismatch(priorProvenance[key], incoming) /\ RetainedAbsences(priorProvenance[key]) # {}
    /\ key \notin priorLostScope
ReplacedLogMatchesCur ==
    /\ outcome \in {"added", "replaced"} /\ ~RanksCurrentAdmission => selected[key] = <<incoming, observedAt>>
    /\ outcome = "accepted-degraded-absence" => log[key] \in AbsenceSources
    /\ outcome = "adverse-no-evidence" => log[key] \in AbsenceSources
    /\ (outcome = "merged-absence") <=> MergedAbsenceInput
    /\ outcome = "merged-absence" =>
         /\ IsAbsence(log[key]) /\ ~published[key]
         /\ provenance[key] = priorProvenance[key] \cup {<<incoming, observedAt>>}
         /\ HistoricalAbsenceInput => RanksCurrentAdmission /\ cutoff = priorCutoff
         /\ ~RanksCurrentAdmission => log[key] \in {prior[key], incoming}
    /\ outcome = "rejected-stale-replay" =>
         /\ priorCutoff[key] # NoCutoff
         /\ observedAt <= priorCutoff[key]
         /\ log[key] = prior[key]
         /\ published[key] = priorPublished[key]
         /\ provenance[key] = priorProvenance[key]
         /\ cutoff[key] = priorCutoff[key]
    /\ (outcome = "duplicate") <=> ExactReplayInput
    /\ ExactReplayInput => LedgerUnchanged
    /\ HistoricalAbsenceInput /\ ~MergedAbsenceInput => outcome = "retained-provenance"
    /\ outcome = "retained-provenance" =>
         /\ ~RanksCurrentAdmission => selected = priorSelected
         /\ provenance[key] = priorProvenance[key] \cup {<<incoming, observedAt>>}
         /\ cutoff = priorCutoff
    /\ (outcome = "conflict") <=>
         (AdmissibleInput /\ ~ExactReplayInput /\ RetainedConflict(priorProvenance[key], incoming))
    /\ outcome = "rejected-unverified-zero" =>
         /\ AdmissibleInput /\ ~ExactReplayInput /\ ~RetainedConflict(priorProvenance[key], incoming)
         /\ ScopeMismatch(priorProvenance[key], incoming)
    /\ outcome \in {"conflict", "rejected-unverified-zero"} =>
         IF ConflictLosesScopeWithAbsences
         THEN /\ AssessmentAction(key) = "resolve-scope" /\ ~published[key] /\ IsAbsence(log[key])
              /\ lostScope = priorLostScope \cup {key}
              /\ provenance = priorProvenance /\ cutoff = priorCutoff
              /\ tombstoneScope[key] = priorTombstoneScope /\ invalidReplays = priorInvalidReplays
         ELSE IF PriorAssessmentRevocationEligible /\ (incoming \in Unassessable \/ ScopeMismatch(priorProvenance[key], incoming))
         THEN /\ log[key] = "empty" /\ ~published[key] /\ provenance[key] = {}
              /\ cutoff[key] = MaxObserved(MaxObserved(priorCutoff[key], LatestTime(EvidenceTimes(priorProvenance[key]))), observedAt)
              /\ invalidReplays = priorInvalidReplays
         ELSE LedgerUnchanged
RetainedEvidenceCompatible ==
    \A k \in Keys : \A pair \in provenance[k] : ~RetainedConflict(provenance[k], pair[1])
HiddenConflictWitness ==
    scopeOrder = <<>> /\ step > 0 =>
        LET input == HiddenConflictCases[step]
            expected == input[4]
        IN
        /\ <<key, incoming, observedAt>> = <<input[1], input[2], input[3]>>
        /\ outcome = expected
        /\ key # ReviewAdjacent /\ expected # "added" => log[key] = "absent" /\ ~published[key]
        /\ key = ReviewKey /\ expected = "added" =>
            /\ selected[key] = <<"rule-review", 1>> /\ ~published[key]
            /\ AssessmentAction(key) = "review-rule"
        /\ key = ReviewAdjacent =>
            /\ selected[key] = <<incoming, observedAt>> /\ ~published[key]
            /\ AssessmentAction(key) = (IF incoming = StaleGross THEN "refresh" ELSE "review-suppression")
        /\ expected = "conflict" =>
            /\ prior[key] = "absent"
            /\ ~Conflict(prior[key], incoming)
            /\ LedgerUnchanged
UnknownScopeConflictWitness ==
    scopeOrder = <<>> /\ step > 0 =>
        /\ step \in 1..Len(UnknownScopeConflictCases)
        /\ key = Primary /\ <<incoming, observedAt>> = UnknownScopeConflictCases[step]
        /\ CASE step = 1 ->
                 /\ outcome = "added" /\ published[Primary] /\ Assessable(Primary) /\ RevocationEligible(Primary)
             [] step = 2 ->
                 /\ Basis("gross") = Basis(EqualGrossOtherScope)
                 /\ SourceScope("gross") = "A" /\ SourceScope(EqualGrossOtherScope) = "B"
                 /\ outcome = "retained-provenance"
                 /\ provenance[Primary] = {<<"gross", 0>>, <<EqualGrossOtherScope, 1>>}
                 /\ AggregateScope(provenance[Primary]) = "unknown"
                 /\ ~published[Primary] /\ ~Assessable(Primary) /\ RevocationEligible(Primary)
                 /\ AssessmentWithdrawn /\ cutoff[Primary] = NoCutoff
                 /\ AssessmentAction(Primary) = "resolve-scope"
             [] step = 3 ->
                 /\ Basis("gross-other") # Basis("gross")
                 /\ outcome = "conflict"
                 /\ priorProvenance[Primary] = {<<"gross", 0>>, <<EqualGrossOtherScope, 1>>}
                 /\ PriorAssessmentRevocationEligible /\ ~priorPublished[Primary]
                 /\ AssessmentRevoked /\ log[Primary] = "empty" /\ ~published[Primary]
                 /\ cutoff[Primary] = 2 /\ provenance[Primary] = {}
             [] OTHER ->
                 /\ outcome = (CASE step = 4 -> "added"
                                 [] step = 7 -> "duplicate"
                                 [] OTHER -> "rejected-stale-replay")
                 /\ step = 4 => prior[Primary] = "empty" /\ observedAt > priorCutoff[Primary]
                 /\ step > 4 => LedgerUnchanged
                 /\ cutoff[Primary] = 2 /\ log[Primary] = "gross" /\ published[Primary]
                 /\ provenance[Primary] = {<<"gross", 3>>}
                 /\ AssessmentAction(Primary) = "assess"
CrossScopeWitness ==
    scopeOrder # <<>> /\ step > 0 =>
        LET absenceFirst == scopeOrder[1] = "absent"
            absenceLast == scopeOrder[3] = "absent"
            firstGross == IF absenceFirst THEN scopeOrder[2] ELSE scopeOrder[1]
            aggregateScope == IF absenceLast THEN "A"
                              ELSE IF SourceScope(firstGross) = "A" THEN "A" ELSE "unknown"
            replayed == IF step > 3 THEN CrossScopeReplays[step - 3] ELSE "absent"
        IN
        /\ step \in 1..CrossScopeEnd
        /\ key = Primary /\ observedAt = CrossScopeTime
        /\ incoming = (IF step <= 3 THEN scopeOrder[step] ELSE replayed)
        /\ CASE step = 1 -> outcome = (IF absenceFirst THEN "accepted-degraded-absence" ELSE "added")
             [] step = 2 ->
                 /\ AssessmentRevoked = absenceLast
                 /\ IF absenceLast
                    THEN /\ outcome = "conflict"
                         /\ log[Primary] = "empty" /\ ~published[Primary]
                         /\ cutoff[Primary] = CrossScopeTime /\ provenance[Primary] = {}
                    ELSE /\ outcome = (IF absenceFirst THEN "retained-provenance" ELSE "adverse-no-evidence")
                         /\ AggregateScope(provenance[Primary]) =
                              IF absenceFirst /\ SourceScope(firstGross) = "B" THEN "unknown"
                              ELSE IF absenceFirst THEN "A"
                              ELSE IF SourceScope(firstGross) = "B" THEN "unknown" ELSE "A"
             [] step = 3 ->
                 /\ outcome = (IF absenceLast THEN "accepted-degraded-absence" ELSE "conflict")
                 /\ IF absenceLast THEN TRUE ELSE LedgerUnchanged
             [] step = 4 -> outcome = "duplicate" /\ LedgerUnchanged
             [] step \in {5, 6} ->
                 /\ outcome =
                      IF absenceLast THEN "rejected-stale-replay"
                      ELSE IF replayed = firstGross THEN "duplicate" ELSE "conflict"
                 /\ LedgerUnchanged
        /\ step = 1 /\ incoming # "absent" =>
            /\ Assessable(Primary)
            /\ RevocationEligible(Primary)
            /\ AssessmentAction(Primary) = "assess"
        /\ step = 2 =>
            /\ PriorAssessmentRevocationEligible = ~absenceFirst
            /\ AssessmentRevoked = absenceLast
            /\ AssessmentWithdrawn = (~absenceFirst /\ ~absenceLast)
            /\ ~Assessable(Primary)
            /\ ~RevocationEligible(Primary)
            /\ AssessmentAction(Primary) =
                 IF absenceLast THEN "unavailable"
                 ELSE IF SourceScope(firstGross) = "B" THEN "resolve-scope" ELSE "collect-missing"
        /\ step >= 3 =>
            /\ ~PriorAssessmentRevocationEligible
            /\ ~Assessable(Primary)
            /\ ~RevocationEligible(Primary)
            /\ log[Primary] = "absent" /\ ~published[Primary]
            /\ cutoff[Primary] = (IF absenceLast THEN CrossScopeTime ELSE NoCutoff)
            /\ provenance[Primary] =
                {<<"absent", CrossScopeTime>>} \cup (IF absenceLast THEN {} ELSE {<<firstGross, CrossScopeTime>>})
            /\ AggregateScope(provenance[Primary]) = aggregateScope
            /\ AssessmentAction(Primary) =
                (IF aggregateScope = "unknown" THEN "resolve-scope" ELSE "collect-missing")

AbsenceMergeWitness ==
    scopeOrder \in AbsenceMergeOrders /\ step > 0 =>
        LET cases == AbsenceMergeCases(scopeOrder)
            reselected == ReselectsAbsence(scopeOrder)
            first == scopeOrder[1]
            second == scopeOrder[2]
            retained == {cases[3], cases[4]}
            recoveryStep == 11
            restores == second = LowerConfidenceAbsence
            assessed == restores /\ step >= recoveryStep
        IN
        /\ step \in 1..Len(cases)
        /\ key = Primary /\ <<incoming, observedAt>> = cases[step]
        /\ outcome =
             CASE step = 1 -> "added"
               [] step = 2 -> "conflict"
               [] step = 3 -> "accepted-degraded-absence"
               [] step = 4 -> IF reselected THEN "accepted-degraded-absence" ELSE "merged-absence"
               [] step \in {5, 6, 12, 13, 14} -> "duplicate"
               [] step = recoveryStep -> IF restores THEN "replaced" ELSE "retained-provenance"
               [] OTHER -> "rejected-stale-replay"
        /\ step >= 2 => cutoff[Primary] = AbsenceCutoff /\ published[Primary] = assessed
        /\ CASE step = 1 ->
                 /\ published[Primary]
                 /\ log[Primary] = "gross"
                 /\ provenance[Primary] = {<<"gross", 0>>}
                 /\ AssessmentAction(Primary) = "assess"
             [] step = 2 ->
                 /\ AssessmentRevoked
                 /\ provenance[Primary] = {}
                 /\ ~Assessable(Primary)
                 /\ AssessmentAction(Primary) = "unavailable"
             [] step = 3 ->
                 /\ log[Primary] = first
                 /\ provenance[Primary] = {cases[3]}
                 /\ AssessmentAction(Primary) = "collect-missing"
             [] OTHER ->
                 /\ log[Primary] = (IF assessed THEN "zero" ELSE IF reselected THEN second ELSE "absent")
                 /\ selected[Primary][2] =
                      (IF assessed THEN AbsenceRecoveryAt ELSE IF reselected THEN AbsenceReselectionAt ELSE AbsenceCutoff)
                 /\ provenance[Primary] =
                      (IF step >= recoveryStep THEN retained \cup {<<"zero", AbsenceRecoveryAt>>} ELSE retained)
                 /\ AggregateScope(provenance[Primary]) = (IF reselected THEN "A" ELSE "unknown")
                 /\ Assessable(Primary) = assessed /\ RevocationEligible(Primary) = assessed
                 /\ AssessmentAction(Primary) =
                      IF assessed THEN "assess"
                      ELSE IF ~reselected THEN "resolve-scope"
                      ELSE IF second = RuleMismatchAbsence THEN "review-rule" ELSE "collect-missing"
        /\ step = 4 /\ ~reselected => MergedAbsenceInput
        /\ step = 4 /\ reselected =>
             /\ observedAt > cutoff[Primary]
             /\ IsAbsence(log[Primary]) /\ Basis(log[Primary]) = Basis(first)
             /\ IF second = LowerConfidenceAbsence
                THEN /\ AbsenceConfidence(second) < AbsenceConfidence(first)
                     /\ AbsenceReason(second) = AbsenceReason(first)
                ELSE /\ AbsenceConfidence(second) = AbsenceConfidence(first)
                     /\ AbsenceReason(second) = "rule-mismatch"
                     /\ AbsenceReason(first) = "field-absent"
        /\ step \in {5, 12} /\ reselected =>
             /\ prior[Primary] = (IF assessed THEN "zero" ELSE second)
             /\ incoming = first /\ observedAt = priorCutoff[Primary]
        /\ step \in {10, 15} =>
             /\ IsAbsence(incoming) /\ observedAt = priorCutoff[Primary]
             /\ SourceScope(incoming) = SourceScope(first)
             /\ AbsenceAttributionOrder(incoming) = AbsenceAttributionOrder(first)
             /\ IF second = LowerConfidenceAbsence
                THEN /\ AbsenceConfidence(incoming) # AbsenceConfidence(first)
                     /\ AbsenceReason(incoming) = AbsenceReason(first)
                ELSE /\ AbsenceConfidence(incoming) = AbsenceConfidence(first)
                     /\ AbsenceReason(incoming) # AbsenceReason(first)
             /\ <<incoming, observedAt>> \notin priorProvenance[Primary]
        /\ step = 17 =>
             /\ IsAbsence(incoming) /\ observedAt = priorCutoff[Primary]
             /\ SourceScope(incoming) = SourceScope(first)
             /\ AbsenceAttributionOrder(incoming) = AbsenceAttributionOrder(first)
             /\ AbsenceConfidence(incoming) = AbsenceConfidence(first)
             /\ AbsenceReason(incoming) = AbsenceReason(first)
             /\ <<incoming, observedAt>> \notin priorProvenance[Primary]
        /\ step = recoveryStep =>
             /\ incoming = "zero" /\ observedAt = AbsenceRecoveryAt
             /\ observedAt > priorCutoff[Primary]
             /\ priorProvenance[Primary] = retained
        /\ outcome = "duplicate" => LedgerUnchanged /\ <<incoming, observedAt>> \in priorProvenance[Primary]
        /\ outcome = "rejected-stale-replay" => LedgerUnchanged /\ ~AdmissibleInput
        /\ step = 7 => incoming \in Publishable /\ observedAt < priorCutoff[Primary]
        /\ step \in {8, 9, 16} => incoming \in Publishable /\ observedAt = priorCutoff[Primary]
RetainedCutoffWitness ==
    scopeOrder \in RetainedCutoffOrders /\ step > 0 =>
        LET absence == scopeOrder[1]
            cases == RetainedCutoffCases(absence)
            retained == {<<absence, 2>>}
            review == absence = RuleMismatchAbsence
            recovered == step = RetainedCutoffEnd /\ ~review
        IN
        /\ step \in 1..RetainedCutoffEnd
        /\ key = Primary /\ <<incoming, observedAt>> = cases[step]
        /\ CASE step = 1 ->
                /\ outcome = "added" /\ cutoff[Primary] = NoCutoff
                /\ log[Primary] = "zero" /\ published[Primary]
                /\ provenance[Primary] = {<<"zero", 1>>}
                /\ AssessmentAction(Primary) = "assess"
            [] step = 2 ->
                /\ outcome = "rejected-malformed-absence" /\ cutoff[Primary] = 2
                /\ AssessmentRevoked /\ provenance[Primary] = {}
                /\ AssessmentAction(Primary) = "unavailable"
            [] OTHER ->
                /\ cutoff[Primary] = (IF step = 3 THEN 2 ELSE 4)
                /\ log[Primary] = (IF recovered THEN "zero" ELSE absence)
                /\ published[Primary] = recovered
                /\ provenance[Primary] = (IF step = RetainedCutoffEnd THEN retained \cup {<<"zero", 5>>} ELSE retained)
                /\ AssessmentAction(Primary) =
                    (IF recovered THEN "assess" ELSE IF review THEN "review-rule" ELSE "collect-missing")
                /\ CASE step = 3 -> outcome = "accepted-degraded-absence"
                    [] step = 4 ->
                        /\ outcome = "rejected-malformed-absence" /\ priorCutoff[Primary] = 2
                        /\ log = prior /\ published = priorPublished /\ provenance = priorProvenance
                    [] step = 5 -> outcome = "duplicate" /\ LedgerUnchanged
                    [] step \in {6, 7} -> outcome = "rejected-stale-replay" /\ LedgerUnchanged
                    [] OTHER -> outcome = (IF review THEN "retained-provenance" ELSE "replaced")
ScopedTombstoneWitness ==
    scopeOrder = ScopedTombstoneOrder /\ step > 0 =>
        /\ step \in 1..ScopedTombstoneEnd
        /\ key = Primary /\ <<incoming, observedAt>> = ScopedTombstoneCases[step]
        /\ CASE step \in {1, ScopedTombstoneEnd} ->
                 /\ outcome = "added" /\ log[Primary] = "gross" /\ published[Primary]
                 /\ provenance[Primary] = {<<"gross", observedAt>>}
                 /\ AggregateScope(provenance[Primary]) = "A" /\ AssessmentAction(Primary) = "assess"
                 /\ tombstoneScope[Primary] = "none"
                 /\ cutoff[Primary] = (IF step = 1 THEN NoCutoff ELSE 4)
             [] OTHER ->
                 /\ outcome = (IF step <= 4 THEN "rejected-malformed-gross" ELSE "rejected-stale-replay")
                 /\ cutoff[Primary] = (IF step <= 3 THEN 2 ELSE 4)
                 /\ log[Primary] = "empty" /\ ~published[Primary] /\ provenance[Primary] = {}
                 /\ tombstoneScope[Primary] = "A" /\ AssessmentAction(Primary) = "unavailable"
                 /\ step = 2 => AssessmentRevoked
                 /\ step \in {3, 5, 6} => LedgerUnchanged
PostRecoveryWitness ==
    scopeOrder \in PostRecoveryOrders /\ step > 0 =>
        LET cases == PostRecoveryCases(scopeOrder)
            grossRecovery == scopeOrder \in StaleGrossRecoveryOrders
            cutoffAbsence == RecoveryCutoffAbsence
            older == cases[6]
            fresh == IF grossRecovery THEN <<"gross", 4>> ELSE <<"zero", 5>>
            current == cases[7]
            recovered == step >= 5 \/ (step = 4 /\ cases[4] = fresh)
            retainedOlder == step >= 5 \/ (step = 4 /\ cases[4] = older)
            assessed == recovered /\ step # 7
        IN
        /\ step \in 1..Len(cases)
        /\ key = Primary /\ <<incoming, observedAt>> = cases[step]
        /\ cutoff[Primary] = (IF step = 1 THEN NoCutoff ELSE 2)
        /\ outcome =
            CASE step = 1 -> "added"
              [] step = 2 -> "rejected-malformed-absence"
              [] step = 3 -> "accepted-degraded-absence"
              [] step = 4 -> IF cases[4] = fresh THEN "replaced"
                             ELSE IF grossRecovery THEN "retained-provenance" ELSE "accepted-degraded-absence"
              [] step = 5 -> IF cases[5] = fresh THEN "replaced" ELSE "retained-provenance"
              [] step = 6 -> "duplicate"
              [] step = 7 -> IF grossRecovery THEN "replaced" ELSE "adverse-no-evidence"
        /\ step = 6 =>
            /\ LedgerUnchanged
            /\ priorCutoff[Primary] < observedAt /\ observedAt < priorSelected[Primary][2]
            /\ grossRecovery => Basis(StaleGross) = Basis("gross")
        /\ CASE step = 1 ->
                /\ selected[Primary] = cases[1] /\ provenance[Primary] = {cases[1]}
                /\ published[Primary] /\ AssessmentAction(Primary) = "assess"
            [] step = 2 ->
                /\ AssessmentRevoked /\ selected[Primary] = NoObservation /\ provenance[Primary] = {}
                /\ AssessmentAction(Primary) = "unavailable"
            [] OTHER ->
                /\ selected[Primary] = (IF assessed THEN fresh ELSE IF step = 7 THEN current ELSE cutoffAbsence)
                /\ provenance[Primary] =
                    {cutoffAbsence} \cup (IF retainedOlder THEN {older} ELSE {})
                    \cup (IF recovered THEN {fresh} ELSE {}) \cup (IF step = 7 THEN {current} ELSE {})
                /\ AggregateScope(provenance[Primary]) = "A"
                /\ published[Primary] = assessed
                /\ AssessmentAction(Primary) =
                    IF assessed THEN "assess"
                    ELSE IF grossRecovery /\ step = 7 THEN "refresh" ELSE "collect-missing"
CompetingRecoveryWitness ==
    scopeOrder \in CompetingRecoveryOrders /\ step >= 4 =>
        LET cases == CompetingRecoveryCases(scopeOrder)
            arrived == {cases[i] : i \in 4..(IF step < 6 THEN step ELSE 6)}
            early == OlderRecovery \in arrived
            late == NewerRecovery \in arrived
            assessed == late \/ (early /\ OrdinaryAbsence \notin arrived)
            expected == IF late THEN NewerRecovery
                        ELSE IF assessed THEN OlderRecovery
                        ELSE IF early /\ cases[4] = OlderRecovery THEN OrdinaryAbsence
                        ELSE RecoveryCutoffAbsence
        IN
        /\ step <= Len(cases)
        /\ key = Primary /\ <<incoming, observedAt>> = cases[step]
        /\ cutoff[Primary] = 2
        /\ selected[Primary] = expected
        /\ published[Primary] = assessed
        /\ AssessmentAction(Primary) = (IF assessed THEN "assess" ELSE "collect-missing")
        /\ provenance[Primary] = {RecoveryCutoffAbsence} \cup arrived
        /\ CASE step > 6 -> outcome = "duplicate" /\ LedgerUnchanged
             [] incoming = "zero" -> outcome = (IF cases[step] = expected THEN "replaced" ELSE "retained-provenance")
             [] OTHER -> outcome = (IF late THEN "retained-provenance"
                                    ELSE IF early THEN "adverse-no-evidence" ELSE "accepted-degraded-absence")
HistoricalCrossScopeWitness ==
    scopeOrder \in HistoricalCrossScopeOrders /\ step >= 4 =>
        LET cases == HistoricalCrossScopeCases(scopeOrder)
            zeroFirst == cases[4] = NewerRecovery
            assessed == zeroFirst /\ step = 4
            arrived == {cases[i] : i \in 4..(IF step <= 6 THEN step ELSE 6)}
        IN
        /\ step <= Len(cases)
        /\ key = Primary /\ <<incoming, observedAt>> = cases[step]
        /\ cutoff[Primary] = 2
        /\ provenance[Primary] = {RecoveryCutoffAbsence} \cup arrived
        /\ selected[Primary] = (IF assessed THEN NewerRecovery ELSE RecoveryCutoffAbsence)
        /\ published[Primary] = assessed /\ Assessable(Primary) = assessed
        /\ AggregateScope(provenance[Primary]) = (IF assessed THEN "A" ELSE "unknown")
        /\ AssessmentAction(Primary) = (IF assessed THEN "assess" ELSE "resolve-scope")
        /\ CASE step = 4 -> outcome = (IF zeroFirst THEN "replaced" ELSE "accepted-degraded-absence")
             [] step = 5 -> IF zeroFirst
                            THEN /\ HistoricalAbsenceInput /\ priorPublished[Primary] /\ AssessmentWithdrawn
                                 /\ outcome = "merged-absence"
                            ELSE outcome = "retained-provenance"
             [] step = 6 -> outcome = "retained-provenance"
             [] OTHER -> outcome = "duplicate" /\ LedgerUnchanged
SeededAdjacentIntact ==
    /\ selected[Adjacent] = <<"gross", 0>> /\ published[Adjacent]
    /\ provenance[Adjacent] = {<<"gross", 0>>} /\ cutoff[Adjacent] = NoCutoff
    /\ tombstoneScope[Adjacent] = "none" /\ Adjacent \notin lostScope

ScopedRecoveryWitness ==
    scopeOrder \in ScopedRecoveryOrders /\ step > 0 =>
        LET mode == scopeOrder[1]
            cases == ScopedRecoveryCases(scopeOrder)
            recoveryFirst == RecoveryArrivesFirst(scopeOrder)
            liveRecovery == recoveryFirst /\ step = 4
            lastAdmission == IF mode = "tie" THEN 7 ELSE 5
            arrived == {cases[i] : i \in 3..(IF step < lastAdmission THEN step ELSE lastAdmission)}
            expected == CASE liveRecovery -> cases[4]
                          [] mode = "tie" /\ step = 6 -> cases[6]
                          [] mode = "tie" /\ step >= 7 -> <<LowerConfidenceAbsence, 5>>
                          [] OTHER -> RecoveryCutoffAbsence
            fresh == ScopedRecoveryArrivals[mode][1]
            scoped == ScopedRecoveryArrivals[mode][2]
        IN
        /\ step <= Len(cases)
        /\ key = Primary /\ <<incoming, observedAt>> = cases[step]
        /\ SeededAdjacentIntact
        /\ mode = "gross" => Basis(scoped[1]) = Basis("gross") /\ scoped[2] > 3
        /\ mode = "review" => Basis(scoped[1]) = Basis("zero") /\ Review(scoped[1]) = <<"fresh", "rule">>
        /\ mode = "stale" =>
             /\ SourceScope(fresh[1]) = "A" /\ SourceScope(scoped[1]) = "B"
             /\ fresh[2] = 5 /\ scoped[2] = fresh[2]
             /\ Basis(fresh[1]) = <<"gross", 100>> /\ Basis(scoped[1]) = Basis(fresh[1])
             /\ Review(scoped[1]) = <<"stale", "suppression">>
        /\ mode = "tie" => scoped[2] = NewerRecovery[2]
        /\ CASE step = 1 ->
                 /\ outcome = "added" /\ selected[Primary] = cases[1] /\ published[Primary]
                 /\ provenance[Primary] = {cases[1]} /\ cutoff[Primary] = NoCutoff
             [] step = 2 ->
                 /\ outcome = "rejected-malformed-absence" /\ AssessmentRevoked
                 /\ provenance[Primary] = {} /\ cutoff[Primary] = 2
             [] OTHER ->
                 /\ selected[Primary] = expected /\ published[Primary] = liveRecovery
                 /\ provenance[Primary] = arrived /\ cutoff[Primary] = 2
                 /\ AggregateScope(provenance[Primary]) = (IF step < 4 \/ liveRecovery THEN "A" ELSE "unknown")
                 /\ AssessmentAction(Primary) =
                      (IF step = 3 THEN "collect-missing" ELSE IF liveRecovery THEN "assess" ELSE "resolve-scope")
                 /\ CASE step = 3 -> outcome = "accepted-degraded-absence"
                      [] step = 4 -> outcome = (IF recoveryFirst THEN "replaced"
                                                ELSE IF mode = "tie" THEN "accepted-degraded-absence" ELSE "retained-provenance")
                      [] step = 5 ->
                           /\ outcome = (IF ~recoveryFirst THEN "retained-provenance"
                                         ELSE IF mode = "tie" THEN "adverse-no-evidence" ELSE "replaced")
                           /\ recoveryFirst => priorPublished[Primary] /\ AssessmentWithdrawn
                      [] mode = "tie" /\ step = 6 ->
                           outcome = (IF recoveryFirst THEN "merged-absence" ELSE "accepted-degraded-absence")
                      [] mode = "tie" /\ step = 7 -> outcome = "merged-absence"
                      [] step > lastAdmission ->
                           /\ IF step < Len(cases)
                              THEN outcome = "duplicate" /\ ExactReplayInput
                              ELSE outcome = "rejected-stale-replay" /\ ~AdmissibleInput
                           /\ LedgerUnchanged
UnverifiedZeroWitness ==
    scopeOrder = UnverifiedZeroOrder /\ step > 0 =>
        /\ step <= Len(UnverifiedZeroCases)
        /\ key = Primary /\ <<incoming, observedAt>> = UnverifiedZeroCases[step]
        /\ CASE step \in {1, 3, 6, 7} ->
                 /\ outcome = (IF step = 7 THEN "duplicate" ELSE "added")
                 /\ selected[Primary] = UnverifiedZeroCases[step] /\ published[Primary]
                 /\ provenance[Primary] = {UnverifiedZeroCases[step]}
                 /\ cutoff[Primary] = (CASE step = 1 -> NoCutoff [] step = 3 -> 2 [] OTHER -> 4)
                 /\ step = 7 => LedgerUnchanged
             [] OTHER ->
                 /\ outcome = (CASE step = 2 -> "rejected-malformed-absence"
                                  [] step = 4 -> "rejected-unverified-zero"
                                  [] OTHER -> "rejected-stale-replay")
                 /\ selected[Primary] = NoObservation /\ ~published[Primary] /\ provenance[Primary] = {}
                 /\ cutoff[Primary] = (IF step = 2 THEN 2 ELSE 4)
                 /\ IF step = 5 THEN LedgerUnchanged ELSE AssessmentRevoked
ScopedRecoveryWitnessCompletes ==
    <> (CASE scopeOrder \in ScopedRecoveryOrders -> step = Len(ScopedRecoveryCases(scopeOrder)) /\ ScopedRecoveryWitness
          [] scopeOrder = UnverifiedZeroOrder -> step = Len(UnverifiedZeroCases) /\ UnverifiedZeroWitness
          [] OTHER -> TRUE)

RecoveryOrderInput(cases) ==
    /\ step \in 1..Len(cases)
    /\ key = Primary /\ <<incoming, observedAt>> = cases[step]
    /\ SeededAdjacentIntact
    /\ invalidReplays = {}

RecoveryTombstoneWitness ==
    IF step = 1
    THEN /\ outcome = "added" /\ selected[Primary] = <<"gross", 1>>
         /\ provenance[Primary] = {<<"gross", 1>>} /\ cutoff[Primary] = NoCutoff
         /\ published[Primary] /\ AssessmentAction(Primary) = "assess"
         /\ tombstoneScope[Primary] = "none"
    ELSE /\ outcome = "rejected-malformed-absence" /\ AssessmentRevoked
         /\ selected[Primary] = NoObservation /\ provenance[Primary] = {} /\ cutoff[Primary] = 2
         /\ tombstoneScope[Primary] = "A" /\ AssessmentAction(Primary) = "unavailable"

BareRecoveryWitness ==
    scopeOrder \in BareRecoveryOrders /\ step > 0 =>
        LET cases == BareRecoveryCases(scopeOrder)
            fresh == BareRecoveryInputs[1]
            stale == BareRecoveryInputs[2]
            freshFirst == RecoveryArrivesFirst(scopeOrder)
            expected == IF step >= 4 \/ freshFirst THEN fresh ELSE stale
        IN
        /\ RecoveryOrderInput(cases)
        /\ lostScope = {}
        /\ IF step <= 2 THEN RecoveryTombstoneWitness
           ELSE /\ cutoff[Primary] = 2 /\ tombstoneScope[Primary] = "none"
                /\ selected[Primary] = expected
                /\ provenance[Primary] = (IF step = 3 THEN {cases[3]} ELSE {stale, fresh})
                /\ CurrentScope(Primary) = "A" /\ published[Primary] = (expected = fresh)
                /\ AssessmentAction(Primary) = (IF expected = fresh THEN "assess" ELSE "refresh")
                /\ CASE step = 3 -> outcome = "added" /\ priorProvenance[Primary] = {}
                     [] step = 4 -> outcome = (IF freshFirst THEN "retained-provenance" ELSE "replaced")
                     [] step \in {5, 6} -> outcome = "duplicate" /\ ExactReplayInput /\ LedgerUnchanged
                     [] OTHER -> outcome = "rejected-stale-replay" /\ ~AdmissibleInput /\ LedgerUnchanged

ConflictScopeLossWitness ==
    scopeOrder \in ConflictScopeLossOrders /\ step > 0 =>
        LET cases == ConflictScopeLossCases(scopeOrder)
            absences == ConflictScopeLossAbsences(scopeOrder)
            firstArrival == 3 + Len(absences)
            conflictAt == firstArrival + 1
            ranked == scopeOrder[3] = "ranked"
            chosen == IF ranked THEN RankedCutoffAbsence ELSE RecoveryCutoffAbsence
            retained == IF step = 3 THEN {RecoveryCutoffAbsence} ELSE {absences[i] : i \in 1..Len(absences)}
            recoveryFirst == RecoveryArrivesFirst(scopeOrder)
            stillPublished == step = firstArrival /\ recoveryFirst
            crossedScope == step >= firstArrival /\ ~stillPublished
        IN
        /\ RecoveryOrderInput(cases)
        /\ lostScope = (IF recoveryFirst /\ step >= conflictAt THEN {Primary} ELSE {})
        /\ IF step <= 2 THEN RecoveryTombstoneWitness
           ELSE /\ cutoff[Primary] = 2
                /\ tombstoneScope[Primary] = "none"
                /\ selected[Primary] = (IF stillPublished THEN ConflictRecovery
                                         ELSE IF step = 3 THEN RecoveryCutoffAbsence ELSE chosen)
                /\ provenance[Primary] = (IF step >= firstArrival THEN retained \cup {cases[firstArrival]} ELSE retained)
                /\ CurrentScope(Primary) = (IF crossedScope THEN "unknown" ELSE "A")
                /\ published[Primary] = stillPublished
                /\ AssessmentAction(Primary) = (IF stillPublished THEN "assess"
                                                 ELSE IF crossedScope THEN "resolve-scope" ELSE "collect-missing")
                /\ CASE step < firstArrival -> outcome = "accepted-degraded-absence"
                     [] step = firstArrival -> outcome = (IF recoveryFirst THEN "replaced" ELSE "retained-provenance")
                     [] step = conflictAt ->
                          /\ outcome = "conflict" /\ priorPublished[Primary] = recoveryFirst
                          /\ AssessmentWithdrawn = recoveryFirst
                          /\ provenance[Primary] = priorProvenance[Primary]
                          /\ ~recoveryFirst => LedgerUnchanged
                     [] step <= conflictAt + Len(absences) + 1 ->
                          outcome = "duplicate" /\ ExactReplayInput /\ LedgerUnchanged
                     [] step = conflictAt + Len(absences) + 2 -> outcome = "conflict" /\ LedgerUnchanged
                     [] OTHER -> outcome = "rejected-stale-replay" /\ ~AdmissibleInput /\ LedgerUnchanged

BareRecoveryComplete ==
    IF scopeOrder \in BareRecoveryOrders THEN step = Len(BareRecoveryCases(scopeOrder)) /\ BareRecoveryWitness ELSE FALSE
ConflictScopeLossComplete ==
    IF scopeOrder \in ConflictScopeLossOrders
    THEN step = Len(ConflictScopeLossCases(scopeOrder)) /\ ConflictScopeLossWitness ELSE FALSE
BareRecoveryWitnessCompletes == <>(scopeOrder \in BareRecoveryOrders => BareRecoveryComplete)
ConflictScopeLossWitnessCompletes == <>(scopeOrder \in ConflictScopeLossOrders => ConflictScopeLossComplete)
NotReachedBareFreshFirst == ~(scopeOrder = <<"bare-recovery", "recovery-first">> /\ BareRecoveryComplete)
NotReachedBareStaleFirst == ~(scopeOrder = <<"bare-recovery", "scope-first">> /\ BareRecoveryComplete)
NotReachedPartialRecoveryFirst == ~(scopeOrder = <<"partial", "recovery-first", "ranked">> /\ ConflictScopeLossComplete)
NotReachedPartialAdverseFirst == ~(scopeOrder = <<"partial", "scope-first", "ranked">> /\ ConflictScopeLossComplete)
NotReachedUnreadableRecoveryFirst == ~(scopeOrder = <<"unreadable", "recovery-first", "ranked">> /\ ConflictScopeLossComplete)
NotReachedUnreadableAdverseFirst == ~(scopeOrder = <<"unreadable", "scope-first", "ranked">> /\ ConflictScopeLossComplete)

PublishedRecoveryIsNewest ==
    \A k \in Keys : published[k] /\ cutoff[k] # NoCutoff =>
        /\ selected[k][2] > cutoff[k]
        /\ \A pair \in provenance[k] :
            /\ pair[1] \in Publishable => pair[2] <= selected[k][2]
            /\ IsAbsence(pair[1]) /\ AbsenceReason(pair[1]) = "field-absent" => pair[2] < selected[k][2]
DistinctPeriodsRetained ==
    \A k \in Keys \ {key} :
        /\ selected[k] = priorSelected[k]
        /\ published[k] = priorPublished[k]
        /\ provenance[k] = priorProvenance[k]
        /\ cutoff[k] = priorCutoff[k]
        /\ (k \in lostScope) = (k \in priorLostScope)
MalformedAbsenceRevokesPublication ==
    /\ (outcome = "rejected-malformed-absence") <=>
         (step > 0 /\ incoming = "malformed-absent" /\ observedAt \in Times)
    /\ outcome = "rejected-malformed-absence" =>
         LET through == priorCutoff[key]
             removes == PriorAssessmentRevocationEligible /\ (through = NoCutoff \/ observedAt > through)
         IN
         /\ log[key] = (IF removes THEN "empty" ELSE prior[key])
         /\ published[key] = (priorPublished[key] /\ ~removes)
         /\ provenance[key] = (IF removes THEN {} ELSE priorProvenance[key])
         /\ cutoff[key] =
              IF removes THEN MaxObserved(MaxObserved(through, LatestTime(EvidenceTimes(priorProvenance[key]))), observedAt)
              ELSE IF through # NoCutoff THEN MaxTime(through, observedAt)
              ELSE through
AcceptedDegradedAbsenceIsDistinct ==
    /\ (outcome = "accepted-degraded-absence") <=>
         (NewAbsenceInput /\ prior[key] \notin Publishable /\ ~MergedAbsenceInput)
    /\ outcome = "accepted-degraded-absence" =>
        /\ log[key] \in AbsenceSources
        /\ ~published[key]
AbsenceReplayIsDuplicate ==
    step > 0 /\ IsAbsence(incoming) /\ <<incoming, observedAt>> \in priorProvenance[key] =>
        /\ outcome = "duplicate"
        /\ LedgerUnchanged
        /\ IsAbsence(prior[key]) => log[key] \in AbsenceSources /\ ~published[key]
AdmittedEvidenceRetainsPairs ==
    outcome \in AddedEvidence =>
        provenance[key] = priorProvenance[key] \cup {<<incoming, observedAt>>}
TimesMatchEvidence ==
    \A k \in Keys :
        /\ (log[k] = "empty") <=> (provenanceTimes[k] = {})
        /\ provenanceTimes[k] = EvidenceTimes(provenance[k])
CutoffMatchesValidClock ==
    /\ outcome \in AddedEvidence => cutoff = priorCutoff
    /\ \A k \in Keys :
        /\ cutoff[k] \in Times \cup {NoCutoff}
        /\ priorCutoff[k] # NoCutoff => cutoff[k] # NoCutoff /\ cutoff[k] >= priorCutoff[k]
        /\ cutoff[k] # NoCutoff => \A pair \in (provenance[k] \ priorProvenance[k]) :
            \/ pair[2] > cutoff[k]
            \/ pair[2] = cutoff[k] /\ IsAbsence(pair[1])
StaleReplayRejectedBeforeRecovery ==
    /\ (outcome = "rejected-stale-replay") <=>
        (step > 0 /\ incoming \notin MalformedInputs /\ observedAt \in Times /\ ~AdmissibleInput)
    /\ outcome = "rejected-stale-replay" => LedgerUnchanged
PriorRevocableRejection ==
    RevocableRejection(incoming, EffectiveScope(priorProvenance[key], priorTombstoneScope, key \in priorLostScope))
FreshInvalidRevokes ==
    /\ PriorAssessmentRevocationEligible
    /\ PriorRevocableRejection
    /\ <<key, incoming, observedAt>> \notin priorInvalidReplays
InvalidClockNotAdmitted ==
    /\ (outcome = "rejected-clock") <=> (step > 0 /\ observedAt \in InvalidTimes)
    /\ outcome = "rejected-clock" =>
         /\ log[key] = (IF FreshInvalidRevokes THEN "empty" ELSE prior[key])
         /\ published[key] = (priorPublished[key] /\ ~FreshInvalidRevokes)
         /\ provenance[key] = (IF FreshInvalidRevokes THEN {} ELSE priorProvenance[key])
InvalidReplayHistoryMatchesRejections ==
    invalidReplays =
        IF /\ outcome = "rejected-clock" /\ PriorRevocableRejection
           /\ (prior[key] # "empty" \/ priorCutoff[key] # NoCutoff)
        THEN priorInvalidReplays \cup {<<key, incoming, observedAt>>}
        ELSE priorInvalidReplays
MalformedCutoffUsesValidTimeOnly ==
    outcome = "rejected-clock" =>
        cutoff[key] = IF FreshInvalidRevokes
                        THEN MaxObserved(priorCutoff[key], LatestTime(EvidenceTimes(priorProvenance[key])))
                        ELSE priorCutoff[key]
NoEvidenceRevokesPublication ==
    /\ (outcome = "adverse-no-evidence") <=>
        (NewAbsenceInput /\ prior[key] \in Publishable /\ ~HistoricalAbsenceInput /\ ~MergedAbsenceInput)
    /\ outcome = "adverse-no-evidence" =>
        /\ prior[key] \in Publishable
        /\ log[key] \in AbsenceSources
        /\ ~published[key]
        /\ \A k \in Keys \ {key} :
            /\ log[k] = prior[k]
            /\ published[k] = priorPublished[k]
PublishedHasEvidence ==
    \A k \in Keys :
        /\ published[k] <=> (log[k] \in Publishable /\ CurrentScope(k) # "unknown")
        /\ Basis(log[k]) = <<"zero", 0>> => CurrentScope(k) # "unknown"
NotReachedHappy ==
    ~(lastOutcome = "added" /\ lastKey = key /\ lastIncoming = incoming /\ lastAt = observedAt
      /\ incoming = "gross" /\ prior[key] = incoming /\ priorPublished[key]
      /\ outcome = "duplicate" /\ log[key] = incoming /\ published[key])
NotReachedFailure ==
    ~(lastOutcome = "added" /\ lastKey = key /\ lastIncoming = "zero"
      /\ prior[key] = "zero" /\ priorPublished[key] /\ NewAbsenceInput
      /\ outcome = "adverse-no-evidence" /\ log[key] = "absent" /\ ~published[key])
NotReachedAbsenceReplay ==
    ~(outcome = "duplicate" /\ incoming = "absent" /\ prior[key] = "absent"
      /\ lastOutcome = "accepted-degraded-absence" /\ lastIncoming = "absent"
      /\ lastKey = key /\ lastAt = observedAt /\ log[key] = "absent" /\ published[key] = FALSE)
NotReachedEdge ==
    ~(step = 2
      /\ outcome = "added"
      /\ key = Adjacent
      /\ prior[key] = "empty"
      /\ prior[Primary] = "gross"
      /\ log[Adjacent] = "gross"
      /\ log[Primary] = "gross"
      /\ published[Adjacent]
      /\ published[Primary])
EdgeInit == InitLedger({}) /\ scopeOrder = <<>>
EdgeNext ==
    \/ step = 0 /\ Record(Primary, "gross", 1)
    \/ step = 1 /\ Record(Adjacent, "gross", 2)
    \/ step = 2 /\ UNCHANGED vars
EdgeSpec == EdgeInit /\ [][EdgeNext]_vars
NotReachedStaleBeforeRecovery ==
    ~(step = 3
      /\ outcome = "rejected-stale-replay"
      /\ key = Primary
      /\ incoming = "gross"
      /\ observedAt = 2
      /\ prior[key] = "empty"
      /\ priorCutoff[key] = 2
      /\ ~priorPublished[key]
      /\ lastOutcome = "rejected-malformed-absence"
      /\ lastKey = key
      /\ lastIncoming = "malformed-absent"
      /\ lastAt = 2
      /\ cutoff[key] = priorCutoff[key]
      /\ log = prior
      /\ published = priorPublished
      /\ log[Adjacent] = "gross"
      /\ published[Adjacent])
MalformedAbsenceAfterGross ==
    /\ key = Primary /\ incoming = "malformed-absent"
    /\ prior[key] = "gross" /\ priorPublished[key]
    /\ lastOutcome = "added" /\ lastKey = key /\ lastIncoming = "gross"
    /\ log[key] = "empty" /\ ~published[key] /\ provenance[key] = {}
    /\ log[Adjacent] = "gross" /\ published[Adjacent]
NotReachedMalformedAbsence ==
    ~(MalformedAbsenceAfterGross /\ observedAt \in Times /\ outcome = "rejected-malformed-absence")
AdvancedTombstoneRecovery ==
    /\ cutoff[Primary] = 3
    /\ CASE step = 3 ->
             /\ outcome = "rejected-malformed-absence" /\ priorCutoff[Primary] = 2
             /\ log[Primary] = "empty" /\ ~published[Primary] /\ provenance[Primary] = {}
         [] step = 4 ->
             /\ outcome = "rejected-stale-replay" /\ LedgerUnchanged
             /\ log[Primary] = "empty" /\ ~published[Primary] /\ provenance[Primary] = {}
         [] step = 5 ->
             /\ outcome = "accepted-degraded-absence" /\ log[Primary] = "absent"
             /\ ~published[Primary] /\ provenance[Primary] = {<<"absent", 3>>}
         [] step = 6 ->
             /\ outcome = "replaced" /\ log[Primary] = "zero" /\ published[Primary]
             /\ AssessmentAction(Primary) = "assess"
             /\ provenance[Primary] = {<<"absent", 3>>, <<"zero", 4>>}
RecoveryRetainsEvidence ==
    key = Primary =>
        /\ step = 2 =>
             /\ outcome = "rejected-malformed-absence"
             /\ log[Primary] = "empty" /\ ~published[Primary] /\ cutoff[Primary] = 2
             /\ provenance[Primary] = {} /\ provenanceTimes[Primary] = {}
        /\ step >= 3 =>
             /\ log[Adjacent] = "gross" /\ published[Adjacent] /\ cutoff[Adjacent] = NoCutoff
             /\ provenance[Adjacent] = {<<"gross", 0>>} /\ provenanceTimes[Adjacent] = {0}
             /\ IF TombstoneAdvancePath THEN AdvancedTombstoneRecovery
                ELSE /\ log[Primary] = "gross" /\ published[Primary] /\ cutoff[Primary] = 2
                     /\ provenance[Primary] = {<<"gross", 3>>} /\ provenanceTimes[Primary] = {3}
                     /\ outcome = (IF step = 3 THEN "added"
                                   ELSE IF incoming = "malformed-absent" THEN "rejected-malformed-absence"
                                   ELSE IF observedAt = 3 THEN "duplicate"
                                   ELSE "rejected-stale-replay")
                     /\ step = 4 => LedgerUnchanged
SeedRecoveryRetainsEvidence ==
    key = Adjacent =>
        LET original == <<Adjacent, "absent", InvalidTime>>
            distinctInvalid == step = 3 /\ <<key, incoming, observedAt>> # original
            revoked == step = 1 \/ distinctInvalid
        IN
        /\ log[Adjacent] = (IF revoked THEN "empty" ELSE "gross")
        /\ published[Adjacent] = ~revoked
        /\ provenance[Adjacent] = (IF revoked THEN {} ELSE {<<"gross", 3>>})
        /\ cutoff[Adjacent] = (IF distinctInvalid THEN 3 ELSE 0)
        /\ invalidReplays = (IF distinctInvalid THEN {original, <<key, incoming, observedAt>>} ELSE {original})
        /\ outcome = (CASE step \in {1, 3} -> "rejected-clock"
                         [] step = 2 -> "added"
                         [] step = 4 -> "rejected-stale-replay"
                         [] step = 5 -> "duplicate")
NotReachedInvalidClock ==
    ~(step = 5 /\ key = Adjacent
      /\ invalidReplays = {<<Adjacent, "absent", InvalidTime>>}
      /\ lastOutcome = "rejected-stale-replay" /\ lastKey = key /\ lastAt = cutoff[key]
      /\ outcome = "duplicate" /\ incoming = "gross" /\ observedAt = 3
      /\ cutoff[key] = 0 /\ published[key] /\ provenance[key] = {<<"gross", 3>>})
NotReachedStaleAfterRecovery ==
    ~(step = 4 /\ key = Primary /\ incoming = "gross" /\ observedAt = 2
      /\ lastOutcome = "added" /\ lastKey = key /\ lastIncoming = "gross" /\ lastAt = 3
      /\ priorPublished[key] /\ priorCutoff[key] = 2
      /\ outcome = "rejected-stale-replay" /\ provenance = priorProvenance)
====
