--------------------------- MODULE RetirementCascade ---------------------------
(* A small post-MISSES snapshot of the PgStore parent-retirement query, with
   independent scenario oracles. Rows older than the current sweep carry the
   already-updated miss count. Scope-member disappearance is not modeled. *)
EXTENDS Naturals, FiniteSets

CONSTANTS GuardSurvivors, GuardSources, GuardAlternateParent, RequirePrefix
ASSUME /\ GuardSurvivors \in BOOLEAN
       /\ GuardSources \in BOOLEAN
       /\ GuardAlternateParent \in BOOLEAN
       /\ RequirePrefix \in BOOLEAN

Resources == {"parent", "other", "child", "grand"}
ScopeKeys == {"parentRoot", "otherRoot", "ownedChild", "otherChild", "childRoot", "ownedGrand"}
Stages == {"observed", "partial", "noPrefix", "unknown", "completeAbsent", "stale"}
Cases == {"observed", "partial", "noPrefix", "unknown", "completeAbsent", "stale",
          "observedFacet", "partialFacet", "completeFacet", "alternateScope",
          "alternateParentDefensive", "grandProtected", "grandRetired"}

Row(r, s, misses, fresh, facet) ==
    [res |-> r, scope |-> s, misses |-> misses, current |-> fresh, facet |-> facet]
Link(p, c, s) == [parent |-> p, child |-> c, scope |-> s]
Auth(s, done, prefix) == [scope |-> s, done |-> done, prefix |-> prefix]

ChildStage(k) ==
    CASE k \in Stages -> k
      [] k \in {"observedFacet", "grandProtected"} -> "observed"
      [] k = "partialFacet" -> "partial"
      [] OTHER -> "completeAbsent"

OwnAuthority(s, p) ==
    IF p \in {"completeAbsent", "observed", "stale"}
    THEN {Auth(s, TRUE, TRUE)}
    ELSE IF p = "noPrefix" THEN {Auth(s, TRUE, FALSE)}
    ELSE IF p = "partial" THEN {Auth(s, FALSE, TRUE)}
    ELSE {}

ChildRow(s, p) ==
    Row("child", s, IF p = "stale" THEN 2 ELSE IF p = "completeAbsent" THEN 1 ELSE 0,
        p = "observed", TRUE)

ExtraRows(k) ==
    CASE k \in {"observedFacet", "partialFacet", "completeFacet"} ->
            {ChildRow("childRoot", "observed")}
      [] k = "alternateScope" -> {ChildRow("otherChild", "observed")}
      [] k \in {"grandProtected", "grandRetired"} ->
            {Row("grand", "ownedGrand", 1, FALSE, TRUE)}
      [] OTHER -> {}

ExtraLinks(k) ==
    CASE k = "alternateScope" -> {Link("other", "child", "otherChild")}
      [] k = "alternateParentDefensive" -> {Link("other", "child", "ownedChild")}
      [] k \in {"grandProtected", "grandRetired"} -> {Link("child", "grand", "ownedGrand")}
      [] OTHER -> {}

ExtraAuthority(k) ==
    CASE k \in {"observedFacet", "partialFacet", "completeFacet"} ->
            OwnAuthority("childRoot", "observed")
      [] k = "alternateScope" -> OwnAuthority("otherChild", "observed")
      [] k \in {"grandProtected", "grandRetired"} -> OwnAuthority("ownedGrand", "completeAbsent")
      [] OTHER -> {}

Fixture(k) ==
    LET p == ChildStage(k)
        census == {"parent", "other", "child"} \cup
            (IF k \in {"grandProtected", "grandRetired"} THEN {"grand"} ELSE {})
    IN [resourceSet |-> census,
        rows |-> {Row("parent", "parentRoot", 2, FALSE, TRUE),
                  Row("other", "otherRoot", 0, TRUE, TRUE),
                  ChildRow("ownedChild", p)} \cup ExtraRows(k),
        links |-> {Link("parent", "child", "ownedChild")} \cup ExtraLinks(k),
        auth |-> OwnAuthority("parentRoot", "stale") \cup
                 OwnAuthority("otherRoot", "observed") \cup
                 OwnAuthority("ownedChild", p) \cup ExtraAuthority(k),
        justCompleted |-> {<<"parent", "parentRoot">>} \cup
                          (IF p \in {"completeAbsent", "stale"}
                           THEN {<<"child", "ownedChild">>} ELSE {})]

