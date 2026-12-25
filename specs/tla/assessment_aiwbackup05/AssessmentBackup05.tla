---- MODULE AssessmentBackup05 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ScenarioValid == Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbackup05"
VaultID == "backup.vault_lock_cleanup_excluded"
OrphanID == "backup.orphaned_cluster_snapshot"
Checks == {VaultID, OrphanID}
Kinds == {"recovery-point", "cluster-snapshot"}
StorageClasses == {"warm", "cold"}
Missing == "<missing>"
MissingIntSentinel == -1
IsMissingInt(v) == v = MissingIntSentinel
NoText == "<missing>"
NoStorageClass == "missing-storage-class"
MissingKind == "<missing-kind>"
NoSourceRef == "<missing-source-ref>"
SourceRefDomain == {NoSourceRef, "present"}
OverflowBound == 1000000
NoSavings == OverflowBound + 1
PriceScale == 1000000


Day == 1
Lookback == 30
Threshold == 100

TextDomain == {NoText, "", "rp-vault", "cluster-1", "scope-1"}
KindDomain == Kinds \union {MissingKind}
TimeDomain == {MissingIntSentinel, 0, 1, 10 * Day, 30 * Day - 1, 30 * Day, 45 * Day}
AgeDomain == {MissingIntSentinel, 0, 90, 91, 120}
CoverageDomain == {"complete", "incomplete", "missing"}
StatusDomain == {"complete", "partial", "failed", "missing"}
GibDomain == {MissingIntSentinel, -10, 0, 9, 10, 30, 31, 500, 600}
RateDomain == {MissingIntSentinel} \union {-25, 0, 1, 3, 9, 10, 25, 90, 93, 100, 250, 1000, 2000, 5000}

RateFractionalDigits == 2
CurrencyDomain == {NoText, "USD", "EUR"}
RateScopeDomain == {NoText, "scope-1", "other-scope"}
RateSourceDomain == {NoText, "price-feed-1"}
StorageClassDomain == {NoStorageClass} \union StorageClasses
RateTimeDomain == {0, 30 * Day, 45 * Day}
LockDomain == {"disabled", "enabled", "not-configured", "missing", "unknown"}
ProtectionDomain == {"none", "enforced", "missing"}
RetentionDomain == {"none", "locked", "missing"}
AbsenceProofDomain == {"trusted", "missing"}
ClusterOwnershipDomain == {"absent", "active", "missing"}


Evidence(id, scope, kind, start, end, status, gib, locked, protection, retention) ==
    [id |-> id, scope |-> scope, kind |-> kind, storageClass |-> "warm",
     start |-> start, end |-> end, status |-> status, gib |-> gib,
     age |-> 91, coverage |-> "complete",
     locked |-> locked, lockModeRef |-> "present", retentionRef |-> "present",
     chargeRef |-> "present", quoteRef |-> "present", measured |-> "matches",
     lockMode |-> IF locked = "enabled" THEN "governance" ELSE "none",
     retentionExpiry |-> IF kind = "recovery-point" THEN end + Day ELSE 0,
     absence |-> "trusted", ownership |-> "absent",
     protection |-> protection, retention |-> retention]

CommonPresent(ev) ==
    /\ ev.id # NoText /\ ev.id # ""
    /\ ev.scope # NoText /\ ev.scope # ""
    /\ ev.kind \in Kinds

IntervalCovers(ev, lookback) ==
    /\ ev.start >= 0
    /\ ev.end >= ev.start
    /\ lookback > 0
    /\ ev.end - ev.start >= lookback * Day

PolicyLookback(check, lookback) == lookback = Lookback

EligibleKind(check, ev) ==
    IF check = VaultID
    THEN ev.kind = "recovery-point"
    ELSE ev.kind = "cluster-snapshot"

ResolvedIndexRate(ev, amount) ==
    [amount |-> amount, unit |-> "GB-Mo", digits |-> RateFractionalDigits,
     currency |-> "USD", scope |-> ev.scope, storageClass |-> ev.storageClass,
     start |-> ev.start, end |-> ev.end, source |-> "price-feed-1"]
NoRate == [amount |-> MissingIntSentinel, unit |-> "missing-unit", digits |-> MissingIntSentinel,
     currency |-> NoText, scope |-> NoText, storageClass |-> NoStorageClass,
     start |-> MissingIntSentinel, end |-> MissingIntSentinel, source |-> NoText]
RateAmount(rate) == rate.amount
RatePresent(rate) == ~IsMissingInt(RateAmount(rate))
RateBoundTo(ev, rate) ==
    /\ rate.unit = "GB-Mo"
    /\ rate.currency = "USD"
    /\ ~IsMissingInt(rate.digits)
    /\ rate.digits = 2
    /\ rate.scope = ev.scope
    /\ rate.storageClass = ev.storageClass
    /\ rate.source # NoText
    /\ ~IsMissingInt(rate.start)
    /\ ~IsMissingInt(rate.end)
    /\ rate.start <= ev.start
    /\ rate.end >= ev.end
    /\ rate.end >= rate.start
    /\ ~IsMissingInt(rate.amount)
    /\ rate.amount >= 0
