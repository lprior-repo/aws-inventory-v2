---- MODULE MapPdf ----
EXTENDS FiniteSets, Naturals
CONSTANTS NodeCap, EdgeCap, EvidenceCap, PageCap, OutputCap
VARIABLES nodes, edges, evidence, pageItems, outputBytes, phase, docPresent,
          priorPresent, idsMatch, unverified, empty
vars == <<nodes, edges, evidence, pageItems, outputBytes, phase, docPresent,
          priorPresent, idsMatch, unverified, empty>>
Phases == {"idle", "ready", "published", "rejected", "recovered"}
Init ==
  /\ nodes = 0 /\ edges = 0 /\ evidence = 0 /\ pageItems = 0 /\ outputBytes = 0
  /\ phase = "idle" /\ docPresent = FALSE /\ priorPresent = FALSE
  /\ idsMatch = TRUE /\ unverified = FALSE /\ empty = FALSE
Input(n, e, f, bad) ==
  /\ phase # "ready"
  /\ n \in 0..(NodeCap + 1) /\ e \in 0..(EdgeCap + 1)
  /\ f \in 0..(EvidenceCap + 1) /\ bad \in BOOLEAN
  /\ nodes' = n /\ edges' = e /\ evidence' = f /\ unverified' = bad
  /\ empty' = (n = 0 /\ e = 0 /\ f = 0) /\ phase' = "ready"
  /\ UNCHANGED <<pageItems, outputBytes, docPresent, priorPresent, idsMatch>>
Render ==
  /\ phase = "ready" /\ ~unverified
  /\ nodes <= NodeCap /\ edges <= EdgeCap /\ evidence <= EvidenceCap
  /\ nodes + edges + evidence <= PageCap
  /\ nodes + edges + evidence + 1 <= OutputCap
  /\ pageItems' = nodes + edges + evidence
  /\ outputBytes' = nodes + edges + evidence + 1
  /\ idsMatch' = TRUE /\ priorPresent' = (docPresent \/ priorPresent) /\ docPresent' = TRUE
  /\ phase' = IF docPresent \/ priorPresent THEN "recovered" ELSE "published"
  /\ UNCHANGED <<nodes, edges, evidence, unverified, empty>>
Reject ==
  /\ phase = "ready"
  /\ (unverified \/ nodes > NodeCap \/ edges > EdgeCap \/ evidence > EvidenceCap
      \/ nodes + edges + evidence > PageCap \/ nodes + edges + evidence + 1 > OutputCap)
  /\ phase' = "rejected" /\ priorPresent' = docPresent /\ docPresent' = FALSE
  /\ UNCHANGED <<nodes, edges, evidence, pageItems, outputBytes, idsMatch, unverified, empty>>
Next == Input(0, 0, 0, FALSE) \/ Input(2, 1, 0, FALSE) \/ Input(1, 0, 1, TRUE)
    \/ Input(2, 2, 2, FALSE) \/ Input(NodeCap + 1, 0, 0, FALSE)
    \/ Input(0, 0, 0, TRUE) \/ Render \/ Reject
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ nodes \in 0..(NodeCap + 1) /\ edges \in 0..(EdgeCap + 1)
  /\ evidence \in 0..(EvidenceCap + 1) /\ pageItems \in 0..PageCap
  /\ outputBytes \in 0..OutputCap /\ phase \in Phases
  /\ docPresent \in BOOLEAN /\ priorPresent \in BOOLEAN /\ idsMatch \in BOOLEAN
  /\ unverified \in BOOLEAN /\ empty \in BOOLEAN
PublishedBounded == phase \in {"published", "recovered"} => outputBytes <= OutputCap
SinglePage == phase \in {"published", "recovered"} => pageItems <= PageCap
IdentityPreserved == phase \in {"published", "recovered"} => idsMatch
NoUnverifiedSuccess == phase \in {"published", "recovered"} => ~unverified
EmptyHasPage == phase \in {"published", "recovered"} /\ empty => pageItems = 0 /\ outputBytes > 0
RejectedClears == phase = "rejected" => ~docPresent
RecoveredHasDocument == phase = "recovered" => docPresent
ReachedHappy == phase = "published" /\ nodes = 2 /\ edges = 1
ReachedLimit == phase = "published" /\ nodes + edges + evidence = PageCap
ReachedAdverse == phase = "rejected" /\ unverified /\ priorPresent
ReachedRecovery == phase = "recovered" /\ empty /\ priorPresent
NotReachedHappy == ~ReachedHappy
NotReachedLimit == ~ReachedLimit
NotReachedAdverse == ~ReachedAdverse
NotReachedRecovery == ~ReachedRecovery
====
