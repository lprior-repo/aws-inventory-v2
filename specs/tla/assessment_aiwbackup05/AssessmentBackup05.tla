---- MODULE AssessmentBackup05 ----
EXTENDS Integers, Sequences, FiniteSets

\* Bounded transition model of the real wbackup05 pure core and its consuming
\* boundary. Every call assesses both stable IDs over the same evidence.
\* Source: crates/assessment/src/waste/wbackup05.rs

\* Rates, observations, and amounts below are abstract model fixtures only,
\* not AWS source data, authoritative prices, or realized savings.
CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbackup05"
VaultID == "backup.vault_lock_excluded_cleanup"
OrphanID == "backup.orphaned_cluster_snapshot"
Checks == {VaultID, OrphanID}
Kinds == {"recovery-point", "cluster-snapshot"}
StorageClasses == {"warm", "cold"}

\* Missing values are distinct sentinels, never zero, a negative saving, or a
\* successful result. TLC only enumerates representable model integers, so the
\* overflow fixture uses a named bound far below the real i128 limit. The
\* genuine i128 checked-multiplication overflow is proven in Rust/Verus; this
\* model verifies only the overflow classification branch.
Missing == -1
NoText == "<missing>"
MissingKind == "missing-kind"
NoSavings == "no-savings"
OverflowBound == 1000000
\* Model timestamps and lookbacks use whole-day units, preserving the exact
\* boundary while keeping TLC arithmetic bounded.
Day == 1
Lookback == 30
Threshold == 100

TextDomain == {NoText, "", "rp-vault", "cluster-1", "scope-1"}
KindDomain == Kinds \union {MissingKind}
TimeDomain == {Missing, 0, 1, 10 * Day, 30 * Day - 1, 30 * Day, 45 * Day}
StatusDomain == {"complete", "partial", "failed", "missing"}
GibDomain == {Missing, -10, 0, 9, 10, 500, OverflowBound}
RateDomain == {Missing, -25, 0, 1, 10, 25}
RateFractionalDigits == 2
CurrencyDomain == {NoText, "USD", "EUR"}
RateScopeDomain == {NoText, "scope-1", "other-scope"}
RateSourceDomain == {NoText, "price-feed-1"}
StorageClassDomain == {Missing, "warm", "cold"}
RateTimeDomain == {Missing, 0, 30 * Day, 45 * Day}
LockDomain == {"disabled", "enabled", "not-configured", "missing"}
ProtectionDomain == {"none", "enforced", "missing"}
RetentionDomain == {"none", "locked", "missing"}
AbsenceProofDomain == {"trusted", "missing"}
ClusterOwnershipDomain == {"absent", "active", "missing"}
AmountDomain == {0, 1, 9, 10, 25, 90, 100, 125, 225, 250, 500, 5000, 12500, OverflowBound}

Evidence(id, scope, kind, start, end, status, gib, locked, protection, retention) ==
    [id |-> id, scope |-> scope, kind |-> kind, storageClass |-> "warm",
     start |-> start, end |-> end, status |-> status, gib |-> gib,
     locked |-> locked, absence |-> "trusted", ownership |-> "absent",
     protection |-> protection, retention |-> retention]

CommonPresent(ev) ==
    /\ ev.id # NoText /\ ev.id # ""
    /\ ev.scope # NoText /\ ev.scope # ""
    /\ ev.kind \in Kinds

IntervalCovers(ev) ==
    /\ ev.start >= 0
    /\ ev.end >= ev.start
    /\ Lookback > 0
    /\ ev.end - ev.start >= Lookback * Day

EligibleKind(check, ev) ==
    IF check = VaultID
    THEN ev.kind = "recovery-point"
    ELSE ev.kind = "cluster-snapshot"

RateFor(ev, amount) ==
    [amount |-> amount, unit |-> "GB-Mo", digits |-> RateFractionalDigits,
     currency |-> "USD", scope |-> ev.scope, storageClass |-> ev.storageClass,
     start |-> ev.start, end |-> ev.end, source |-> "price-feed-1"]
NoRate == [amount |-> Missing, digits |-> Missing,
    currency |-> NoText, scope |-> NoText, storageClass |-> Missing,
    start |-> Missing, end |-> Missing, source |-> NoText]
