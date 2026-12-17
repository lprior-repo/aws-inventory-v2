---- MODULE AssessmentAiu01 ----
EXTENDS Naturals, Sequences

CONSTANT Mode

\* ---------------------------------------------------------------------------
\* Refinement target: crates/assessment/src/ownership/u01.rs
\*   evaluate(configured, team_key, observation)
\*     = validate(configured, team_key)? ; Ok(select(team_key, observation))
\*   validate order: TeamKey::validate, count_admitted, per-entry
\*     (len > MAX_STRATEGY_NAME_BYTES then parse_strategy), missing strategy,
\*     first_duplicate, entry_rank_admitted.
\*   select: first tag whose key equals the configured key, then
\*     evidence_disposition(has_claim, coverage_is_fresh, complete) decides
\*     Fresh / Retained / Absent / Unknown.
\* The model reproduces that order and the publication discipline of a caller
\* that exposes exactly one terminal observation per attempt: the staged
\* observation is archived when, and only when, its attempt publishes.
\* ---------------------------------------------------------------------------

StrategyNames ==
  {"ExplicitOverride", "Directory", "Iac", "Tags", "Stack", "Application",
   "DedicatedAccount", "OptInNaming"}

FixedOrder ==
  <<"ExplicitOverride", "Directory", "Iac", "Tags", "Stack", "Application",
    "DedicatedAccount", "OptInNaming">>

\* Production bound: MAX_STRATEGY_NAME_BYTES = 128, compared as bytes before the
\* name is recognized. 128 bytes is therefore admitted and then reported as an
\* unknown strategy; 129 bytes is rejected as too long first.
X8 == "xxxxxxxx"
X16 == X8 \o X8
X32 == X16 \o X16
X64 == X32 \o X32
X128 == X64 \o X64
\* Two distinct 129-byte payloads: the bound rejects the over-long class, not
\* one specific literal.
OverLongName == X128 \o "x"
OverLongName2 == X128 \o "y"

TooLongName(n) == n = OverLongName \/ n = OverLongName2

Teams == {"team-key:payments", "team-key:storage"}
ControlKey == "team-key:control"
InvalidKey == ""
KeyValues == Teams \cup {InvalidKey}
ValidKey(k) == k \in Teams

ValueOf(k) == IF k = "team-key:payments" THEN "blue" ELSE "green"

\* Claims carry their own source, resource, and origin attempt. Attempt metadata
\* is separate so failed reads cannot rewrite retained-claim provenance.
InheritedKey == "team-key:owner-team"
InheritedRow == [key |-> InheritedKey, value |-> "inherited",
                 resource |-> "resource:owner", source |-> "Inline",
                 origin |-> 1]
ControlRow == [key |-> ControlKey, value |-> "control",
               resource |-> "resource:control", source |-> "Dedicated",
               origin |-> 1]
NoTag == [key |-> "none", value |-> "none", resource |-> "none",
          source |-> "none", origin |-> 0]
ForeignValues == {"inherited", "control"}
Sources == {"Inline", "Dedicated"}
Resources == {"resource:a", "resource:b"}
Values == {"blue", "green"}

Observation(coverage, configured, resource, source, value) ==
  [coverage |-> coverage, configured |-> configured,
   resource |-> resource, source |-> source, value |-> value]

RowFor(k, observation, attempt) ==
  [key |-> k, value |-> observation.value, resource |-> observation.resource,
   source |-> observation.source, origin |-> attempt]

UnverifiedRow(k, observation) ==
  [key |-> k, value |-> observation.value, resource |-> observation.resource,
   source |-> observation.source, origin |-> 0]

RowsFor(k, observation, attempt) ==
  IF observation.configured = "present"
  THEN <<InheritedRow, ControlRow, RowFor(k, observation, attempt)>>
  ELSE IF observation.coverage = "Partial"
          /\ observation.configured = "unverified"
       THEN <<InheritedRow, ControlRow, UnverifiedRow(k, observation)>>
       ELSE <<InheritedRow, ControlRow>>

ScanTags(k, rows) ==
  LET RECURSIVE Scan(_)
      Scan(i) ==
        IF i > Len(rows) THEN NoTag
        ELSE IF rows[i].key = k THEN rows[i]
        ELSE Scan(i + 1)
  IN Scan(1)

SelectedRow(k, observation, attempt) ==
  ScanTags(k, RowsFor(k, observation, attempt))

ClaimOf(row, cov, currentAttempt) ==
  IF cov = "Complete"
  THEN IF row = NoTag THEN "confirmed-absent" ELSE "fresh"
  ELSE IF cov = "Partial"
       THEN IF row = NoTag THEN "partial-miss" ELSE "unknown"
       ELSE IF row = NoTag THEN "unobserved" ELSE "retained"

OwnsProvenance(provenance, row, configuredKey, current) ==
  /\ provenance # NoTag
  /\ row # NoTag
  /\ provenance.key = configuredKey
  /\ row.key = configuredKey
  /\ provenance.key = row.key
  /\ provenance.resource = current.resource
  /\ row.resource = current.resource
  /\ provenance.value = current.value
  /\ row.value = current.value
  /\ provenance.source \in Sources

ProvenanceSource(row, configuredKey, current, history) ==
  IF current.coverage = "Complete" THEN row.source
  ELSE IF OwnsProvenance(history, row, configuredKey, current)
       THEN history.source ELSE "none"

ProvenanceResource(row, configuredKey, current, history) ==
  IF current.coverage = "Complete" THEN row.resource
  ELSE IF OwnsProvenance(history, row, configuredKey, current)
       THEN history.resource ELSE "none"

ProvenanceOrigin(row, configuredKey, current, history) ==
  IF current.coverage = "Complete" THEN row.origin
  ELSE IF OwnsProvenance(history, row, configuredKey, current)
       THEN history.origin ELSE 0

ObservationChoices ==
  {Observation("Complete", "present", "resource:a", "Inline", "blue"),
   Observation("Complete", "present", "resource:a", "Inline", "green"),
   Observation("Complete", "present", "resource:b", "Dedicated", "green"),
   Observation("Complete", "present", "resource:b", "Dedicated", "blue"),
   Observation("Complete", "present", "resource:a", "Dedicated", "blue"),
   Observation("Complete", "absent", "resource:b", "Dedicated", "blue"),
   Observation("Complete", "absent", "resource:b", "Dedicated", "green"),
   Observation("Partial", "present", "resource:b", "Dedicated", "green"),
   Observation("Partial", "present", "resource:a", "Dedicated", "blue"),
   Observation("Partial", "present", "resource:a", "Dedicated", "green"),
   Observation("Partial", "present", "resource:a", "Inline", "blue"),
   Observation("Partial", "present", "resource:a", "Inline", "green"),
   Observation("Partial", "unverified", "resource:a", "Dedicated", "blue"),
   Observation("Partial", "unverified", "resource:a", "Dedicated", "green"),
   Observation("Partial", "unverified", "resource:a", "Inline", "blue"),
   Observation("Partial", "unverified", "resource:a", "Inline", "green"),
   Observation("Failed", "present", "resource:b", "Inline", "green"),
   Observation("Failed", "present", "resource:b", "Dedicated", "blue"),
   Observation("Failed", "present", "resource:b", "Dedicated", "green"),
   Observation("Failed", "present", "resource:a", "Dedicated", "blue"),
   Observation("Failed", "present", "resource:a", "Dedicated", "green"),
   Observation("Unobserved", "present", "resource:a", "Dedicated", "blue"),
   Observation("Unobserved", "present", "resource:a", "Dedicated", "green"),
   Observation("Unobserved", "present", "resource:b", "Dedicated", "blue"),
   Observation("Complete", "absent", "resource:a", "Inline", "blue"),
   Observation("Partial", "absent", "resource:b", "Dedicated", "green"),
   Observation("Partial", "absent", "resource:a", "Inline", "blue"),
   Observation("Partial", "absent", "resource:a", "Inline", "green"),
   Observation("Failed", "absent", "resource:a", "Inline", "blue"),
   Observation("Failed", "absent", "resource:a", "Inline", "green"),
   Observation("Failed", "absent", "resource:a", "Dedicated", "blue"),
   Observation("Failed", "absent", "resource:a", "Dedicated", "green"),
   Observation("Failed", "absent", "resource:b", "Dedicated", "blue"),
   Observation("Failed", "absent", "resource:b", "Dedicated", "green"),
   Observation("Unobserved", "absent", "resource:b", "Dedicated", "green"),
   Observation("Unobserved", "absent", "resource:a", "Inline", "blue"),
   Observation("Unobserved", "absent", "resource:a", "Inline", "green")}