MonthlyCost(gib, rate) == gib * RateAmount(rate)

ProductFits(gib, rate) ==
    /\ gib >= 0
    /\ RateAmount(rate) >= 0
    /\ gib * RateAmount(rate) <= OverflowBound
    /\ MonthlyCost(gib, rate) <= OverflowBound

\* measured is the evidence-side result of the measured-charge check: "matches" means the
\* measured charge equals MonthlyCost at the bound rate; "mismatch", "missing" and "negative"
\* are the rejected cases, in the order the Rust classifier applies them.
ThresholdClass(cost, threshold) ==
    IF cost > 0 /\ cost >= threshold THEN "priced" ELSE "below-threshold"

ClassifyWithLookback(check, ev, rate, lookback) ==
    IF check = VaultID /\ (ev.locked = "missing" \/ ev.locked = "unknown"
        \/ ev.lockModeRef = NoText \/ ev.retentionRef = NoText
        \/ ev.lockMode = NoText \/ IsMissingInt(ev.retentionExpiry)
        \/ ev.retentionExpiry < 0)
    THEN "not-assessed-protection-unknown"
    ELSE IF check = OrphanID /\ ev.coverage # "complete"
         THEN "not-assessed-incomplete-cluster-inventory"
    ELSE IF ~CommonPresent(ev)
    THEN "not-assessed-missing"
         ELSE IF ev.status = "missing" \/ ev.protection = "missing" \/ ev.retention = "missing"
             \/ IsMissingInt(ev.start) \/ IsMissingInt(ev.end)
             \/ (check = OrphanID /\ ev.locked \in {"missing", "unknown"})
         THEN "not-assessed-missing"
         ELSE IF ~IntervalCovers(ev, lookback)
              THEN "not-assessed-missing"
              ELSE IF ~EligibleKind(check, ev)
                   THEN "not-matched"
                        ELSE IF ev.status # "complete"
                             THEN "not-assessed-observation"
                        ELSE IF check = VaultID
                             THEN IF ev.locked = "enabled"
                                     \/ ev.lockMode = "governance"
                                     \/ ev.lockMode = "compliance"
                                     \/ ev.protection = "enforced"
                                     \/ ev.retention = "locked"
                                     \/ ev.retentionExpiry > ev.end
                                  THEN "excluded"
                                  ELSE "not-matched"
                        ELSE IF ev.age = MissingIntSentinel
                             THEN "not-assessed-missing"
                             ELSE IF ev.age < 91
                                  THEN "not-matched"
                             ELSE IF ev.absence # "trusted"
                                \/ ev.ownership = "missing"
                             THEN "not-assessed-missing"
                             ELSE IF ev.ownership = "active"
                                  THEN "not-matched"
                                  ELSE IF ev.locked # "disabled"
                                          \/ ev.protection # "none" \/ ev.retention # "none"
                                          \/ ev.retentionExpiry > ev.end
                                       THEN "excluded"
                                  ELSE IF ev.measured = "missing"
                                  THEN "unpriced-missing-charge"
                                  ELSE IF ev.measured = "negative"
                                  THEN "not-assessed-invalid-price"
                                  ELSE IF ev.chargeRef = NoSourceRef
                                  THEN "unpriced-missing-charge"
                                  ELSE IF ev.quoteRef = NoSourceRef
                                  THEN "unpriced-missing-quote"
                                  ELSE IF ev.storageClass = NoStorageClass \/ IsMissingInt(ev.gib)
                                  THEN "not-assessed-missing"
                                  ELSE IF ~RatePresent(rate)
                                       THEN "not-assessed-price"
                                  ELSE IF ev.gib < 0 \/ ev.storageClass \notin StorageClasses
                                       \/ ~RateBoundTo(ev, rate)
                                       THEN "not-assessed-invalid-price"
                                  ELSE IF ~ProductFits(ev.gib, rate)
                                       THEN "arithmetic-overflow"
                                  ELSE IF ev.measured # "matches"
                                       THEN "not-assessed-invalid-price"
                                  ELSE ThresholdClass(MonthlyCost(ev.gib, rate), Threshold)