RateAmount(rate) == rate.amount
RatePresent(rate) == RateAmount(rate) # Missing
RateBoundTo(ev, rate) ==
    /\ rate.unit = "GB-Mo"
    /\ rate.currency = "USD"
    /\ rate.digits = 2
    /\ rate.scope = ev.scope
    /\ rate.storageClass = ev.storageClass
    /\ rate.source # NoText
    /\ rate.start # Missing
    /\ rate.end # Missing
    /\ rate.start <= ev.start
    /\ rate.end >= ev.end
    /\ rate.end >= rate.start
    /\ rate.amount >= 0
MonthlyCost(gib, rate) == gib * RateAmount(rate)
ProductFits(gib, rate) == 0 <= MonthlyCost(gib, rate) /\ MonthlyCost(gib, rate) <= OverflowBound

\* Exactly the exec/spec threshold rule: zero and negative costs never become
\* savings, including when the configured threshold is zero or negative.
ThresholdClass(cost, threshold) ==
    IF cost > 0 /\ cost >= threshold THEN "priced" ELSE "below-threshold"

Classify(check, ev, rate) ==
    IF ~CommonPresent(ev)
    THEN "not-assessed-missing"
    ELSE IF ev.status = "missing" \/ ev.protection = "missing" \/ ev.retention = "missing"
             \/ ev.start = Missing \/ ev.end = Missing
         THEN "not-assessed-missing"
         ELSE IF ~IntervalCovers(ev)
              THEN "not-assessed-missing"
              ELSE IF ~EligibleKind(check, ev)
                   THEN "not-matched"
                        ELSE IF ev.status # "complete"
                             THEN "not-assessed-observation"
                   ELSE IF check = VaultID
                        THEN IF ev.locked = "missing"
                             THEN "not-assessed-missing"
                             ELSE IF ev.locked # "disabled"
                                     \/ ev.protection # "none"
                                     \/ ev.retention # "none"
                                  THEN "excluded"
                                  ELSE "not-matched"
                        ELSE IF ev.locked = "missing" \/ ev.absence # "trusted"
                                \/ ev.ownership = "missing"
                             THEN "not-assessed-missing"
                             ELSE IF ev.ownership = "active"
                                  THEN "not-matched"
                                  ELSE IF ev.locked # "disabled"
                                          \/ ev.protection # "none" \/ ev.retention # "none"
                                       THEN "excluded"
                                  ELSE IF ev.storageClass \notin StorageClasses
                                  THEN "not-assessed-missing"
                                  ELSE IF ev.gib = Missing
                                  THEN "not-assessed-missing"
                                  ELSE IF ~RatePresent(rate)
                                       THEN "not-assessed-price"
                                  ELSE IF ev.gib < 0
                                       THEN "not-assessed-invalid-price"
                                  ELSE IF ~RateBoundTo(ev, rate)
                                       THEN "not-assessed-invalid-price"
                                  ELSE IF ~ProductFits(ev.gib, rate)
                                       THEN "arithmetic-overflow"
                                  ELSE ThresholdClass(
                                           MonthlyCost(ev.gib, rate), Threshold)

\* Public findings redact identity when required evidence is missing or observation is unavailable.
\* Unpriced is not numeric zero.
Finding(check, ev, rate) ==
    LET outcome == Classify(check, ev, rate)
    IN [subject |-> IF outcome = "not-assessed-missing"
                       \\/ outcome = "not-assessed-observation"
                       \\/ ev.id = NoText \\/ ev.id = "" THEN "unknown" ELSE ev.id,
        scope |-> IF outcome = "not-assessed-missing"
                    \\/ outcome = "not-assessed-observation"
                    THEN NoText ELSE ev.scope,
        check |-> check,
        outcome |-> outcome,
        currency |-> rate.currency,
        rateDigits |-> rate.digits,
        component |-> IF outcome = "priced"
                       THEN MonthlyCost(ev.gib, rate) ELSE NoSavings]