\* Exact scope equality represents stored scope bytes. Do not infer authority
\* from merely having a parent edge or a complete outcome without prefix.
OwnCompletePrefix(f, s) == \E a \in f.auth : a.scope = s /\ a.done /\ a.prefix
Authoritative(f, s) == \E a \in f.auth : a.scope = s /\ a.done /\ (~RequirePrefix \/ a.prefix)
ScopeParents(f, r, s) == {p.parent : p \in {l \in f.links : l.child = r /\ l.scope = s}}
Live(f, r, s) == \E x \in f.rows : x.res = r /\ x.scope = s /\ x.misses < 2

Roots(f) == {r \in f.resourceSet : ~(\E x \in f.rows : x.res = r /\ x.misses < 2)}
GrowCandidates(f, q) == q \cup
    {l.child : l \in {p \in f.links : p.parent \in q}}
RECURSIVE Candidates(_, _)
Candidates(f, n) ==
    IF n = 0 THEN Roots(f) ELSE GrowCandidates(f, Candidates(f, n - 1))

BaseSurvivors(f, q) == {r \in q : \E x \in f.rows :
    x.res = r /\ x.misses < 2 /\
    LET ps == ScopeParents(f, r, x.scope)
    IN ps = {} \/ (ps \ q) /= {} \/
        (GuardSurvivors /\ (x.current \/ ~Authoritative(f, x.scope)))}

GrowSurvivors(f, q, s) == s \cup {r \in q : \E p \in f.links :
    p.child = r /\ p.parent \in s /\ Live(f, r, p.scope)}
RECURSIVE Survivors(_, _, _)
Survivors(f, q, n) ==
    IF n = 0 THEN BaseSurvivors(f, q)
    ELSE GrowSurvivors(f, q, Survivors(f, q, n - 1))

Src1(f, d) == {<<x.res, x.scope>> : x \in {y \in f.rows :
    y.res \notin d /\ y.facet /\ y.misses >= 2 /\ <<y.res, y.scope>> \in f.justCompleted}}
Src2(f, d) == {<<x.res, x.scope>> : x \in {y \in f.rows :
    /\ y.res \notin d
    /\ LET ps == ScopeParents(f, y.res, y.scope)
       IN /\ (ps \cap d) /= {}
          /\ (~GuardAlternateParent \/ ps \subseteq d)
    /\ (~GuardSources \/ (~y.current /\ Authoritative(f, y.scope)))}}

Retire(f) ==
    LET n == Cardinality(f.resourceSet)
        q == Candidates(f, n)
        s == Survivors(f, q, n)
        d == q \ s
    IN [candidates |-> q, survivors |-> s, deleted |-> d,
        sources |-> Src1(f, d) \cup Src2(f, d), forced |-> Src2(f, d)]

\* Independent expected outputs for named fixtures, not derived from Retire.
WantDelete(k) ==
    CASE k \in {"completeAbsent", "stale"} -> {"parent", "child"}
      [] k = "grandRetired" -> {"parent", "child", "grand"}
      [] OTHER -> {"parent"}
WantSources(k) == IF k \in {"completeFacet", "alternateScope"}
                  THEN {<<"child", "ownedChild">>} ELSE {}

VARIABLES scenario, ran, report
vars == <<scenario, ran, report>>
Init == /\ scenario \in Cases /\ ran = FALSE
        /\ report = [candidates |-> {}, survivors |-> {}, deleted |-> {},
                     sources |-> {}, forced |-> {}]
Run == /\ ~ran /\ report' = Retire(Fixture(scenario)) /\ ran' = TRUE
       /\ UNCHANGED scenario
Next == Run \/ (ran /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

ResultMatchesOracle == ~ran \/ (report.deleted = WantDelete(scenario) /\
                                 report.sources = WantSources(scenario))
UncertainLiveRowsSurvive == ~ran \/ LET f == Fixture(scenario) IN
    ~(\E x \in f.rows : x.res \in report.deleted /\ x.misses < 2 /\
                       (x.current \/ ~OwnCompletePrefix(f, x.scope)))
ForcedMissGrounded == ~ran \/ LET f == Fixture(scenario) IN
    \A p \in report.forced : \E x \in f.rows :
        /\ <<x.res, x.scope>> = p
        /\ ~x.current /\ OwnCompletePrefix(f, x.scope)
        /\ ScopeParents(f, x.res, x.scope) \subseteq report.deleted
ClosureReached == ~ran \/ LET f == Fixture(scenario) IN
    /\ GrowCandidates(f, report.candidates) = report.candidates
    /\ GrowSurvivors(f, report.candidates, report.survivors) = report.survivors
=============================================================================