FindingWithLookback(check, ev, rate, lookback) ==
    LET outcome == ClassifyWithLookback(check, ev, rate, lookback)
    IN [subject |-> IF outcome = "not-assessed-missing"
                        \/ outcome = "not-assessed-observation"
                        \/ ev.id = NoText \/ ev.id = "" THEN "unknown" ELSE ev.id,
        scope |-> IF (outcome = "not-assessed-missing"
                     \/ outcome = "not-assessed-observation")
                    THEN NoText ELSE ev.scope,
        check |-> check,
        outcome |-> outcome,
        currency |-> rate.currency,
        rateDigits |-> rate.digits,
        component |-> IF outcome = "priced" /\ ev.age >= 91
                       THEN MonthlyCost(ev.gib, rate) ELSE NoSavings]

Classify(check, ev, rate) == ClassifyWithLookback(check, ev, rate, Lookback)
Finding(check, ev, rate) == FindingWithLookback(check, ev, rate, Lookback)
Batch(ev, rate) == <<Finding(VaultID, ev, rate), Finding(OrphanID, ev, rate)>>
BatchWithLookback(ev, rate, lookback) == <<FindingWithLookback(VaultID, ev, rate, lookback), FindingWithLookback(OrphanID, ev, rate, lookback)>>
ConsumerBindingValid(c) == c.current_finding
    /\ c.finding_matches
    /\ PolicyLookback(OrphanID, c.lookback)
ConsumerBatch(c) ==
    IF ConsumerBindingValid(c)
    THEN BatchWithLookback(c.ev, c.rate, c.lookback)
    ELSE <<>>
PricedComponent(f) == IF f.outcome = "priced" THEN f.component ELSE NoSavings
MinorUnitsToMajor(amount, digits) ==
    [whole |-> amount \div (10 ^ digits),
     fractional |-> amount % (10 ^ digits), fractionalDigits |-> digits]
Publication(batch) ==
    IF batch[2].outcome = "priced" /\ batch[2].currency = "USD"
        /\ batch[2].rateDigits = 2
    THEN <<MinorUnitsToMajor(batch[2].component, batch[2].rateDigits)>> ELSE <<>>

LockedVaultBase == Evidence("rp-vault", "scope-1", "recovery-point",
    0, 45 * Day, "complete", 500, "enabled", "none", "none")
LockedVault == [LockedVaultBase EXCEPT !.lockMode = "governance"]
UnlockedVaultBase == Evidence("rp-vault", "scope-1", "recovery-point",
    0, 45 * Day, "complete", 500, "disabled", "none", "none")
UnlockedVault == [UnlockedVaultBase EXCEPT !.retentionExpiry = 0]
OrphanCluster == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 500, "disabled", "none", "none")
MissingAbsenceProof == [OrphanCluster EXCEPT !.absence = "missing"]
MissingOwnership == [OrphanCluster EXCEPT !.ownership = "missing"]
ActiveCluster == [OrphanCluster EXCEPT !.ownership = "active"]
ActiveMissingLock == [ActiveCluster EXCEPT !.locked = "missing"]
ActiveLockedCluster == [ActiveCluster EXCEPT !.locked = "enabled"]
ActiveProtectedCluster == [ActiveCluster EXCEPT !.protection = "enforced"]
ActiveRetainedCluster == [ActiveCluster EXCEPT !.retention = "locked"]
MissingOrphanLock == [OrphanCluster EXCEPT !.locked = "missing"]
EnabledOrphanLock == [OrphanCluster EXCEPT !.locked = "enabled"]
MissingScope == Evidence("cluster-1", NoText, "cluster-snapshot",
    0, 45 * Day, "complete", 500, "disabled", "none", "none")
MissingInterval == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, MissingIntSentinel, "complete", 500, "disabled", "none", "none")
ShortLookback == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, Day, "complete", 500, "disabled", "none", "none")
ExactInterval == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 30 * Day, "complete", 10, "disabled", "none", "none")
ShortExactInterval == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 30 * Day - 1, "complete", 10, "disabled", "none", "none")
PartialObservation == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "partial", 500, "disabled", "none", "none")
MissingObservation == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "missing", 500, "disabled", "none", "none")
MissingProtection == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 500, "disabled", "missing", "none")
MissingRetention == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 500, "disabled", "none", "missing")
MissingVaultLockBase == Evidence("rp-vault", "scope-1", "recovery-point",
    0, 45 * Day, "complete", MissingIntSentinel, "missing", "none", "none")
MissingVaultLock == [MissingVaultLockBase EXCEPT !.lockMode = NoText,
    !.retentionExpiry = MissingIntSentinel]
MissingVaultModeReference == [MissingVaultLock EXCEPT !.lockModeRef = NoSourceRef]
MissingRetentionExpiry == [MissingVaultLock EXCEPT !.retentionExpiry = MissingIntSentinel]
MissingRetentionReference == [MissingVaultLock EXCEPT !.retentionRef = NoSourceRef]
UnknownVaultMode == [MissingVaultLock EXCEPT !.locked = "unknown"]
InvalidVaultMode == [MissingVaultLock EXCEPT !.lockMode = "unknown"]
UnlockedVaultEvidence == [UnlockedVaultBase EXCEPT !.lockMode = "none",
    !.retentionExpiry = 0]