Batch(ev, rate) == <<Finding(VaultID, ev, rate), Finding(OrphanID, ev, rate)>>
PricedComponent(f) == IF f.outcome = "priced" THEN f.component ELSE NoSavings
\* fractional is the unscaled remainder; fractionalDigits preserves required zero padding.
MinorUnitsToMajor(amount, digits) ==
    [whole |-> amount \div (10 ^ digits),
     fractional |-> amount % (10 ^ digits), fractionalDigits |-> digits]
Publication(batch) ==
    IF batch[2].outcome = "priced" /\ batch[2].currency = "USD"
        /\ batch[2].rateDigits = 2
    THEN <<MinorUnitsToMajor(batch[2].component, batch[2].rateDigits)>> ELSE <<>>

\* Fixtures include positive, near-miss, insufficient-evidence, protection,
\* invalid-value, interval-boundary and arithmetic-boundary controls.
LockedVault == Evidence("rp-vault", "scope-1", "recovery-point",
    0, 45 * Day, "complete", Missing, "enabled", "none", "none")
UnlockedVault == Evidence("rp-vault", "scope-1", "recovery-point",
    0, 45 * Day, "complete", 500, "disabled", "none", "none")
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
    0, Missing, "complete", 500, "disabled", "none", "none")
ShortLookback == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 10 * Day, "complete", 500, "disabled", "none", "none")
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
MissingVaultLock == Evidence("rp-vault", "scope-1", "recovery-point",
    0, 45 * Day, "complete", Missing, "missing", "none", "none")
MissingKindEvidence == Evidence("cluster-1", "scope-1", MissingKind,
    0, 45 * Day, "complete", 500, "disabled", "none", "none")
RetentionActive == Evidence("rp-vault", "scope-1", "recovery-point",
    0, 45 * Day, "complete", Missing, "disabled", "none", "locked")
ProtectedOrphan == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 500, "disabled", "enforced", "none")
RetainedOrphan == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 500, "disabled", "none", "locked")
ZeroCost == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 0, "disabled", "none", "none")
AtThreshold == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 10, "disabled", "none", "none")
BelowThreshold == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", 9, "disabled", "none", "none")
NegativeQuantity == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", -10, "disabled", "none", "none")
OverflowQuantity == Evidence("cluster-1", "scope-1", "cluster-snapshot",
    0, 45 * Day, "complete", OverflowBound, "disabled", "none", "none")
MissingStorageClass == [OrphanCluster EXCEPT !.storageClass = Missing]

Fixtures == {LockedVault, UnlockedVault, OrphanCluster, MissingStorageClass, MissingAbsenceProof,
    MissingOwnership, ActiveCluster, ActiveMissingLock, ActiveLockedCluster,
    ActiveProtectedCluster, ActiveRetainedCluster, MissingOrphanLock, EnabledOrphanLock, MissingScope,
    MissingInterval, ShortLookback, ExactInterval, ShortExactInterval,
    PartialObservation, MissingObservation, MissingProtection, MissingRetention,
    MissingVaultLock, MissingKindEvidence, RetentionActive, ProtectedOrphan,
    RetainedOrphan, ZeroCost, AtThreshold, BelowThreshold, NegativeQuantity,
    OverflowQuantity}

RateOrphan == 25
RateTen == 10
RateOne == 1
RateZero == 0

Call(ev, rate) == [ev |-> ev, rate |-> rate]
HappyCalls == <<Call(LockedVault, RateFor(LockedVault, RateOrphan)), Call(OrphanCluster, RateFor(OrphanCluster, RateOrphan))>>
FailureCalls == <<Call(OrphanCluster, RateFor(OrphanCluster, RateOrphan)), Call(MissingScope, RateFor(MissingScope, RateOrphan))>>
EdgeCalls == <<Call(AtThreshold, RateFor(AtThreshold, RateTen)), Call(BelowThreshold, RateFor(BelowThreshold, RateTen)),
    Call(RetentionActive, RateFor(RetentionActive, RateOrphan))>>
Calls ==
    CASE Scenario = "happy" -> HappyCalls
      [] Scenario = "failure" -> FailureCalls
      [] Scenario = "edge" -> EdgeCalls
CallLimit == Len(Calls)

