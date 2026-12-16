---- MODULE AssessmentAio14 ----
EXTENDS Naturals, Sequences

Signals ==
    <<[date |-> "2031-04-05", instant |-> "", source |-> "health:a", kind |-> "HealthChange", validity |-> "Dated"],
      [date |-> "2031-04-05", instant |-> "", source |-> "health:b", kind |-> "HealthChange", validity |-> "Dated"],
      [date |-> "2031-04-05", instant |-> "2031-04-05T12:00:00Z", source |-> "health:e1", kind |-> "HealthChange", validity |-> "Dated"],
      [date |-> "", instant |-> "", source |-> "lifecycle:runtime-1", kind |-> "Lifecycle", validity |-> "Undated"],
      [date |-> "2031-02-30", instant |-> "", source |-> "retirement:notice-1", kind |-> "Retirement", validity |-> "Invalid"]>>

VARIABLES cursor, dated, undated, rejected
vars == <<cursor, dated, undated, rejected>>

Init ==
    /\ cursor = 1
    /\ dated = <<>>
    /\ undated = <<>>
    /\ rejected = <<>>

ConsumeDated ==
    /\ cursor <= Len(Signals)
    /\ Signals[cursor].validity = "Dated"
    /\ dated' = Append(dated, [date |-> Signals[cursor].date,
                                instant |-> Signals[cursor].instant,
                                source |-> Signals[cursor].source,
                                kind |-> Signals[cursor].kind])
    /\ undated' = undated
    /\ rejected' = rejected
    /\ cursor' = cursor + 1

ConsumeUndated ==
    /\ cursor <= Len(Signals)
    /\ Signals[cursor].validity = "Undated"
    /\ dated' = dated
    /\ undated' = Append(undated, [source |-> Signals[cursor].source,
                                    kind |-> Signals[cursor].kind,
                                    cause |-> "MissingDate"])
    /\ rejected' = rejected
    /\ cursor' = cursor + 1

RejectInvalid ==
    /\ cursor <= Len(Signals)
    /\ Signals[cursor].validity = "Invalid"
    /\ dated' = dated
    /\ undated' = undated
    /\ rejected' = Append(rejected, Signals[cursor].source)
    /\ cursor' = cursor + 1

Next == ConsumeDated \/ ConsumeUndated \/ RejectInvalid

TypeOK ==
    /\ cursor \in 1..(Len(Signals) + 1)
    /\ dated \in Seq({[date : STRING, instant : STRING, source : STRING, kind : STRING]})
    /\ undated \in Seq({[source : STRING, kind : STRING, cause : STRING]})
    /\ rejected \in Seq(STRING)

NoInvalidPublication ==
    \A entry \in Range(dated): entry.date # "2031-02-30"

DatedOriginsRetained ==
    \A entry \in Range(dated):
        \E signal \in Range(Signals):
            /\ signal.validity = "Dated"
            /\ signal.source = entry.source
            /\ signal.date = entry.date
            /\ signal.instant = entry.instant
            /\ signal.kind = entry.kind

UndatedOriginsRetained ==
    \A entry \in Range(undated):
        \E signal \in Range(Signals):
            /\ signal.validity = "Undated"
            /\ signal.source = entry.source

DatedSourcesSorted ==
    \A index \in 1..(Len(dated) - 1): dated[index].source < dated[index + 1].source

ConsumedSignalsConserved ==
    Len(dated) + Len(undated) + Len(rejected) = cursor - 1

NotReachedHappy == Len(dated) = 0
NotReachedFailure == Len(undated) = 0
NotReachedEdge == Len(dated) < 2

Spec == Init /\ [][Next]_vars
====
