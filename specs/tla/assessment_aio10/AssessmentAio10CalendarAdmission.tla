---------------- MODULE AssessmentAio10CalendarAdmission ----------------
EXTENDS Integers, Sequences

CalendarLimit == 4096
Kinds == <<"lifecycle", "known", "unknown">>
Counts == [lifecycle : 0..CalendarLimit, known : 0..CalendarLimit, unknown : 0..CalendarLimit]
EmptyCounts == [lifecycle |-> 0, known |-> 0, unknown |-> 0]
Requests == <<[lifecycle |-> 1, known |-> 1, unknown |-> 4094],
              [lifecycle |-> 1, known |-> 1, unknown |-> 4095],
              [lifecycle |-> 1, known |-> 2, unknown |-> 4093]>>

VARIABLES attempt, cursor, used, charged, snapshot, outcome
vars == <<attempt, cursor, used, charged, snapshot, outcome>>

Request == Requests[attempt]
FinishedCounting == cursor = Len(Kinds) + 1
Run == Kinds[cursor]
Total(counts) == counts.lifecycle + counts.known + counts.unknown

StartPreflight ==
    /\ cursor' = 1
    /\ used' = 0
    /\ charged' = EmptyCounts
    /\ outcome' = "preflight"

Init ==
    /\ attempt = 1
    /\ cursor = 1
    /\ used = 0
    /\ charged = EmptyCounts
    /\ snapshot = EmptyCounts
    /\ outcome = "preflight"

CountRun ==
    /\ outcome = "preflight"
    /\ ~FinishedCounting
    /\ LET pending == Request[Run] - charged[Run]
           available == CalendarLimit - used
           admitted == IF pending <= available THEN pending ELSE available
       IN IF pending > 0 /\ available = 0
          THEN /\ outcome' = "entry_limit_exceeded"
               /\ UNCHANGED <<cursor, used, charged>>
          ELSE /\ cursor' = IF admitted = pending THEN cursor + 1 ELSE cursor
               /\ used' = used + admitted
               /\ charged' = [charged EXCEPT ![Run] = @ + admitted]
               /\ outcome' = "preflight"
    /\ UNCHANGED <<attempt, snapshot>>

Replace ==
    /\ outcome = "preflight"
    /\ FinishedCounting
    /\ snapshot' = charged
    /\ outcome' = "published"
    /\ UNCHANGED <<attempt, cursor, used, charged>>

NextRequest ==
    /\ outcome # "preflight"
    /\ attempt < Len(Requests)
    /\ attempt' = attempt + 1
    /\ StartPreflight
    /\ UNCHANGED snapshot

Done == attempt = Len(Requests) /\ outcome # "preflight" /\ UNCHANGED vars
Next == CountRun \/ Replace \/ NextRequest \/ Done
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
    /\ attempt \in DOMAIN Requests
    /\ cursor \in 1..(Len(Kinds) + 1)
    /\ used \in 0..CalendarLimit
    /\ charged \in Counts
    /\ snapshot \in Counts
    /\ outcome \in {"preflight", "published", "entry_limit_exceeded"}

PreflightConservesEntries ==
    /\ used = Total(charged)
    /\ \A i \in DOMAIN Kinds :
           LET kind == Kinds[i]
           IN IF i < cursor THEN charged[kind] = Request[kind]
              ELSE IF i = cursor THEN charged[kind] <= Request[kind]
              ELSE charged[kind] = 0

AdmissionIsExact ==
    /\ (outcome = "published" => FinishedCounting /\ Total(Request) <= CalendarLimit)
    /\ (outcome = "entry_limit_exceeded" =>
           IF FinishedCounting THEN FALSE
           ELSE /\ used = CalendarLimit
                /\ charged[Run] < Request[Run]
                /\ Total(Request) > CalendarLimit)

SnapshotConservesEntries ==
    /\ Total(snapshot) <= CalendarLimit
    /\ (outcome = "published" => snapshot = Request)

ReplacementIsAtomic ==
    [][snapshot' # snapshot => (outcome' = "published" /\ snapshot' = Request)]_vars

ExactLimitSnapshot == [lifecycle |-> 1, known |-> 1, unknown |-> 4094]
RecoveredSnapshot == [lifecycle |-> 1, known |-> 2, unknown |-> 4093]

EventuallyExactLimitPublished ==
    <>(attempt = 1 /\ outcome = "published" /\ snapshot = ExactLimitSnapshot)

EventuallyOneOverRefused ==
    <>(attempt = 2 /\ outcome = "entry_limit_exceeded" /\ snapshot = ExactLimitSnapshot)

EventuallyRecoveryPublished ==
    <>(attempt = 3 /\ outcome = "published" /\ snapshot = RecoveredSnapshot)

==========================================================================