MissingKindEvidence == Evidence("cluster-1", "scope-1", MissingKind,
    0, 45 * Day, "complete", 500, "disabled", "none", "none")
RetentionActive == Evidence("rp-vault", "scope-1", "recovery-point",
    0, 45 * Day, "complete", 500, "disabled", "none", "locked")
ProtectedOrphan == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 500, "disabled", "enforced", "none")
RetainedOrphan == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 500, "disabled", "none", "locked")
ExpiringOrphan == [OrphanCluster EXCEPT !.retentionExpiry = 45 * Day + 1]
ZeroCost == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 0, "disabled", "none", "none")
AtThreshold == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 10, "disabled", "none", "none")
BelowThreshold == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 9, "disabled", "none", "none")
NegativeQuantity == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", -10, "disabled", "none", "none")
OverflowQuantity == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 600, "disabled", "none", "none")
MissingStorageClass == [OrphanCluster EXCEPT !.storageClass = NoStorageClass]
MissingMeasuredChargeReference == [OrphanCluster EXCEPT !.chargeRef = NoSourceRef]
MissingBindingQuote == [OrphanCluster EXCEPT !.quoteRef = NoSourceRef]
MissingGibMissingMeasured == [OrphanCluster EXCEPT !.gib = MissingIntSentinel, !.measured = "missing"]
MissingGibNegativeMeasured == [OrphanCluster EXCEPT !.gib = MissingIntSentinel, !.measured = "negative"]
MissingGibMissingQuote == [OrphanCluster EXCEPT !.gib = MissingIntSentinel, !.quoteRef = NoSourceRef]
MissingStorageClassMissingMeasured == [MissingStorageClass EXCEPT !.measured = "missing"]

Fixtures == {LockedVault, UnlockedVault, OrphanCluster, MissingStorageClass,
    MissingMeasuredChargeReference, MissingBindingQuote, MissingGibMissingMeasured,
    MissingGibNegativeMeasured, MissingGibMissingQuote, MissingStorageClassMissingMeasured,
    MissingAbsenceProof,
    MissingVaultModeReference, MissingRetentionExpiry, MissingRetentionReference, UnknownVaultMode,
    InvalidVaultMode,
    MissingOwnership, ActiveCluster, ActiveMissingLock, ActiveLockedCluster,
    ActiveProtectedCluster, ActiveRetainedCluster, MissingOrphanLock, EnabledOrphanLock, MissingScope,
    MissingInterval, ShortLookback, ExactInterval, ShortExactInterval,
    PartialObservation, MissingObservation, MissingProtection, MissingRetention,
    MissingVaultLock, MissingKindEvidence, RetentionActive, ProtectedOrphan,
    RetainedOrphan, ExpiringOrphan, ZeroCost, AtThreshold, BelowThreshold, NegativeQuantity,
    OverflowQuantity}

RateOrphan == 1
RateTen == 10
RateOne == 1
RateThree == 10
RateZero == 0
RateHundred == 100
RateMax == 5000
AmountDomain == {0, 1, 90, 97, 100, 500}




Call(ev, rate, lookback, current_finding, finding_matches) ==

    [ev |-> ev, rate |-> rate, lookback |-> lookback,
     current_finding |-> current_finding, finding_matches |-> finding_matches]
HappyCalls ==
    <<Call(LockedVault, ResolvedIndexRate(LockedVault, RateOrphan), Lookback, TRUE, TRUE),
      Call(OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan), Lookback, TRUE, TRUE)>>
FailureCalls ==
    <<Call(OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan), Lookback, TRUE, TRUE),
      Call(MissingScope, ResolvedIndexRate(MissingScope, RateOrphan), Lookback, TRUE, TRUE)>>

EdgeCalls ==
    <<Call(AtThreshold, ResolvedIndexRate(AtThreshold, RateThree), Lookback, TRUE, TRUE),
      Call(BelowThreshold, ResolvedIndexRate(BelowThreshold, RateThree), Lookback, TRUE, TRUE),
      Call(RetentionActive, ResolvedIndexRate(RetentionActive, RateOrphan), Lookback, TRUE, TRUE),
      Call(ShortLookback, ResolvedIndexRate(ShortLookback, RateOrphan), Lookback, TRUE, TRUE),
      Call(OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan), 1, TRUE, TRUE),
      Call(OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan), Lookback, FALSE, TRUE),
      Call(OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan), Lookback, TRUE, FALSE)>>
Calls ==
    CASE Scenario = "happy" -> HappyCalls
      [] Scenario = "failure" -> FailureCalls
      [] Scenario = "edge" -> EdgeCalls
