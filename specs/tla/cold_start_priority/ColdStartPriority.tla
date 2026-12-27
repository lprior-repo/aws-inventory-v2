----------------------- MODULE ColdStartPriority -----------------------
EXTENDS Naturals, FiniteSets

CONSTANTS IgnoreHistory, SkipFocus
Roots == 1..4
Long == {3, 4}
Producers == {2, 3}
MultiHop == {2}
Batch == 2

VARIABLES mode, unavailable, cooling, recent, seeded, early, claim
vars == <<mode, unavailable, cooling, recent, seeded, early, claim>>
Ready == Roots \ unavailable
Eligible == (Ready \ cooling) \cap
    (IF mode = "fleet" THEN MultiHop ELSE (Long \cup Producers))
Focus == mode = "unbounded" /\ Cardinality(Eligible) > Batch
          /\ (Eligible \cap Long) # {}

Init ==
  /\ mode \in {"fleet", "bounded", "unbounded"}
  /\ unavailable \in SUBSET Roots
  /\ cooling \in SUBSET (Long \cup Producers)
  /\ recent \in SUBSET Roots
  /\ seeded = FALSE
  /\ early = {}
  /\ claim = {}

Before(a, b, hints) ==
  LET byHistory == a \notin recent /\ b \in recent
      byHint == a \in hints /\ b \notin hints
      sameHistory == (a \in recent) = (b \in recent)
      sameHint == (a \in hints) = (b \in hints)
  IN \/ (IF IgnoreHistory THEN byHint \/ (sameHint /\ a < b)
         ELSE byHistory \/ (sameHistory /\ byHint))
     \/ (sameHint /\ sameHistory /\ a < b)

SeedAndClaim ==
  /\ ~seeded
  /\ UNCHANGED <<mode, unavailable, cooling, recent>>
  /\ seeded' = TRUE
  /\ early' = (IF Focus /\ ~SkipFocus THEN Eligible \cap Long ELSE Eligible) \ recent
  /\ claim' = {r \in Ready :
       Cardinality({s \in Ready : Before(s, r, early')}) < Batch}

Next == SeedAndClaim \/ (seeded /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

NoBlockedHint == early \subseteq (Ready \ (cooling \cup recent))
FleetPolicy == seeded /\ mode = "fleet" => early = MultiHop \cap (Ready \ (cooling \cup recent))
FullBatch == seeded =>
  /\ claim \subseteq Ready
  /\ Cardinality(claim) = (IF Cardinality(Ready) < Batch THEN Cardinality(Ready) ELSE Batch)
HistoryFirst == seeded =>
  \A r \in claim \cap recent : (Ready \ recent) \subseteq claim
HintBreaksTies == seeded =>
  \A a \in claim \ early, b \in early \ claim : (a \notin recent /\ b \in recent)
KeepProducers == seeded /\ ~Focus => early = Eligible \ recent
OnlyChains == seeded /\ Focus => early = (Eligible \cap Long) \ recent
FreshLongChains == seeded /\ mode = "unbounded" /\ recent = {} =>
  ((Ready \ cooling) \cap Long) \subseteq claim
=============================================================================