EvidenceValue(k) == IF ValidKey(k) THEN ValueOf(k) ELSE "blue"

NormalObservation(m, k, i) ==
  IF i \in {1, 4} \/ (m \in {"partial-hit", "retained", "unobserved", "provenance-foreign", "provenance-changed-value", "unverified-retained", "unverified-changed-value"} /\ i = 2)
  THEN Observation("Complete", "present", "resource:a", "Inline", EvidenceValue(k))
  ELSE Observation("Complete", "present", "resource:b", "Dedicated", EvidenceValue(k))

OtherValue(k) == IF ValueOf(k) = "blue" THEN "green" ELSE "blue"

ObservationAt(m, i, k) ==
  IF m = "all" /\ i = 1
  THEN Observation("Complete", "present", "resource:a", "Inline", EvidenceValue(k))
  ELSE IF m = "all" /\ i = 2
       THEN Observation("Partial", "present", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE IF m = "all" /\ i = 3
       THEN Observation("Failed", "present", "resource:b", "Dedicated", EvidenceValue(k))
  ELSE IF m = "all" /\ i = 4
       THEN Observation("Unobserved", "present", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE IF m = "provenance-changed-value" /\ i = 3
  THEN Observation("Failed", "present", "resource:a", "Dedicated", OtherValue(k))
  ELSE IF m = "unverified-retained" /\ i = 3
       THEN Observation("Partial", "unverified", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE IF m = "unverified-changed-value" /\ i = 3
       THEN Observation("Partial", "unverified", "resource:a", "Dedicated", OtherValue(k))
  ELSE IF m = "changed-value" /\ i = 2
       THEN Observation("Complete", "present", "resource:b", "Dedicated", OtherValue(k))
  ELSE IF m = "adverse" /\ i = 3
       THEN Observation("Failed", "absent", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE IF m = "partial-miss" /\ i = 1
       THEN Observation("Partial", "absent", "resource:a", "Inline", EvidenceValue(k))
  ELSE IF m = "partial-hit" /\ i = 3
       THEN Observation("Partial", "present", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE IF m = "partial-unverified" /\ i = 1
       THEN Observation("Partial", "unverified", "resource:a", "Inline", EvidenceValue(k))
  ELSE IF m = "retained" /\ i = 2
       THEN Observation("Complete", "present", "resource:a", "Inline", EvidenceValue(k))
  ELSE IF m = "provenance-foreign" /\ i = 2
       THEN Observation("Complete", "present", "resource:a", "Inline", EvidenceValue(k))
  ELSE IF m = "provenance-foreign" /\ i = 3
       THEN Observation("Failed", "present", "resource:b", "Dedicated", EvidenceValue(k))
  ELSE IF m = "retained" /\ i = 3
       THEN Observation("Failed", "present", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE IF m = "unobserved" /\ i = 3
       THEN Observation("Unobserved", "present", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE IF m = "absent" /\ i = 3
       THEN Observation("Complete", "absent", "resource:b", "Dedicated", EvidenceValue(k))
  ELSE IF m = "failure" /\ i = 3
       THEN Observation("Failed", "absent", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE IF m = "edge" /\ i = 3
       THEN Observation("Unobserved", "present", "resource:a", "Dedicated", EvidenceValue(k))
  ELSE NormalObservation(m, k, i)

Scenarios ==
  {"valid", "unknown", "name_exact",    "name_too_long", "name_too_long2", "missing", "missing_duplicate", "too_many", "duplicate0", "duplicate2",
   "duplicate3", "duplicate7", "duplicate8", "duplicate255",
   "invalid_rank8", "invalid_rank255"}

Entry(name, rank) == [strategy |-> name, priority |-> rank]

Ordered == [i \in 1..Len(FixedOrder) |-> Entry(FixedOrder[i], i - 1)]

Config(s) ==
  CASE s = "valid" -> Ordered
    [] s = "too_many" -> Append(Ordered, Entry("unknown", 0))
    [] s = "name_too_long" -> [Ordered EXCEPT ![2].strategy = OverLongName]
    [] s = "name_too_long2" -> [Ordered EXCEPT ![3].strategy = OverLongName2]
    [] s = "name_exact" -> [Ordered EXCEPT ![5].strategy = X128]
    [] s = "unknown" -> [Ordered EXCEPT ![6].strategy = "cost-center-owner"]
    [] s = "missing" ->
         <<Ordered[1], Ordered[2], Ordered[3], Ordered[4], Ordered[5],
           Ordered[7], Ordered[8]>>
    [] s = "missing_duplicate" ->
         <<Ordered[1], Entry("Directory", 2), Entry("Iac", 2), Ordered[4],
           Ordered[5], Ordered[7], Ordered[8]>>
    [] s = "duplicate0" -> [Ordered EXCEPT ![1].priority = 0, ![2].priority = 0]
    [] s = "duplicate2" -> [Ordered EXCEPT ![2].priority = 2, ![3].priority = 2]
    [] s = "duplicate3" -> [Ordered EXCEPT ![2].priority = 3, ![3].priority = 3]
    [] s = "duplicate7" -> [Ordered EXCEPT ![2].priority = 7, ![3].priority = 7]
    [] s = "duplicate8" -> [Ordered EXCEPT ![2].priority = 8, ![3].priority = 8]
    [] s = "duplicate255" ->
         [Ordered EXCEPT ![2].priority = 255, ![3].priority = 255]
    [] s = "invalid_rank8" -> [Ordered EXCEPT ![6].priority = 8]
    [] s = "invalid_rank255" -> [Ordered EXCEPT ![4].priority = 255]
    [] OTHER -> <<>>

Known(name) == name \in StrategyNames

Rank(name) ==
  CASE name = "ExplicitOverride" -> 0
    [] name = "Directory" -> 1
    [] name = "Iac" -> 2
    [] name = "Tags" -> 3
    [] name = "Stack" -> 4
    [] name = "Application" -> 5
    [] name = "DedicatedAccount" -> 6
    [] name = "OptInNaming" -> 7
    [] OTHER -> 8

\* The production loop tests the byte bound, then recognition, walking entries
\* in configured order; the first offending entry decides the error.
FirstNameError(s) ==
  LET RECURSIVE Scan(_)
      Scan(i) ==
        IF i > Len(Config(s)) THEN "none"
        ELSE IF TooLongName(Config(s)[i].strategy) THEN "StrategyNameTooLong"
        ELSE IF ~Known(Config(s)[i].strategy) THEN "UnknownStrategy"
        ELSE Scan(i + 1)
  IN Scan(1)

HasEarlierDup(rows, i) ==
  \E j \in 1..(i - 1) : rows[j].priority = rows[i].priority

\* first_duplicate reports the earliest earlier entry with an equal priority.
FirstEarlierDup(rows, i) ==
  CHOOSE j \in 1..(i - 1) :
    rows[j].priority = rows[i].priority
    /\ \A k \in 1..(j - 1) : rows[k].priority # rows[i].priority

\* Mirrors first_duplicate: the first entry, in configured order, whose
\* priority equals an earlier entry, paired with that earliest earlier entry.
Duplicate(rows) ==
  LET RECURSIVE Scan(_)
      Scan(i) ==
        IF i > Len(rows) THEN <<>>
        ELSE IF HasEarlierDup(rows, i)
          THEN <<rows[i].priority, rows[FirstEarlierDup(rows, i)].strategy,
                 rows[i].strategy>>
          ELSE Scan(i + 1)
  IN Scan(1)

HasDuplicate(s) == \E i \in 1..Len(Config(s)) : HasEarlierDup(Config(s), i)

\* entry_rank_admitted: the priority is a rank (<= 7) and equals fixed_rank.
HasInvalidOrder(s) ==
  \E i \in DOMAIN Config(s) :
    (Config(s)[i].priority > 7)
    \/ (Config(s)[i].priority # Rank(Config(s)[i].strategy))

Present(s, name) == \E i \in DOMAIN Config(s) : Config(s)[i].strategy = name

FirstMissing(s) ==
  IF \E i \in 1..Len(FixedOrder) : ~Present(s, FixedOrder[i])
  THEN FixedOrder[CHOOSE i \in 1..Len(FixedOrder) :
         ~Present(s, FixedOrder[i])
         /\ \A j \in 1..(i - 1) : Present(s, FixedOrder[j])]
  ELSE "none"

MissingError(name) ==
  CASE name = "ExplicitOverride" -> "MissingStrategy:ExplicitOverride"
    [] name = "Directory" -> "MissingStrategy:Directory"
    [] name = "Iac" -> "MissingStrategy:Iac"
    [] name = "Tags" -> "MissingStrategy:Tags"
    [] name = "Stack" -> "MissingStrategy:Stack"
    [] name = "Application" -> "MissingStrategy:Application"
    [] name = "DedicatedAccount" -> "MissingStrategy:DedicatedAccount"
    [] name = "OptInNaming" -> "MissingStrategy:OptInNaming"
    [] OTHER -> "MissingStrategy:none"

MissingErrorOf(s) == MissingError(FirstMissing(s))

ErrorNames ==
  {"InvalidTeamKey", "TooManyStrategies", "StrategyNameTooLong",
   "UnknownStrategy", "DuplicatePriority", "InvalidOrder"}
  \cup {MissingError(name) : name \in StrategyNames}
  \cup {"MissingStrategy:none"}

\* Structural diagnosis derived from the production decision order:
\* key, count, names, missing, duplicates, ranks.
Diagnose(s) ==
  IF Len(Config(s)) > 8 THEN "TooManyStrategies"
  ELSE IF FirstNameError(s) # "none" THEN FirstNameError(s)
  ELSE IF Len(Config(s)) < 8 THEN MissingErrorOf(s)
  ELSE IF HasDuplicate(s) THEN "DuplicatePriority"
  ELSE IF HasInvalidOrder(s) THEN "InvalidOrder"
  ELSE "none"

\* Independent oracle: literal expectations pinned by the production tests and
\* the Kani duplicate-boundary harness, written separately from Diagnose so the
\* two derivations must agree for every published result.
TableError(s) ==
  CASE s = "valid" -> "none"
    [] s = "too_many" -> "TooManyStrategies"
    [] s = "name_too_long" -> "StrategyNameTooLong"
    [] s = "name_too_long2" -> "StrategyNameTooLong"
    [] s = "name_exact" -> "UnknownStrategy"
    [] s = "unknown" -> "UnknownStrategy"
    [] s = "missing" -> "MissingStrategy:Application"
    [] s = "missing_duplicate" -> "MissingStrategy:Application"
    [] s = "duplicate0" -> "DuplicatePriority"
    [] s = "duplicate2" -> "DuplicatePriority"
    [] s = "duplicate3" -> "DuplicatePriority"
    [] s = "duplicate7" -> "DuplicatePriority"
    [] s = "duplicate8" -> "DuplicatePriority"
    [] s = "duplicate255" -> "DuplicatePriority"
    [] s = "invalid_rank8" -> "InvalidOrder"
    [] s = "invalid_rank255" -> "InvalidOrder"
    [] OTHER -> "none"

Collisions ==
  {<<>>,
   <<0, "ExplicitOverride", "Directory">>,
   <<2, "Directory", "Iac">>,
   <<3, "Directory", "Iac">>,
   <<7, "Directory", "Iac">>,
   <<8, "Directory", "Iac">>,
   <<255, "Directory", "Iac">>}

Phases == {"input", "count", "names", "missing", "duplicates", "ranks", "done"}
CoverageNames == {"Complete", "Partial", "Failed", "Unobserved"}
ClaimNames ==
  {"fresh", "retained", "confirmed-absent", "partial-miss", "unknown",
   "unobserved", "none"}
TagValues == Values \cup {"none"}
EvidenceKeys == Teams \cup {InheritedKey, ControlKey, "none"}
ProvenanceValues == Resources \cup {"none"}
OriginValues == 0..4
Outcomes == {"accepted", "rejected"}

\* The staged attempt and its prior retained claim are separate; only a published
\* result joins current-attempt provenance with the selected claim's provenance.
VARIABLES phase, attempt, target, key, observation, history, historyLog,
          obsLog, published, visible

vars == <<phase, attempt, target, key, observation, history, historyLog,
          obsLog, published, visible>>

NoneRecord ==
  [attempt |-> 0, key |-> InvalidKey, outcome |-> "rejected", error |-> "none",
   selected |-> "none", coverage |-> "none", tag |-> "none", claim |-> "none",
   precedence |-> <<>>, collision |-> <<>>,
   attemptResource |-> "none", attemptSource |-> "none",
   tagResource |-> "none", tagSource |-> "none", tagOrigin |-> 0,
   tagKey |-> "none"]

Last(s) == s[Len(s)]

TagSeen == SelectedRow(key, observation, attempt)

ClaimSeen == ClaimOf(TagSeen, observation.coverage, attempt)

ScenarioFor(m) ==
  CASE m = "happy" -> {"valid"}
    [] m = "failure" -> {"unknown"}
    [] m = "adverse" -> {"unknown"}
    [] m = "retained" -> {"valid"}
    [] m = "provenance-foreign" -> {"valid"}
    [] m = "provenance-changed-value" -> {"valid"}
    [] m = "unverified-retained" -> {"valid"}
    [] m = "unverified-changed-value" -> {"valid"}
    [] m = "unobserved" -> {"valid"}
    [] m = "partial-hit" -> {"valid"}
    [] m = "partial-unverified" -> {"valid"}
    [] m = "changed-value" -> {"valid"}
    [] m = "partial-miss" -> {"valid"}
    [] m = "absent" -> {"valid"}
    [] m = "edge" ->
         {"duplicate0", "duplicate2", "duplicate3", "duplicate7", "duplicate8",
          "duplicate255"}
    [] m = "boundary" ->
         {"invalid_rank8", "invalid_rank255", "name_exact", "name_too_long",
          "name_too_long2"}
    [] m = "over-long" -> {"valid"}
    [] OTHER -> Scenarios

ScenarioAt(i) ==
  IF Mode = "over-long"
  THEN IF i = 1 THEN "name_too_long"
       ELSE IF i = 2 THEN "name_too_long2"
       ELSE "valid"
  ELSE IF i = 3
        THEN IF Mode \in {"happy", "retained", "provenance-foreign", "provenance-changed-value",
                           "unverified-retained", "unverified-changed-value", "unobserved",
                           "partial-hit", "partial-unverified", "partial-miss",
                           "changed-value", "absent"}
            THEN "valid"
            ELSE target
       ELSE "valid"

scenario == ScenarioAt(attempt)

KeyChoices(m) == IF m = "all" THEN KeyValues ELSE Teams

Init ==
  /\ phase = "input"
  /\ attempt = 1
  /\ target \in ScenarioFor(Mode)
  /\ key \in KeyChoices(Mode)
  /\ observation = ObservationAt(Mode, attempt, key)
  /\ history = NoTag
  /\ historyLog = <<>>
  /\ obsLog = <<>>
  /\ published = <<>>
  /\ visible = NoneRecord

Advance(next) ==
  /\ phase' = next
  /\ UNCHANGED <<attempt, target, key, observation, history,
                  historyLog, obsLog, published, visible>>

PublishReject(err, detail) ==
  LET rec ==
        [attempt |-> attempt, key |-> key, outcome |-> "rejected",
         error |-> err, selected |-> "none", coverage |-> "none",
         tag |-> "none", claim |-> "none", precedence |-> <<>>,
         collision |-> detail,
         attemptResource |-> observation.resource,
         attemptSource |-> observation.source,
         tagResource |-> "none", tagSource |-> "none", tagOrigin |-> 0,
         tagKey |-> "none"]
  IN /\ phase' = "done"
     /\ obsLog' = Append(obsLog, observation)
     /\ historyLog' = Append(historyLog, history)
     /\ published' = Append(published, rec)
     /\ visible' = rec
     /\ UNCHANGED <<attempt, target, key, observation, history>>

PublishAccept ==
  LET rec ==
         [attempt |-> attempt, key |-> key, outcome |-> "accepted",
         error |-> "none",
         selected |-> TagSeen.value,
         coverage |-> observation.coverage,
         tag |-> TagSeen.value,
         claim |-> ClaimSeen, precedence |-> FixedOrder, collision |-> <<>>,
         attemptResource |-> observation.resource,
         attemptSource |-> observation.source,
         tagResource |-> ProvenanceResource(TagSeen, key, observation, history),
         tagSource |-> ProvenanceSource(TagSeen, key, observation, history),
         tagOrigin |-> ProvenanceOrigin(TagSeen, key, observation, history),
         tagKey |-> TagSeen.key]
  IN /\ phase' = "done"
     /\ obsLog' = Append(obsLog, observation)
     /\ historyLog' = Append(historyLog, history)
     /\ IF observation.coverage = "Complete"
           THEN history' = TagSeen
           ELSE history' = history
     /\ published' = Append(published, rec)
     /\ visible' = rec
     /\ UNCHANGED <<attempt, target, key, observation>>

CheckKey ==
  /\ phase = "input"
  /\ IF ValidKey(key)
     THEN Advance("count")
     ELSE PublishReject("InvalidTeamKey", <<>>)

CheckCount ==
  /\ phase = "count"
  /\ IF Len(Config(scenario)) > 8
     THEN PublishReject("TooManyStrategies", <<>>)
     ELSE Advance("names")

CheckNames ==
  /\ phase = "names"
  /\ LET err == FirstNameError(scenario)
     IN IF err = "none" THEN Advance("missing") ELSE PublishReject(err, <<>>)

CheckMissing ==
  /\ phase = "missing"
  /\ IF Len(Config(scenario)) < 8
     THEN PublishReject(MissingErrorOf(scenario), <<>>)
     ELSE Advance("duplicates")

CheckDuplicates ==
  /\ phase = "duplicates"
  /\ IF HasDuplicate(scenario)
     THEN PublishReject("DuplicatePriority", Duplicate(Config(scenario)))
     ELSE Advance("ranks")

CheckRanks ==
  /\ phase = "ranks"
  /\ IF HasInvalidOrder(scenario)
     THEN PublishReject("InvalidOrder", <<>>)
     ELSE PublishAccept

Replay ==
  /\ phase = "done"
  /\ attempt < 4
  /\ phase' = "input"
  /\ attempt' = attempt + 1
  /\ observation' = ObservationAt(Mode, attempt + 1, key)
  /\ UNCHANGED <<target, key, history, historyLog, obsLog, published, visible>>

Finished == phase = "done" /\ attempt = 4

Step == CheckKey \/ CheckCount \/ CheckNames \/ CheckMissing
        \/ CheckDuplicates \/ CheckRanks \/ Replay

Next == Step \/ (Finished /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars /\ WF_vars(Step)

EvidenceRows ==
  {NoTag, InheritedRow, ControlRow}
  \cup {RowFor(k, o, a) : k \in Teams, o \in ObservationChoices, a \in 1..4}
  \cup {UnverifiedRow(k, o) : k \in Teams, o \in ObservationChoices}

TagRow(r) ==
  IF r.tag = "none"
  THEN NoTag
  ELSE [key |-> r.tagKey, value |-> r.tag, resource |-> r.tagResource,
        source |-> r.tagSource, origin |-> r.tagOrigin]

TypedRecord(r) ==
  /\ r.attempt \in 1..4
  /\ r.key \in KeyValues
  /\ r.outcome \in Outcomes
  /\ r.error \in ErrorNames \cup {"none"}
  /\ r.selected \in TagValues \cup {"none"}
  /\ r.coverage \in CoverageNames \cup {"none"}
  /\ r.tag \in TagValues \cup {"none"}
  /\ r.claim \in ClaimNames
  /\ r.precedence \in {<<>>, FixedOrder}
  /\ r.collision \in Collisions
  /\ r.attemptResource \in Resources \cup {"none"}
  /\ r.attemptSource \in Sources \cup {"none"}
  /\ r.tagResource \in ProvenanceValues
  /\ r.tagSource \in Sources \cup {"none"}
  /\ r.tagOrigin \in OriginValues
  /\ r.tagKey \in EvidenceKeys

TypeOK ==
  /\ phase \in Phases
  /\ attempt \in 1..4
  /\ target \in Scenarios
  /\ key \in KeyValues
  /\ observation \in ObservationChoices
  /\ observation = ObservationAt(Mode, attempt, key)
  /\ history \in EvidenceRows
  /\ Len(historyLog) <= 4
  /\ Len(obsLog) <= 4
  /\ Len(published) <= 4
  /\ \A i \in DOMAIN historyLog : historyLog[i] \in EvidenceRows
  /\ \A i \in DOMAIN obsLog : obsLog[i] \in ObservationChoices
  /\ \A i \in DOMAIN published : TypedRecord(published[i])
  /\ (visible = NoneRecord)
     \/ (\E i \in DOMAIN published : visible = published[i])

\* One archived observation per published record, and the ledger trails the
\* attempt in flight, so nothing is published for an attempt still validating.
LedgerGrounded ==
  /\ Len(obsLog) = Len(published)
  /\ Len(published) = (IF phase = "done" THEN attempt ELSE attempt - 1)

PublishedIndexed ==
  \A i \in DOMAIN published : published[i].attempt = i

\* Done implies a terminal publication for this exact attempt, with the visible
\* surface replaced by it: no pending, cleared, or half-built result survives a
\* validation branch.
DoneTerminal ==
  IF phase = "done"
  THEN /\ Len(published) = attempt
       /\ Len(obsLog) = attempt
       /\ Last(published).attempt = attempt
       /\ Last(published).outcome \in Outcomes
       /\ Last(published).error \in ErrorNames \cup {"none"}
       /\ visible = Last(published)
  ELSE TRUE

OutcomeTotal ==
  \A i \in DOMAIN published :
    /\ (published[i].outcome = "accepted") <=> (published[i].error = "none")
    /\ (published[i].outcome = "rejected") <=> (published[i].error # "none")

\* Unknown strategy is terminal for every attempt that reaches it, including a
\* non-purposed attempt, and it carries no observation-derived evidence.
UnknownAlwaysTerminal ==
  \A i \in DOMAIN published :
    (ValidKey(key) /\ ScenarioAt(i) = "unknown") =>
      ( /\ published[i].outcome = "rejected"
        /\ published[i].error = "UnknownStrategy"
        /\ published[i].claim = "none"
        /\ published[i].selected = "none"
        /\ published[i].tag = "none"
        /\ published[i].coverage = "none"
        /\ published[i].precedence = <<>> )

\* Each published record is explained by the observation archived for that same
\* attempt: a later observation can never be read back as an earlier result,
\* and an earlier one can never be reused for a later attempt.
RecordUsesOwnObservation ==
  /\ \A i \in DOMAIN published :
       (published[i].outcome = "accepted") =>
         LET row == SelectedRow(published[i].key, obsLog[i], i)
                claim == ClaimOf(row, obsLog[i].coverage, i)
         IN /\ published[i].coverage = obsLog[i].coverage
            /\ published[i].claim = claim
            /\ published[i].selected = row.value
            /\ published[i].tag = row.value
            /\ published[i].tagResource = ProvenanceResource(row, published[i].key, obsLog[i], historyLog[i])
            /\ published[i].tagSource = ProvenanceSource(row, published[i].key, obsLog[i], historyLog[i])
            /\ published[i].tagOrigin = ProvenanceOrigin(row, published[i].key, obsLog[i], historyLog[i])
            /\ published[i].tagKey = row.key

AttemptProvenanceGrounded ==
  \A i \in DOMAIN published :
    /\ published[i].attemptResource = obsLog[i].resource
    /\ published[i].attemptSource = obsLog[i].source

ProvenanceOwnership ==
  \A i \in DOMAIN published :
    /\ published[i].tagSource =
         (IF published[i].outcome = "accepted"
          THEN ProvenanceSource(
                      SelectedRow(published[i].key, obsLog[i], i),
                      published[i].key, obsLog[i], historyLog[i])
          ELSE "none")
    /\ (published[i].tag = "none" =>
         /\ published[i].tagKey = "none"
         /\ published[i].tagResource = "none"
         /\ published[i].tagSource = "none"
         /\ published[i].tagOrigin = 0
         /\ published[i].selected = "none")
    /\ (published[i].tag # "none" =>
         /\ published[i].tagKey = published[i].key
         /\ published[i].tagOrigin \in 0..i
         /\ IF published[i].tagOrigin = 0
            THEN /\ published[i].claim \in {"retained", "unknown"}
                 /\ published[i].coverage \in {"Partial", "Failed", "Unobserved"}
                 /\ published[i].tagResource = "none"
                 /\ published[i].tagSource = "none"
                 /\ published[i].tag = obsLog[i].value
            ELSE IF published[i].tagOrigin = i
            THEN /\ published[i].claim = "fresh"
                 /\ published[i].coverage = "Complete"
                 /\ published[i].tagResource = obsLog[i].resource
                 /\ published[i].tag = obsLog[i].value
                 /\ published[i].tagSource = obsLog[i].source
            ELSE /\ published[i].claim \in {"retained", "unknown"}
                 /\ published[i].coverage \in {"Partial", "Failed", "Unobserved"}
                 /\ published[i].tagOrigin < i
                 /\ \E j \in DOMAIN published :
                      /\ j = published[i].tagOrigin
                      /\ j < i
                      /\ published[j].claim = "fresh"
                      /\ published[j].tagOrigin = j
                      /\ published[j].tagKey = published[i].tagKey
                      /\ published[j].tag = published[i].tag
                      /\ published[j].tagResource = obsLog[i].resource
                      /\ published[i].tagResource = obsLog[i].resource
                      /\ published[j].tagSource = published[i].tagSource)
    /\ (published[i].tagSource # "none" =>
         /\ published[i].tagKey = published[i].key
         /\ published[i].tagResource = obsLog[i].resource
         /\ published[i].tag # "none"
         /\ published[i].tagOrigin \in 1..i)

HistoryGrounded ==
  /\ \A i \in DOMAIN published :
       historyLog[i] =
         (IF i = 1 THEN NoTag
          ELSE IF published[i - 1].outcome = "accepted"
                  /\ published[i - 1].coverage = "Complete"
               THEN TagRow(published[i - 1])
               ELSE historyLog[i - 1])
  /\ history =
       (IF Len(published) = 0 THEN NoTag
        ELSE IF Last(published).outcome = "accepted"
                /\ Last(published).coverage = "Complete"
             THEN TagRow(Last(published))
             ELSE historyLog[Len(published)])

\* Immutable visible publication: the caller-visible value is an append-only
\* published record and always the newest one, never the staged observation.
VisibleIsLatest ==
  IF Len(published) = 0
  THEN visible = NoneRecord
  ELSE visible = Last(published)

\* The visible value derives from an archived observation of a published
\* attempt, never from the staged observation of the attempt in flight.
VisibleFromArchivedObservation ==
  (visible = NoneRecord)
  \/ (\E i \in DOMAIN published :
        /\ visible = published[i]
        /\ published[i].attemptResource = obsLog[i].resource
        /\ published[i].attemptSource = obsLog[i].source
        /\ (published[i].outcome = "accepted" =>
             LET row == SelectedRow(published[i].key, obsLog[i], i)
                 claim == ClaimOf(row, obsLog[i].coverage, i)
             IN /\ published[i].coverage = obsLog[i].coverage
                /\ published[i].claim = claim
                /\ published[i].tag = row.value
                /\ published[i].selected = row.value
                /\ published[i].tagKey = row.key
                /\ published[i].tagResource = ProvenanceResource(row, published[i].key, obsLog[i], historyLog[i])
                /\ published[i].tagSource = ProvenanceSource(row, published[i].key, obsLog[i], historyLog[i])
                /\ published[i].tagOrigin = ProvenanceOrigin(row, published[i].key, obsLog[i], historyLog[i])))

ExpectedError(i) ==
  IF ValidKey(key) THEN Diagnose(ScenarioAt(i)) ELSE "InvalidTeamKey"

TableExpectedError(i) ==
  IF ValidKey(key) THEN TableError(ScenarioAt(i)) ELSE "InvalidTeamKey"

\* Structural diagnosis and key-first ordering: key validation precedes every
\* policy check on every attempt.
ValidationOrder ==
  \A i \in DOMAIN published : published[i].error = ExpectedError(i)

\* The independent expectation table agrees with the structural derivation for
\* every published result.
DiagnosticTable ==
  \A i \in DOMAIN published : published[i].error = TableExpectedError(i)

GroundedOutcome ==
  \A i \in DOMAIN published :
    (published[i].outcome = "accepted") =>
      ( /\ published[i].error = "none"
        /\ published[i].precedence = FixedOrder
        /\ published[i].collision = <<>>
        /\ published[i].claim # "none"
        /\ published[i].selected = published[i].tag
        /\ (published[i].claim \in {"fresh", "retained"} =>
             (published[i].tagKey = published[i].key
              /\ published[i].tag \in Values
              /\ published[i].selected = published[i].tag))
        /\ (published[i].claim = "unknown" =>
             (published[i].tag = published[i].selected
              /\ (published[i].tag = "none" => published[i].tagKey = "none")
              /\ (published[i].tag # "none" =>
                   /\ published[i].coverage = "Partial"
                   /\ published[i].tagKey = published[i].key)))
        /\ (published[i].claim \in
              {"confirmed-absent", "partial-miss", "unobserved"} =>
             (published[i].tag = "none" /\ published[i].selected = "none")))

\* The configured team key is honored at the consuming boundary: an accepted
\* result is keyed on the configured key, carries the configured key's value
\* exactly when evidence was present, and reports a real absence as no value
\* rather than another key's value.
ConfiguredKeyHonored ==
  \A i \in DOMAIN published :
    (published[i].outcome = "accepted") =>
      ( /\ published[i].key = key
        /\ published[i].precedence = FixedOrder
        /\ published[i].claim # "none"
        /\ published[i].tag \in TagValues
        /\ published[i].selected \in TagValues
        /\ (published[i].tag = "none" =>
             (published[i].claim \in
                {"confirmed-absent", "partial-miss", "unknown", "unobserved"}))
        /\ (published[i].claim \in {"confirmed-absent", "partial-miss", "unobserved"} =>
             published[i].tag = "none")
        /\ (published[i].tag = "none" => published[i].tagKey = "none")
        /\ (published[i].tag # "none" => published[i].tagKey = key) )

\* Neither the conflicting inherited claim nor the unrelated claim that precede
\* the configured key in tag order can be published as the accepted result.
ForeignKeyNeverSelected ==
  \A i \in DOMAIN published :
    (published[i].outcome = "accepted") =>
      ( /\ published[i].tag \notin ForeignValues
        /\ published[i].selected \notin ForeignValues
        /\ (published[i].tag # "none") =>
             (published[i].tagKey = published[i].key
              /\ published[i].tag \in Values)
        /\ (published[i].selected # "none") =>
             (published[i].selected = published[i].tag) )

\* A rejected attempt publishes no partial evidence and exactly the collision
\* pair production reports for that fixture.
NoStalePolicy ==
  \A i \in DOMAIN published :
    (published[i].outcome = "rejected") =>
      ( /\ published[i].error # "none"
        /\ published[i].selected = "none"
        /\ published[i].tag = "none"
        /\ published[i].tagKey = "none"
        /\ published[i].claim = "none"
        /\ published[i].coverage = "none"
        /\ published[i].precedence = <<>>
        /\ published[i].collision =
              (IF published[i].error = "DuplicatePriority"
               THEN Duplicate(Config(ScenarioAt(i)))
               ELSE <<>>) )

FixedPrecedence ==
  \A i \in DOMAIN published :
    (published[i].outcome = "accepted") =>
      (published[i].precedence = FixedOrder)

\* Independent characterization of the policy order from the rank function
\* alone: an accepted precedence lists the eight strategies in ranks 0..7.
PrecedenceIsPolicyOrder ==
  \A i \in DOMAIN published :
    (published[i].outcome = "accepted") =>
      ( /\ Len(published[i].precedence) = 8
        /\ \A k \in 1..8 : Rank(published[i].precedence[k]) = k - 1 )

\* Freshness is grounded in the coverage that carried it, and a claim is never
\* reported for a rejected attempt.
FreshnessGrounded ==
  /\ \A i \in DOMAIN published :
       (published[i].claim = "fresh") =>
         ( /\ published[i].coverage = "Complete"
           /\ published[i].tag # "none"
           /\ published[i].tagKey = published[i].key
           /\ published[i].tagOrigin = i
           /\ published[i].selected = published[i].tag )
  /\ \A i \in DOMAIN published :
       (published[i].claim = "retained") =>
         ( /\ published[i].coverage \in {"Partial", "Failed", "Unobserved"}
           /\ published[i].tag # "none"
           /\ published[i].tagKey = published[i].key
           /\ published[i].tagOrigin < i
           /\ published[i].selected = published[i].tag )
  /\ \A i \in DOMAIN published :
       (published[i].claim = "unknown") =>
         ( /\ published[i].coverage = "Partial"
           /\ published[i].tag # "none"
           /\ published[i].tagKey = published[i].key
           /\ published[i].tagOrigin \in 0..i
           /\ IF published[i].tagOrigin = 0
              THEN /\ published[i].tagResource = "none"
                   /\ published[i].tagSource = "none"
              ELSE /\ published[i].tagResource \in Resources \cup {"none"}
           /\ published[i].selected = published[i].tag )
  /\ \A i \in DOMAIN published :
       (published[i].claim = "confirmed-absent") =>
         ( /\ published[i].coverage = "Complete"
           /\ published[i].tag = "none"
           /\ published[i].selected = "none" )
  /\ \A i \in DOMAIN published :
       (published[i].claim = "partial-miss") =>
         ( /\ published[i].coverage = "Partial"
           /\ published[i].tag = "none"
           /\ published[i].selected = "none" )
  /\ \A i \in DOMAIN published :
       (published[i].claim = "unobserved") =>
         ( /\ published[i].coverage \in {"Failed", "Unobserved"}
           /\ published[i].tag = "none"
           /\ published[i].selected = "none" )
  /\ \A i \in DOMAIN published :
       (published[i].claim = "none") => (published[i].outcome = "rejected")

UnverifiedNeverPublished ==
  \A i \in DOMAIN published :
    (obsLog[i].configured = "unverified" /\ published[i].outcome = "accepted") =>
      ( /\ published[i].coverage = "Partial"
        /\ published[i].claim = "unknown"
        /\ published[i].tag # "none"
        /\ published[i].selected = published[i].tag
        /\ published[i].tagKey = published[i].key
        /\ published[i].tagOrigin \in 0..i
        /\ IF published[i].tagOrigin = 0
           THEN /\ published[i].tagResource = "none"
                /\ published[i].tagSource = "none"
           ELSE /\ published[i].tagOrigin < i
                /\ published[i].tagResource = obsLog[i].resource
                /\ published[i].tagSource \in Sources )

StaleTagNeverFresh ==
  \A i \in DOMAIN published :
    /\ (published[i].claim = "retained") =>
         ( /\ published[i].tagOrigin < i
           /\ published[i].tagSource \in Sources \cup {"none"}
           /\ published[i].tagResource \in Resources \cup {"none"} )
    /\ (obsLog[i].coverage \in {"Failed", "Unobserved"}) =>
         (published[i].claim \in {"retained", "unobserved", "none"})

\* Partial, failed, or unobserved evidence is not a negative: only a complete
\* observation may report the configured claim as absent.
IncompleteNeverNegative ==
  \A i \in DOMAIN published :
    (published[i].coverage \in {"Partial", "Failed", "Unobserved"}) =>
      (published[i].claim # "confirmed-absent")

UnknownIsNotNegative ==
  \A i \in DOMAIN published :
    (published[i].claim = "unknown") =>
      ( /\ published[i].coverage = "Partial"
        /\ IF published[i].tag = "none"
           THEN /\ published[i].selected = "none"
                /\ published[i].tagKey = "none"
                /\ published[i].tagOrigin = 0
                /\ published[i].tagResource = "none"
                /\ published[i].tagSource = "none"
           ELSE /\ published[i].selected = published[i].tag
                /\ published[i].tagKey = published[i].key
                /\ published[i].tagOrigin \in 0..i
                /\ IF published[i].tagOrigin = 0
                   THEN /\ published[i].tagResource = "none"
                        /\ published[i].tagSource = "none"
                   ELSE /\ published[i].tagResource \in Resources \cup {"none"} )

DuplicateDiagnosed ==
  \A i \in DOMAIN published :
    ((ScenarioAt(i) \in {"duplicate0", "duplicate2", "duplicate3",
                        "duplicate7", "duplicate8", "duplicate255"})
     /\ ValidKey(key)) =>
      ( /\ published[i].outcome = "rejected"
        /\ published[i].error = "DuplicatePriority"
        /\ published[i].collision = Duplicate(Config(ScenarioAt(i))) )

\* Missing-strategy diagnosis is taken in policy order and outranks the
\* duplicate defect that is present in the same fixture.
MissingNamesFirstAbsent ==
  /\ ~Present("missing", "Application")
  /\ Present("missing", "DedicatedAccount")
  /\ ~Present("missing_duplicate", "Application")
  /\ Present("missing_duplicate", "Iac")
  /\ \A i \in DOMAIN published :
       ((ScenarioAt(i) \in {"missing", "missing_duplicate"})
        /\ ValidKey(key)) =>
         (published[i].error = "MissingStrategy:Application")

\* Rejection is not sticky: the fourth attempt through the same boundary is
\* accepted, so a caller is left with neither a stale success nor a latched
\* rejection.
RecoversAfterRejection ==
  IF ValidKey(key) /\ phase = "done" /\ attempt = 4
  THEN published[4].outcome = "accepted"
  ELSE TRUE

Accepted(i) == (i \in DOMAIN published) /\ (published[i].outcome = "accepted")

RejectedAt(i, err) ==
  (i \in DOMAIN published) /\ (published[i].outcome = "rejected")
  /\ (published[i].error = err)

\* Repeated accepted evaluation with fresh evidence carries the configured
\* key's value and the full policy order.
RepeatedAccepted(i) ==
  /\ Accepted(i)
  /\ published[i].key = key
  /\ published[i].tagKey = key
  /\ published[i].claim = "fresh"
  /\ published[i].tag \in Values
  /\ published[i].selected = published[i].tag
  /\ published[i].tagOrigin = i
  /\ published[i].tagSource = obsLog[i].source
  /\ published[i].tagResource = obsLog[i].resource
  /\ published[i].precedence = FixedOrder
  /\ published[i].collision = <<>>
  /\ published[i].tag = ValueOf(key)

\* Witness guard: every Reached predicate below indexes published[1..4], so the
\* guard must be the first conjunct, and it pins the attempt count so a witness
\* cannot be satisfied by a different attempt than the one it names.
Witness == phase = "done" /\ attempt = 4 /\ Len(published) = 4

NoEvidence(rec) ==
  /\ rec.claim = "none"
  /\ rec.selected = "none"
  /\ rec.tag = "none"
  /\ rec.tagKey = "none"
  /\ rec.tagOrigin = 0
  /\ rec.tagResource = "none"
  /\ rec.tagSource = "none"
  /\ rec.coverage = "none"
  /\ rec.precedence = <<>>

ReachedHappy ==
  /\ Witness
  /\ target = "valid"
  /\ \A i \in 1..4 : RepeatedAccepted(i)
  /\ published[1].tag = published[2].tag
  /\ published[1].tagSource # published[2].tagSource
  /\ published[1].tagResource # published[2].tagResource

\* Unknown strategy rejected immediately after a valid case, with no stale
\* successful result left published, and recovery on the next attempt.
ReachedFailure ==
  /\ Witness
  /\ target = "unknown"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ RejectedAt(3, "UnknownStrategy")
  /\ NoEvidence(published[3])
  /\ RepeatedAccepted(4)

ReachedAdverseAfterSuccess ==
  /\ Witness
  /\ Mode = "adverse"
  /\ target = "unknown"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ RejectedAt(3, "UnknownStrategy")
  /\ obsLog[3].coverage = "Failed"
  /\ published[3].attemptSource = obsLog[3].source
  /\ published[3].attemptResource = obsLog[3].resource
  /\ NoEvidence(published[3])
  /\ RepeatedAccepted(4)

\* Ordered evidence survives adjacent valid attempts: the exact collision pair
\* is reported for the accepted rank, then a fresh valid result follows.
DuplicateWitness(rank, s) ==
  /\ Witness
  /\ target = s
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ RejectedAt(3, "DuplicatePriority")
  /\ published[3].collision = <<rank, "Directory", "Iac">>
  /\ NoEvidence(published[3])
  /\ RepeatedAccepted(4)

ReachedLowerDuplicate ==
  /\ Witness
  /\ target = "duplicate0"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ RejectedAt(3, "DuplicatePriority")
  /\ published[3].collision = <<0, "ExplicitOverride", "Directory">>
  /\ NoEvidence(published[3])
  /\ RepeatedAccepted(4)

ReachedAdjacent == DuplicateWitness(2, "duplicate2")
ReachedDuplicate3 == DuplicateWitness(3, "duplicate3")
ReachedTopRank == DuplicateWitness(7, "duplicate7")
ReachedEdge ==
  /\ DuplicateWitness(8, "duplicate8")
  /\ published[1].tagSource # published[2].tagSource
  /\ published[1].tagResource # published[2].tagResource
  /\ published[3].attemptSource = obsLog[3].source
  /\ published[3].attemptResource = obsLog[3].resource
ReachedMaxRank == DuplicateWitness(255, "duplicate255")

ReachedInvalidRank8 ==
  /\ Witness
  /\ target = "invalid_rank8"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ RejectedAt(3, "InvalidOrder")
  /\ NoEvidence(published[3])
  /\ RepeatedAccepted(4)

ReachedInvalidRank255 ==
  /\ Witness
  /\ target = "invalid_rank255"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ RejectedAt(3, "InvalidOrder")
  /\ NoEvidence(published[3])
  /\ RepeatedAccepted(4)

\* 128 bytes is admitted by the bound and then rejected as unrecognized.
ReachedNameExact ==
  /\ Witness
  /\ target = "name_exact"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ RejectedAt(3, "UnknownStrategy")
  /\ NoEvidence(published[3])
  /\ RepeatedAccepted(4)

\* 129 bytes is rejected by the bound before recognition is attempted. The
\* witness names both distinct over-long payloads so the outcome is pinned to
\* the bound class rather than to one literal.
ReachedNameTooLong ==
  /\ Witness
  /\ target \in {"name_too_long", "name_too_long2"}
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ RejectedAt(3, "StrategyNameTooLong")
  /\ NoEvidence(published[3])
  /\ RepeatedAccepted(4)

\* The two over-long fixtures differ only in payload, and both are diagnosed the
\* same way, so the rejection cannot come from recognizing one spelling.
BothOverLongRejected ==
  /\ Mode = "over-long"
  /\ Witness
  /\ ScenarioAt(1) = "name_too_long"
  /\ ScenarioAt(2) = "name_too_long2"
  /\ RejectedAt(1, "StrategyNameTooLong")
  /\ NoEvidence(published[1])
  /\ RejectedAt(2, "StrategyNameTooLong")
  /\ NoEvidence(published[2])
  /\ RepeatedAccepted(3)
  /\ RepeatedAccepted(4)

\* A retained match under Failed coverage is published as retained, never as
\* fresh evidence, and never as a negative.
ReachedRetained ==
  /\ Witness
  /\ Mode = "retained"
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ Accepted(3)
  /\ published[3].coverage = "Failed"
  /\ published[3].claim = "retained"
  /\ published[3].tag = published[2].tag
  /\ published[3].selected = published[2].selected
  /\ published[3].tagOrigin = 2
  /\ published[3].tagSource = published[2].tagSource
  /\ published[3].tagResource = published[2].tagResource
  /\ published[3].tagKey = published[2].tagKey
  /\ published[3].attemptSource # published[3].tagSource
  /\ published[3].attemptResource = published[3].tagResource
  /\ RepeatedAccepted(4)

ReachedForeignProvenance ==
  /\ Witness
  /\ Mode = "provenance-foreign"
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ Accepted(3)
  /\ published[3].coverage = "Failed"
  /\ published[3].claim = "retained"
  /\ published[3].tag = published[2].tag
  /\ published[3].selected = published[2].selected
  /\ published[3].tagOrigin = 0
  /\ published[3].tagKey = published[2].tagKey
  /\ published[3].tagResource = "none"
  /\ published[3].tagSource = "none"
  /\ published[3].attemptResource = obsLog[3].resource
  /\ published[3].attemptResource # published[2].tagResource
  /\ published[3].tag = obsLog[3].value
  /\ RepeatedAccepted(4)

\* A partial observation without the configured row is a miss, not a negative
\* and not a completion.
RepeatedAcceptedFrom(i, first) ==
  /\ Accepted(i)
  /\ published[i].key = key
  /\ published[i].tagKey = key
  /\ published[i].claim = "fresh"
  /\ published[i].tag \in Values
  /\ published[i].selected = published[i].tag
  /\ published[i].tagOrigin = i
  /\ published[i].precedence = FixedOrder
  /\ published[i].collision = <<>>
  /\ published[i].tag = published[first].tag

ReachedPartialMiss ==
  /\ Witness
  /\ target = "valid"
  /\ Accepted(1)
  /\ published[1].coverage = "Partial"
  /\ published[1].claim = "partial-miss"
  /\ published[1].tag = "none"
  /\ published[1].selected = "none"
  /\ \A i \in 2..4 : RepeatedAcceptedFrom(i, 2)

ReachedPartialUnverified ==
  /\ Witness
  /\ Mode = "partial-unverified"
  /\ target = "valid"
  /\ Accepted(1)
  /\ published[1].coverage = "Partial"
  /\ published[1].claim = "unknown"
  /\ published[1].tag = obsLog[1].value
  /\ published[1].selected = obsLog[1].value
  /\ published[1].tagKey = key
  /\ published[1].tagOrigin = 0
  /\ published[1].tagResource = "none"
  /\ published[1].tagSource = "none"
  /\ obsLog[1].configured = "unverified"
  /\ obsLog[1].value = EvidenceValue(key)
  /\ published[1].precedence = FixedOrder
  /\ \A i \in 2..4 : RepeatedAccepted(i)

ReachedPartialHit ==
  /\ Witness
  /\ Mode = "partial-hit"
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ Accepted(3)
  /\ published[3].coverage = "Partial"
  /\ published[3].claim = "unknown"
  /\ published[3].tag = obsLog[3].value
  /\ published[3].selected = obsLog[3].value
  /\ published[3].tagOrigin = 2
  /\ published[3].tagSource = published[2].tagSource
  /\ published[3].tagResource = obsLog[3].resource
  /\ published[3].tagKey = key
  /\ published[3].attemptSource # published[3].tagSource
  /\ published[3].attemptResource = obsLog[3].resource
  /\ RepeatedAccepted(4)

ReachedUnobserved ==
  /\ Witness
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ Accepted(3)
  /\ published[3].coverage = "Unobserved"
  /\ published[3].claim = "retained"
  /\ published[3].tag = published[2].tag
  /\ published[3].selected = published[2].selected
  /\ published[3].tagOrigin = 2
  /\ published[3].tagSource = published[2].tagSource
  /\ published[3].tagResource = published[2].tagResource
  /\ published[3].tag = obsLog[3].value
  /\ published[3].tagKey = key
  /\ published[3].attemptResource = obsLog[3].resource
  /\ published[3].attemptResource = published[2].tagResource
  /\ published[3].attemptSource # published[3].tagSource
  /\ RepeatedAccepted(4)

ReachedProvenanceChangedValue ==
  /\ Witness
  /\ Mode = "provenance-changed-value"
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ Accepted(3)
  /\ published[3].coverage = "Failed"
  /\ published[3].claim = "retained"
  /\ published[3].tag = obsLog[3].value
  /\ published[3].tag # published[2].tag
  /\ published[3].tagOrigin = 0
  /\ published[3].tagResource = "none"
  /\ published[3].tagSource = "none"
  /\ RepeatedAccepted(4)

ReachedUnverifiedRetained ==
  /\ Witness
  /\ Mode = "unverified-retained"
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ Accepted(3)
  /\ published[3].coverage = "Partial"
  /\ published[3].claim = "unknown"
  /\ published[3].tag = published[2].tag
  /\ published[3].tagOrigin = 2
  /\ published[3].tagSource = published[2].tagSource
  /\ published[3].tagResource = published[2].tagResource
  /\ RepeatedAccepted(4)

ReachedUnverifiedChangedValue ==
  /\ Witness
  /\ Mode = "unverified-changed-value"
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ Accepted(3)
  /\ published[3].coverage = "Partial"
  /\ published[3].claim = "unknown"
  /\ published[3].tag = obsLog[3].value
  /\ published[3].tag # published[2].tag
  /\ published[3].tagOrigin = 0
  /\ published[3].tagSource = "none"
  /\ published[3].tagResource = "none"
  /\ RepeatedAccepted(4)
ReachedChangedValue ==
  /\ Witness
  /\ Mode = "changed-value"
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ Accepted(2)
  /\ published[2].claim = "fresh"
  /\ published[2].tagKey = key
  /\ published[2].tag \in Values
  /\ published[2].tag # published[1].tag
  /\ published[2].tag = obsLog[2].value
  /\ published[2].tagOrigin = 2
  /\ published[2].tagSource = obsLog[2].source
  /\ published[2].tagResource = obsLog[2].resource
  /\ RepeatedAccepted(4)

\* Only a complete observation without the configured row may report absence.
ReachedConfirmedAbsent ==
  /\ Witness
  /\ target = "valid"
  /\ RepeatedAccepted(1)
  /\ RepeatedAccepted(2)
  /\ Accepted(3)
  /\ published[3].coverage = "Complete"
  /\ published[3].claim = "confirmed-absent"
  /\ published[3].tag = "none"
  /\ published[3].selected = "none"
  /\ RepeatedAccepted(4)

\* Key validation precedes unknown-strategy recognition on every attempt.
ReachedInvalidKeyBeforeUnknown ==
  /\ Witness
  /\ target = "unknown"
  /\ key = InvalidKey
  /\ \A i \in 1..4 : RejectedAt(i, "InvalidTeamKey")

NoStaleClaimAfterRejection ==
  \A i \in DOMAIN published :
    (published[i].outcome = "rejected") =>
      ( /\ published[i].claim = "none"
        /\ published[i].tag = "none"
        /\ published[i].tagKey = "none"
        /\ published[i].tagOrigin = 0
        /\ published[i].tagResource = "none"
        /\ published[i].tagSource = "none"
        /\ published[i].coverage = "none" )

Completes == <>(phase = "done" /\ attempt = 4)

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedAdverseAfterSuccess == ~ReachedAdverseAfterSuccess
NotReachedLowerDuplicate == ~ReachedLowerDuplicate
NotReachedAdjacent == ~ReachedAdjacent
NotReachedDuplicate3 == ~ReachedDuplicate3
NotReachedTopRank == ~ReachedTopRank
NotReachedEdge == ~ReachedEdge
NotReachedMaxRank == ~ReachedMaxRank
NotReachedInvalidRank8 == ~ReachedInvalidRank8
NotReachedInvalidRank255 == ~ReachedInvalidRank255
NotReachedNameExact == ~ReachedNameExact
NotReachedNameTooLong == ~ReachedNameTooLong
NotReachedRetained == ~ReachedRetained
NotReachedForeignProvenance == ~ReachedForeignProvenance
NotReachedUnobserved == ~ReachedUnobserved
NotReachedBothOverLong == ~BothOverLongRejected
NotReachedPartialHit == ~ReachedPartialHit
NotReachedPartialUnverified == ~ReachedPartialUnverified
NotReachedChangedValue == ~ReachedChangedValue
NotReachedProvenanceChangedValue == ~ReachedProvenanceChangedValue
NotReachedUnverifiedRetained == ~ReachedUnverifiedRetained
NotReachedUnverifiedChangedValue == ~ReachedUnverifiedChangedValue
NotReachedPartialMiss == ~ReachedPartialMiss
NotReachedConfirmedAbsent == ~ReachedConfirmedAbsent
NotReachedInvalidKeyBeforeUnknown == ~ReachedInvalidKeyBeforeUnknown

====