CallLimit == Len(Calls)

ResultDomain ==
    {FindingWithLookback(c, e, ResolvedIndexRate(e, r), lookback) :
        c \in Checks, e \in Fixtures, r \in RateDomain, lookback \in {Lookback, 1}}
    \union {FindingWithLookback(c, e, NoRate, lookback) :
        c \in Checks, e \in Fixtures, lookback \in {Lookback, 1}}
MajorAmountDomain ==
    {[whole |-> amount \div (10 ^ RateFractionalDigits),
      fractional |-> amount % (10 ^ RateFractionalDigits),
      fractionalDigits |-> RateFractionalDigits] : amount \in AmountDomain}
PublicationDomain == {<<>>} \union {<<amount>> : amount \in MajorAmountDomain}

VARIABLES phase, call, attempted_result, public_result, consumer_result, history, publication, rejected
vars == <<phase, call, attempted_result, public_result, consumer_result, history, publication, rejected>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ attempted_result = <<>>
    /\ public_result = <<>>
    /\ consumer_result = <<>>
    /\ history = <<>>
    /\ publication = <<>>
    /\ rejected = FALSE

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET c == Calls[call]
           b == BatchWithLookback(c.ev, c.rate, c.lookback)
           consumer == ConsumerBatch(c)
           accepted == Len(consumer) = 2
       IN /\ attempted_result' = b
          /\ public_result' = consumer
          /\ consumer_result' = consumer
          /\ history' = IF accepted THEN history \o consumer ELSE history
          /\ publication' = IF accepted THEN Publication(consumer) ELSE <<>>
          /\ rejected' = ~accepted
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ attempted_result \in Seq(ResultDomain) /\ Len(attempted_result) \in {0, 2}
    /\ public_result \in Seq(ResultDomain) /\ Len(public_result) \in {0, 2}
    /\ consumer_result \in Seq(ResultDomain) /\ Len(consumer_result) \in {0, 2}
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= 2 * CallLimit
    /\ publication \in PublicationDomain
    /\ rejected \in BOOLEAN

EvidenceTypes ==
    /\ \A e \in Fixtures :
         /\ e.id \in TextDomain /\ e.scope \in TextDomain
         /\ e.kind \in KindDomain
         /\ e.storageClass \in StorageClassDomain
         /\ e.start \in TimeDomain /\ e.end \in TimeDomain
         /\ e.status \in StatusDomain /\ e.gib \in GibDomain
         /\ e.locked \in LockDomain
         /\ e.absence \in AbsenceProofDomain
         /\ e.ownership \in ClusterOwnershipDomain
         /\ e.protection \in ProtectionDomain
         /\ e.retention \in RetentionDomain
    /\ LockedVault.kind = "recovery-point"
    /\ OrphanCluster.kind = "cluster-snapshot"

EligibilityIsolatesCheck ==
    /\ VaultID = "backup.vault_lock_cleanup_excluded"
    /\ Classify(VaultID, OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan)) = "not-matched"
    /\ Classify(OrphanID, [LockedVault EXCEPT !.gib = 500], ResolvedIndexRate(LockedVault, RateOrphan)) = "not-matched"
    /\ Classify(VaultID, LockedVault, ResolvedIndexRate(LockedVault, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan)) = "priced"
    /\ Classify(OrphanID, ActiveCluster, ResolvedIndexRate(ActiveCluster, RateOrphan)) = "not-matched"
    /\ Classify(OrphanID, ActiveLockedCluster, ResolvedIndexRate(ActiveLockedCluster, RateOrphan)) = "not-matched"
    /\ Classify(OrphanID, ActiveProtectedCluster, ResolvedIndexRate(ActiveProtectedCluster, RateOrphan)) = "not-matched"
    /\ Classify(OrphanID, ActiveRetainedCluster, ResolvedIndexRate(ActiveRetainedCluster, RateOrphan)) = "not-matched"
    /\ \A evidence \in Fixtures :
         \A amount \in RateDomain :
           \A lookback \in {Lookback, 1} :
             ClassifyWithLookback(OrphanID, evidence, ResolvedIndexRate(evidence, amount), lookback) = "priced"
               => evidence.kind = "cluster-snapshot"

