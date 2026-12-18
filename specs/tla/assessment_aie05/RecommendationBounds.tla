---- MODULE RecommendationBounds ----
EXTENDS Integers, Sequences

WordMax == <<65535, 65535, 65535, 65535, 65535, 65535, 65535, 32767>>
WordMin == <<0, 0, 0, 0, 0, 0, 0, 32768>>

StepWord(word, delta) ==
  LET boundary == IF delta = 1 THEN 65535 ELSE 0
      changes(i) == \A j \in 1..(i - 1) : word[j] = boundary
  IN [i \in 1..8 |-> IF changes(i) THEN (word[i] + delta + 65536) % 65536 ELSE word[i]]

Accumulate(acc, delta) ==
  LET next == StepWord(acc.units, delta)
      negative == acc.units[8] >= 32768
      nextNegative == next[8] >= 32768
      overflow == (negative = (delta < 0)) /\ negative # nextNegative
  IN [units |-> next, wraps |-> acc.wraps + (IF overflow THEN delta ELSE 0)]

FinishTotal(acc) == IF acc.wraps = 0 THEN acc.units ELSE "overflow"

RecoversAtLimit(delta) ==
  LET initial == [units |-> IF delta = 1 THEN WordMax ELSE WordMin, wraps |-> 0]
      crossed == Accumulate(initial, delta)
      restored == Accumulate(crossed, -delta)
      inward == Accumulate(initial, -delta)
  IN /\ crossed.wraps = delta
     /\ crossed.units = (IF delta = 1 THEN WordMin ELSE WordMax)
     /\ FinishTotal(crossed) = "overflow"
     /\ FinishTotal(restored) = initial.units
     /\ inward.wraps = 0
     /\ FinishTotal(Accumulate(inward, delta)) = initial.units

Admission(rows, scopes, longestIdentity, scopeBytes, resultBytes) ==
  CASE rows > 4096 -> "TooManyRecommendations"
    [] rows <= 4096 /\ scopes > 4096 -> "TooManyScopes"
    [] OTHER -> IF longestIdentity = 0 \/ longestIdentity > 4096 THEN "InvalidIdentity"
                ELSE IF scopeBytes > 1048576 \/ resultBytes > 1048576 - scopeBytes
                     THEN "OutputTooLarge" ELSE "accepted"

AdmissionBoundaries ==
  /\ Admission(4096, 4096, 4096, 262144, 786432) = "accepted"
  /\ Admission(4097, 1, 1, 32, 128) = "TooManyRecommendations"
  /\ Admission(1, 4097, 1, 32, 128) = "TooManyScopes"
  /\ Admission(1, 1, 4097, 32, 128) = "InvalidIdentity"
  /\ Admission(1, 1, 0, 32, 128) = "InvalidIdentity"
  /\ Admission(4096, 4096, 4096, 262144, 786433) = "OutputTooLarge"
  /\ Admission(1, 4096, 4096, 1048577, 0) = "OutputTooLarge"
====
