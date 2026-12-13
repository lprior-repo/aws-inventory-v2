------------------------- MODULE BatchAccounting -------------------------
EXTENDS Naturals, FiniteSets, Sequences

(*
  Bounded projection_outbox accounting model.

  Every row mutation represents one transaction under projection revision
  advisory lock (14,1). Upgrade is likewise one transaction: acquire that
  fence, count physical rows, write the exact ledger and migration marker,
  commit. Thus the actions serialize at transaction boundaries. The legacy
  batch ACK models binaries that delete rows without debiting the ledger.
  Production cutover requires those writers stopped; no legacy ACK is allowed
  after Upgrade in the main configuration.
*)

CONSTANTS Keys, MaxRevision, AllowLegacyAfterUpgrade
ASSUME /\ IsFiniteSet(Keys) /\ Cardinality(Keys) > 0
       /\ MaxRevision = 2
       /\ AllowLegacyAfterUpgrade \in BOOLEAN

AckChoices == { [key |-> k, rev |-> r] : k \in Keys, r \in 1..MaxRevision }
RECURSIVE SeqLen(_, _)
SeqLen(S, n) ==
    IF n = 0 THEN { <<>> }
    ELSE { Append(s, x) : s \in SeqLen(S, n - 1), x \in S }
AckBatches == SeqLen(AckChoices, 0) \cup SeqLen(AckChoices, 1)
              \cup SeqLen(AckChoices, 2) \cup SeqLen(AckChoices, 3)

VARIABLES rows, ledger, upgraded
vars == <<rows, ledger, upgraded>>

Present == { k \in Keys : rows[k] > 0 }

Init ==
    /\ rows = [k \in Keys |-> 1]
    /\ ledger = Cardinality(Keys)
    /\ upgraded = FALSE

Commit(k) ==
    /\ k \in Keys
    /\ rows[k] = 1
    /\ rows' = [rows EXCEPT ![k] = 2]
    /\ UNCHANGED <<ledger, upgraded>>

Matches(acks) ==
    { k \in Keys : rows[k] > 0
        /\ \E i \in 1..Len(acks) :
            acks[i].key = k /\ acks[i].rev = rows[k] }

DeleteMatches(acks) ==
    [k \in Keys |-> IF k \in Matches(acks) THEN 0 ELSE rows[k]]

BatchAck(acks) ==
    /\ Len(acks) > 0
    /\ acks \in AckBatches
    /\ rows' = DeleteMatches(acks)
    /\ ledger' = ledger - Cardinality(Matches(acks))
    /\ UNCHANGED upgraded

LegacyBatchAck(acks) ==
    /\ Len(acks) > 0
    /\ acks \in AckBatches
    /\ (~upgraded \/ AllowLegacyAfterUpgrade)
    /\ rows' = DeleteMatches(acks)
    /\ UNCHANGED <<ledger, upgraded>>

Upgrade ==
    /\ ~upgraded
    /\ ledger' = Cardinality(Present)
    /\ upgraded' = TRUE
    /\ UNCHANGED rows

Next ==
    \/ Upgrade
    \/ \E k \in Keys : Commit(k)
    \/ \E acks \in AckBatches : BatchAck(acks)
    \/ \E acks \in AckBatches : LegacyBatchAck(acks)

TypeOK ==
    /\ rows \in [Keys -> 0..MaxRevision]
    /\ ledger \in Nat
    /\ upgraded \in BOOLEAN

ExactAfterUpgrade == upgraded => ledger = Cardinality(Present)
UpgradeEventually == <>upgraded

Spec == Init /\ [][Next]_vars /\ WF_vars(Upgrade)

=============================================================================