ThresholdEitherSide ==
    /\ Classify(OrphanID, AtThreshold, ResolvedIndexRate(AtThreshold, RateThree)) = "priced"
    /\ MonthlyCost(AtThreshold.gib, ResolvedIndexRate(AtThreshold, RateThree)) = Threshold
    /\ Classify(OrphanID, BelowThreshold, ResolvedIndexRate(BelowThreshold, RateThree)) = "below-threshold"
    /\ MonthlyCost(BelowThreshold.gib, ResolvedIndexRate(BelowThreshold, RateThree)) = 90
    /\ Classify(OrphanID, ExactInterval, ResolvedIndexRate(ExactInterval, RateTen)) = "priced"
    /\ Classify(OrphanID, ShortExactInterval, ResolvedIndexRate(ShortExactInterval, RateTen)) = "not-assessed-missing"
    /\ \A e \in {OrphanCluster, AtThreshold, BelowThreshold, ZeroCost} :
         \A r \in {RateOrphan, RateTen, RateOne, RateZero} :
           (Classify(OrphanID, e, ResolvedIndexRate(e, r)) = "priced"
              <=> MonthlyCost(e.gib, ResolvedIndexRate(e, r)) > 0 /\ MonthlyCost(e.gib, ResolvedIndexRate(e, r)) >= Threshold)