ResultDomain == {Finding(c, e, RateFor(e, r)) : c \in Checks, e \in Fixtures, r \in RateDomain}
MajorAmountDomain ==
    {[whole |-> amount \div (10 ^ RateFractionalDigits),
      fractional |-> amount % (10 ^ RateFractionalDigits),
      fractionalDigits |-> RateFractionalDigits] : amount \in AmountDomain}
PublicationDomain == {<<>>} \union {<<amount>> : amount \in MajorAmountDomain}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = <<>>
    /\ consumer_result = <<>>
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET c == Calls[call]
           b == Batch(c.ev, c.rate)
       IN /\ public_result' = b
          /\ consumer_result' = b
          /\ history' = history \o b
          /\ publication' = Publication(b)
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
    /\ public_result \in Seq(ResultDomain) /\ Len(public_result) \in {0, 2}
    /\ consumer_result \in Seq(ResultDomain) /\ Len(consumer_result) \in {0, 2}
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= 2 * CallLimit
    /\ publication \in PublicationDomain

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
    /\ Classify(VaultID, OrphanCluster, RateFor(OrphanCluster, RateOrphan)) = "not-matched"
    /\ Classify(OrphanID, LockedVault, RateFor(LockedVault, RateOrphan)) = "not-matched"
    /\ Classify(VaultID, LockedVault, RateFor(LockedVault, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, OrphanCluster, RateFor(OrphanCluster, RateOrphan)) = "priced"
    /\ Classify(OrphanID, ActiveCluster, RateFor(ActiveCluster, RateOrphan)) = "not-matched"
    /\ Classify(OrphanID, ActiveLockedCluster, RateFor(ActiveLockedCluster, RateOrphan)) = "not-matched"
    /\ Classify(OrphanID, ActiveProtectedCluster, RateFor(ActiveProtectedCluster, RateOrphan)) = "not-matched"
    /\ Classify(OrphanID, ActiveRetainedCluster, RateFor(ActiveRetainedCluster, RateOrphan)) = "not-matched"
    /\ \A f \in ResultDomain :          f.outcome = "priced" => f.check = OrphanID

ThresholdEitherSide ==
    /\ Classify(OrphanID, AtThreshold, RateFor(AtThreshold, RateTen)) = "priced"
    /\ MonthlyCost(AtThreshold.gib, RateFor(AtThreshold, RateTen)) = Threshold
    /\ Classify(OrphanID, BelowThreshold, RateFor(BelowThreshold, RateTen)) = "below-threshold"
    /\ MonthlyCost(BelowThreshold.gib, RateFor(BelowThreshold, RateTen)) = 90
    /\ Classify(OrphanID, ExactInterval, RateFor(ExactInterval, RateTen)) = "priced"
    /\ Classify(OrphanID, ShortExactInterval, RateFor(ShortExactInterval, RateTen)) = "not-assessed-missing"
    /\ \A e \in {OrphanCluster, AtThreshold, BelowThreshold, ZeroCost} :
         \A r \in {RateOrphan, RateTen, RateOne, RateZero} :
           (Classify(OrphanID, e, RateFor(e, r)) = "priced"
              <=> MonthlyCost(e.gib, RateFor(e, r)) > 0 /\ MonthlyCost(e.gib, RateFor(e, r)) >= Threshold)

NotAssessedHasNoSavings ==
    /\ Classify(OrphanID, MissingScope, RateFor(MissingScope, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingInterval, RateFor(MissingInterval, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, ShortLookback, RateFor(ShortLookback, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, OrphanCluster, NoRate) = "not-assessed-price"
    /\ Classify(OrphanID, MissingStorageClass, RateFor(MissingStorageClass, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.storageClass = "cold"]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, NegativeQuantity, RateFor(NegativeQuantity, RateOrphan)) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.amount = -25]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.digits = 0]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.digits = 11]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.currency = "EUR"]) = "not-assessed-invalid-price"
    /\ Finding(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.currency = "EUR"]).component = NoSavings
    /\ Publication(<<Finding(VaultID, OrphanCluster, RateFor(OrphanCluster, RateOrphan)), Finding(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.currency = "EUR"])>>) = <<>>
    /\ Publication(<<Finding(VaultID, OrphanCluster, RateFor(OrphanCluster, RateOrphan)), Finding(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.digits = 11])>>) = <<>>
    /\ Publication(<<Finding(VaultID, OrphanCluster, RateFor(OrphanCluster, RateOrphan)), Finding(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.digits = 0])>>) = <<>>
    /\ Classify(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.amount = Missing]) = "not-assessed-price"
    /\ Classify(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.scope = "other-scope"]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, OrphanCluster, [RateFor(OrphanCluster, RateOrphan) EXCEPT !.end = 30 * Day - 1]) = "not-assessed-invalid-price"
    /\ Classify(OrphanID, PartialObservation, RateFor(PartialObservation, RateOrphan)) = "not-assessed-observation"
    /\ Classify(OrphanID, MissingObservation, RateFor(MissingObservation, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingProtection, RateFor(MissingProtection, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingRetention, RateFor(MissingRetention, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingAbsenceProof, RateFor(MissingAbsenceProof, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingOwnership, RateFor(MissingOwnership, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, MissingOrphanLock, RateFor(MissingOrphanLock, RateOrphan)) = "not-assessed-missing"
    /\ Classify(OrphanID, ActiveMissingLock, RateFor(ActiveMissingLock, RateOrphan)) = "not-assessed-missing"
    /\ Classify(VaultID, MissingVaultLock, RateFor(MissingVaultLock, RateOrphan)) = "not-assessed-missing"
    /\ Finding(OrphanID, MissingScope, RateFor(MissingScope, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, OrphanCluster, NoRate).component = NoSavings
    /\ Finding(OrphanID, MissingObservation, RateFor(MissingObservation, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, PartialObservation, RateFor(PartialObservation, RateOrphan)).subject = "unknown"
    /\ Finding(OrphanID, PartialObservation, RateFor(PartialObservation, RateOrphan)).scope = NoText
    /\ Finding(OrphanID, PartialObservation, RateFor(PartialObservation, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingObservation, RateFor(MissingObservation, RateOrphan)).subject = "unknown"
    /\ Finding(OrphanID, MissingObservation, RateFor(MissingObservation, RateOrphan)).scope = NoText
    /\ Finding(OrphanID, MissingProtection, RateFor(MissingProtection, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingRetention, RateFor(MissingRetention, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingAbsenceProof, RateFor(MissingAbsenceProof, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingOwnership, RateFor(MissingOwnership, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, MissingOrphanLock, RateFor(MissingOrphanLock, RateOrphan)).component = NoSavings
    /\ Finding(OrphanID, ActiveMissingLock, RateFor(ActiveMissingLock, RateOrphan)).component = NoSavings
    /\ Finding(VaultID, MissingVaultLock, RateFor(MissingVaultLock, RateOrphan)).component = NoSavings

PricedSavingsEqualsDelta ==
    \A e \in {OrphanCluster, AtThreshold, BelowThreshold, ZeroCost} :
      \A r \in {RateOrphan, RateTen, RateOne, RateZero} :
        (Classify(OrphanID, e, RateFor(e, r)) = "priced"
           => Finding(OrphanID, e, RateFor(e, r)).component = MonthlyCost(e.gib, RateFor(e, r)))

ExclusionsNeverPriced ==
    /\ Classify(VaultID, LockedVault, RateFor(LockedVault, RateOrphan)) = "excluded"
    /\ Classify(VaultID, UnlockedVault, RateFor(UnlockedVault, RateOrphan)) = "not-matched"
    /\ Classify(VaultID, RetentionActive, RateFor(RetentionActive, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, ProtectedOrphan, RateFor(ProtectedOrphan, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, RetainedOrphan, RateFor(RetainedOrphan, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, EnabledOrphanLock, RateFor(EnabledOrphanLock, RateOrphan)) = "excluded"
    /\ Classify(OrphanID, OverflowQuantity, RateFor(OverflowQuantity, RateOrphan)) = "arithmetic-overflow"
    /\ \A f \in ResultDomain : f.check = VaultID => f.outcome # "priced"
    /\ \A f \in ResultDomain : f.outcome = "excluded" => f.component = NoSavings

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = 2 * (call - 1))
    /\ (phase = "done" => Len(history) = 2 * call)
    /\ \A i \in 1..CallLimit :
         /\ (2 * i - 1 > Len(history)
             \/ history[2 * i - 1] = Finding(VaultID, Calls[i].ev, Calls[i].rate))
         /\ (2 * i > Len(history)
             \/ history[2 * i] = Finding(OrphanID, Calls[i].ev, Calls[i].rate))
    /\ (Len(history) = 0 => public_result = <<>>)
    /\ (Len(history) = 0
        \/ public_result = <<history[Len(history) - 1], history[Len(history)]>>)

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (phase = "ready" /\ call = 1 => public_result = <<>>)
    /\ (Len(history) = 0
        \/ consumer_result = <<history[Len(history) - 1], history[Len(history)]>>)
    /\ \A f \in ResultDomain :
         PricedComponent(f) = IF f.outcome = "priced" THEN f.component ELSE NoSavings

NoUnverifiedPublication ==
    /\ \A f \in ResultDomain : f.outcome # "priced" => PricedComponent(f) = NoSavings
    /\ (Len(public_result) = 0 => publication = <<>>)
    /\ (Len(public_result) # 2 \/ publication = Publication(public_result))
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

\* Witness 1: each deployed positive isolates only its own ID and evidence.
HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done" /\ Len(history) = 4
    /\ history[1].check = VaultID
    /\ history[1].outcome = "excluded" /\ history[1].component = NoSavings
    /\ history[2].check = OrphanID /\ history[2].outcome = "not-matched"
    /\ history[3].check = VaultID /\ history[3].outcome = "not-matched"
    /\ history[4].check = OrphanID /\ history[4].subject = "cluster-1"
    /\ history[4].scope = "scope-1"
    /\ history[4].outcome = "priced" /\ history[4].component = 12500
    /\ Publication(public_result) = <<[whole |-> 125, fractional |-> 0, fractionalDigits |-> 2]>>
    /\ Publication(<<Finding(VaultID, OrphanCluster, RateFor(OrphanCluster, RateOrphan)), Finding(OrphanID, OrphanCluster, RateFor(OrphanCluster, RateOrphan))>>) = <<[whole |-> 125, fractional |-> 0, fractionalDigits |-> 2]>>
    /\ public_result = <<history[3], history[4]>>
    /\ consumer_result = public_result
    /\ publication = <<[whole |-> 125, fractional |-> 0, fractionalDigits |-> 2]>>

\* Witness 2: valid immediately before missing scope; no stale priced result.
MissingPriceRecoveryWitness ==
    /\ Classify(OrphanID, OrphanCluster, NoRate) = "not-assessed-price"
    /\ Classify(OrphanID, OrphanCluster, RateFor(OrphanCluster, RateOrphan)) = "priced"
    /\ Finding(OrphanID, OrphanCluster, NoRate).component = NoSavings
    /\ Finding(OrphanID, OrphanCluster, RateFor(OrphanCluster, RateOrphan)).component = 12500

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done" /\ Len(history) = 4
    /\ history[2].outcome = "priced" /\ history[2].component = 12500
    /\ Publication(history[1..2]) = <<[whole |-> 125, fractional |-> 0, fractionalDigits |-> 2]>>
    /\ history[4].subject = "unknown" /\ history[4].scope = NoText
    /\ history[4].check = OrphanID
    /\ history[4].outcome = "not-assessed-missing"
    /\ history[4].component = NoSavings
    /\ PricedComponent(history[4]) = NoSavings
    /\ public_result = <<history[3], history[4]>>
    /\ consumer_result = public_result
    /\ publication = <<>>

\* Witness 3: exact/below threshold and retention exclusion at the boundary.
EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done" /\ Len(history) = 6
    /\ history[2].check = OrphanID
    /\ history[2].outcome = "priced" /\ history[2].component = 100
    /\ history[4].check = OrphanID
    /\ history[4].outcome = "below-threshold" /\ history[4].component = NoSavings
    /\ history[5].check = VaultID /\ history[5].outcome = "excluded"
    /\ history[5].component = NoSavings
    /\ history[6].check = OrphanID /\ history[6].outcome = "not-matched"
    /\ public_result = <<history[5], history[6]>>
    /\ consumer_result = public_result
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