NotAssessedHasNoSavings ==
    /\ Classify(OrphanID, MissingScope, ResolvedIndexRate(MissingScope, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingInterval, ResolvedIndexRate(MissingInterval, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, ShortLookback, ResolvedIndexRate(ShortLookback, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, OrphanCluster, NoRate) = "not-assessed-price"
    /\ Classify(OrphanID, MissingStorageClass, ResolvedIndexRate(MissingStorageClass, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingMeasuredChargeReference, ResolvedIndexRate(MissingMeasuredChargeReference, RateOrphan)) = "unpriced-missing-charge"
    /\ Classify(OrphanID, MissingBindingQuote, ResolvedIndexRate(MissingBindingQuote, RateOrphan)) = "unpriced-missing-quote"
    /\ Classify(OrphanID, MissingGibMissingMeasured, ResolvedIndexRate(MissingGibMissingMeasured, RateOrphan)) = "unpriced-missing-charge"
    /\ Classify(OrphanID, MissingGibNegativeMeasured, ResolvedIndexRate(MissingGibNegativeMeasured, RateOrphan)) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, MissingGibMissingQuote, ResolvedIndexRate(MissingGibMissingQuote, RateOrphan)) = "unpriced-missing-quote"
    /\ Classify(OrphanID, MissingStorageClassMissingMeasured, ResolvedIndexRate(MissingStorageClassMissingMeasured, RateOrphan)) = "unpriced-missing-charge"
    /\ Classify(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.storageClass = "cold"]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, NegativeQuantity, ResolvedIndexRate(NegativeQuantity, RateOrphan)) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, [OrphanCluster EXCEPT !.measured = "mismatch"], ResolvedIndexRate(OrphanCluster, RateOrphan)) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, [OrphanCluster EXCEPT !.measured = "missing"], ResolvedIndexRate(OrphanCluster, RateOrphan)) = "unpriced-missing-charge"
    /\ Classify(OrphanID, [OrphanCluster EXCEPT !.measured = "negative"], ResolvedIndexRate(OrphanCluster, RateOrphan)) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.amount = -25]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.digits = 0]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.digits = 11]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.currency = "EUR"]) = "not-assessed-invalid-price"
    /\ Finding(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.currency = "EUR"]).component = NoSavings
    /\ Publication(<<Finding(VaultID, OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan)), Finding(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.currency = "EUR"])>>) = <<>>
    /\ Publication(<<Finding(VaultID, OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan)), Finding(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.digits = 11])>>) = <<>>
    /\ Publication(<<Finding(VaultID, OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan)), Finding(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.digits = 0])>>) = <<>>
    /\ Classify(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.amount = MissingIntSentinel]) = "not-assessed-price"
    /\ Classify(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.scope = "other-scope"]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [ResolvedIndexRate(OrphanCluster, RateOrphan) EXCEPT !.end = 30 * Day - 1]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, PartialObservation, ResolvedIndexRate(PartialObservation, RateOrphan)) = "not-assessed-observation"
    /\ Classify(OrphanID, MissingObservation, ResolvedIndexRate(MissingObservation, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingProtection, ResolvedIndexRate(MissingProtection, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingRetention, ResolvedIndexRate(MissingRetention, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingAbsenceProof, ResolvedIndexRate(MissingAbsenceProof, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingOwnership, ResolvedIndexRate(MissingOwnership, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingOrphanLock, ResolvedIndexRate(MissingOrphanLock, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, ActiveMissingLock, ResolvedIndexRate(ActiveMissingLock, RateOrphan)) = "not-assessed-missing"
    /\ Classify(VaultID, MissingVaultLock, ResolvedIndexRate(MissingVaultLock, RateOrphan)) = "not-assessed-protection-unknown"
    /\ Finding(OrphanID, MissingScope, ResolvedIndexRate(MissingScope, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, OrphanCluster, NoRate).component = NoSavings
    /\ Finding(OrphanID, MissingObservation, ResolvedIndexRate(MissingObservation, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, PartialObservation, ResolvedIndexRate(PartialObservation, RateOrphan)).subject = "unknown"
    /\ Finding(OrphanID, PartialObservation, ResolvedIndexRate(PartialObservation, RateOrphan)).scope = NoText
    /\ Finding(OrphanID, PartialObservation, ResolvedIndexRate(PartialObservation, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingObservation, ResolvedIndexRate(MissingObservation, RateOrphan)).subject = "unknown"
    /\ Finding(OrphanID, MissingObservation, ResolvedIndexRate(MissingObservation, RateOrphan)).scope = NoText
    /\ Finding(OrphanID, MissingProtection, ResolvedIndexRate(MissingProtection, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingRetention, ResolvedIndexRate(MissingRetention, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingAbsenceProof, ResolvedIndexRate(MissingAbsenceProof, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingOwnership, ResolvedIndexRate(MissingOwnership, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingOrphanLock, ResolvedIndexRate(MissingOrphanLock, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, ActiveMissingLock, ResolvedIndexRate(ActiveMissingLock, RateOrphan)).component = NoSavings
    /\ Finding(VaultID, MissingVaultLock, ResolvedIndexRate(MissingVaultLock, RateOrphan)).component = NoSavings

PricedSavingsEqualsDelta ==
    \A e \in {OrphanCluster, AtThreshold, BelowThreshold, ZeroCost} :
      \A r \in {RateOrphan, RateTen, RateOne, RateZero} :
        (Classify(OrphanID, e, ResolvedIndexRate(e, r)) = "priced"
           => Finding(OrphanID, e, ResolvedIndexRate(e, r)).component = MonthlyCost(e.gib, ResolvedIndexRate(e, r)))

PositiveWitnessesMatch ==
    /\ Classify(VaultID, LockedVault, ResolvedIndexRate(LockedVault, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan)) = "priced"

ExclusionsNeverPriced ==
    /\ Classify(VaultID, LockedVault, ResolvedIndexRate(LockedVault, RateOrphan)) = "excluded"
    /\ Classify(VaultID, UnlockedVault, ResolvedIndexRate(UnlockedVault, RateOrphan)) = "not-matched"
    /\ Classify(VaultID, RetentionActive, ResolvedIndexRate(RetentionActive, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, ProtectedOrphan, ResolvedIndexRate(ProtectedOrphan, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, RetainedOrphan, ResolvedIndexRate(RetainedOrphan, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, ExpiringOrphan, ResolvedIndexRate(ExpiringOrphan, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, EnabledOrphanLock, ResolvedIndexRate(EnabledOrphanLock, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, OverflowQuantity, ResolvedIndexRate(OverflowQuantity, RateMax)) = "arithmetic-overflow"
    /\ \A f \in ResultDomain : f.check = VaultID => f.outcome # "priced"
    /\ \A f \in ResultDomain : f.outcome = "excluded" => f.component = NoSavings

EvaluatedCalls == IF phase = "ready" THEN call - 1 ELSE call
CallAccepted(i) == Len(ConsumerBatch(Calls[i])) = 2
AcceptedCalls == {i \in 1..EvaluatedCalls : CallAccepted(i)}
AcceptedCallPosition(i) == Cardinality({j \in 1..i : CallAccepted(j)})

HistoryMatchesCalls ==
    /\ Len(history) = 2 * Cardinality(AcceptedCalls)
    /\ \A i \in AcceptedCalls :
         /\ history[2 * AcceptedCallPosition(i) - 1] = BatchWithLookback(Calls[i].ev, Calls[i].rate, Calls[i].lookback)[1]
         /\ history[2 * AcceptedCallPosition(i)] = BatchWithLookback(Calls[i].ev, Calls[i].rate, Calls[i].lookback)[2]
    /\ (~rejected => public_result = consumer_result)
    /\ (rejected => public_result = <<>> /\ consumer_result = <<>>)
    /\ (Len(consumer_result) = 0 \/ Len(consumer_result) = 2)

LastEvaluatedCall == IF phase = "ready" THEN call - 1 ELSE call
LastCallAccepted == IF LastEvaluatedCall > 0 THEN CallAccepted(LastEvaluatedCall) ELSE FALSE

ConsumerBoundaryMatchesPublic ==
    /\ public_result = consumer_result
    /\ (Len(consumer_result) > 0 => LastCallAccepted)
    /\ (~LastCallAccepted => consumer_result = <<>> /\ public_result = <<>> /\ publication = <<>>)
    /\ \A f \in ResultDomain :
         PricedComponent(f) = IF f.outcome = "priced" THEN f.component ELSE NoSavings

NoUnverifiedPublication ==
    /\ \A f \in ResultDomain : f.outcome # "priced" => PricedComponent(f) = NoSavings
    /\ (Len(consumer_result) = 0 => publication = <<>>)
    /\ (Len(consumer_result) # 2 \/ publication = Publication(consumer_result))

HappyWitness ==
    IF phase # "done" THEN FALSE
    ELSE Scenario = "happy"
        /\ Len(history) = 4
        /\ history[1].check = VaultID
        /\ history[1].outcome = "excluded" /\ history[1].component = NoSavings
        /\ history[2].check = OrphanID /\ history[2].outcome = "not-matched"
        /\ history[3].check = VaultID /\ history[3].outcome = "not-matched"
        /\ history[4].check = OrphanID /\ history[4].subject = "cluster-1"
        /\ history[4].scope = "scope-1"
        /\ history[4].outcome = "priced" /\ history[4].component = 500
        /\ Publication(public_result) = <<[whole |-> 5, fractional |-> 0, fractionalDigits |-> 2]>>
    /\ Publication(<<Finding(VaultID, OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan)), Finding(OrphanID, OrphanCluster, ResolvedIndexRate(OrphanCluster, RateOrphan))>>) = <<[whole |-> 5, fractional |-> 0, fractionalDigits |-> 2]>>
        /\ public_result = <<history[3], history[4]>>
        /\ consumer_result = public_result
        /\ ~rejected
        /\ publication = <<[whole |-> 5, fractional |-> 0, fractionalDigits |-> 2]>>

MissingPriceRecoveryWitness ==
    /\ Len(history) >= 4
    /\ history[2].outcome = "priced"
    /\ history[2].component = 500
    /\ history[4].outcome = "not-assessed-price"
    /\ history[4].component = NoSavings
    /\ consumer_result = <<history[3], history[4]>>
    /\ publication = <<>>

FailureWitness ==
    IF phase # "done" THEN FALSE
    ELSE IF Scenario # "failure" \/ Len(history) # 4 \/ Len(attempted_result) # 2 THEN FALSE
    ELSE
        /\ history[2].check = OrphanID
        /\ history[2].outcome = "priced"
        /\ history[2].component = 500
        /\ history[3].subject = "unknown"
        /\ history[3].scope = NoText
        /\ history[3].outcome = "not-assessed-missing"
        /\ history[3].component = NoSavings
        /\ PricedComponent(history[3]) = NoSavings
        /\ history[4].check = OrphanID
        /\ history[4].subject = "unknown"
        /\ history[4].scope = NoText
        /\ history[4].outcome = "not-assessed-missing"
        /\ history[4].component = NoSavings
        /\ PricedComponent(history[4]) = NoSavings
        /\ ~rejected
        /\ LastCallAccepted
        /\ public_result = consumer_result
        /\ consumer_result = <<history[3], history[4]>>
        /\ publication = <<>>
EdgeWitness ==
    IF phase # "done" THEN FALSE
    ELSE
        /\ Scenario = "edge"
        /\ Len(history) = 8
        /\ rejected
        /\ ~CallAccepted(5)
        /\ Calls[5].current_finding /\ Calls[5].finding_matches
        /\ ConsumerBatch(Calls[5]) = <<>>
        /\ Calls[5].lookback = 1
        /\ BatchWithLookback(Calls[5].ev, Calls[5].rate, Calls[5].lookback)[2].outcome = "priced"
        /\ ~Calls[6].current_finding /\ Calls[6].finding_matches
        /\ ConsumerBatch(Calls[6]) = <<>>
        /\ Calls[7].current_finding /\ ~Calls[7].finding_matches
        /\ ConsumerBatch(Calls[7]) = <<>>
        /\ attempted_result = BatchWithLookback(Calls[7].ev, Calls[7].rate, Calls[7].lookback)
        /\ attempted_result[2].outcome = "priced"
        /\ public_result = <<>>
        /\ consumer_result = <<>>
        /\ publication = <<>>
        /\ history[2].check = OrphanID
        /\ history[2].outcome = "priced" /\ history[2].component = 100
        /\ history[4].check = OrphanID
        /\ history[4].outcome = "below-threshold" /\ history[4].subject = "cluster-1"
        /\ history[4].scope = "scope-1" /\ history[4].component = NoSavings
        /\ history[5].check = VaultID /\ history[5].outcome = "excluded"
        /\ history[5].component = NoSavings
        /\ history[6].check = OrphanID /\ history[6].outcome = "not-matched"
        /\ history[6].component = NoSavings
        /\ history[7].check = VaultID /\ history[7].outcome = "not-assessed-missing"
        /\ history[7].subject = "unknown" /\ history[7].scope = NoText
        /\ history[7].component = NoSavings
        /\ history[8].check = OrphanID
        /\ history[8].outcome = "not-assessed-missing"
        /\ history[8].subject = "unknown" /\ history[8].scope = NoText
        /\ history[8].component = NoSavings

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
