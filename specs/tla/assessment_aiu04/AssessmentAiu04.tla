---- MODULE AssessmentAiu04 ----
EXTENDS Naturals

CONSTANT Scenario
Classes == {"VerifiedMapping", "VerifiedStack", "Tag", "Author", "Missing"}
EvidenceClass(mapping_verified, stack_verified, tag_claim, author_claim) ==
    IF mapping_verified THEN "VerifiedMapping"
    ELSE IF stack_verified THEN "VerifiedStack"
    ELSE IF tag_claim THEN "Tag"
    ELSE IF author_claim THEN "Author"
    ELSE "Missing"
EvidenceRank(class) ==
    CASE class = "VerifiedMapping" -> 0
      [] class = "VerifiedStack" -> 1
      [] class = "Tag" -> 2
      [] class = "Author" -> 3
      [] OTHER -> 4
AssignmentAdmitted(class) == EvidenceRank(class) <= EvidenceRank("VerifiedStack")
Outcomes == {"Pending", "Assigned", "Unknown"}
VARIABLES class, outcome, source, tag, author, witness, phase
vars == <<class, outcome, source, tag, author, witness, phase>>

Init ==
    /\ class = IF Scenario = "success" THEN EvidenceClass(TRUE, FALSE, TRUE, FALSE)
             ELSE IF Scenario = "stack" THEN EvidenceClass(FALSE, TRUE, FALSE, FALSE)
             ELSE IF Scenario = "tag" THEN EvidenceClass(FALSE, FALSE, TRUE, FALSE)
             ELSE IF Scenario = "adverse" THEN EvidenceClass(FALSE, FALSE, FALSE, TRUE)
             ELSE EvidenceClass(FALSE, FALSE, FALSE, FALSE)
    /\ outcome = "Pending"
    /\ source = IF Scenario = "success" THEN "mapping:reviewed"
               ELSE IF Scenario = "stack" THEN "stack:payments" ELSE ""
    /\ tag = (Scenario = "success" \/ Scenario = "tag")
    /\ author = (Scenario = "adverse")
    /\ witness = {}
    /\ phase = 0

Normalize ==
    /\ outcome = "Pending"
    /\ phase \in {0, 2}
    /\ outcome' = IF AssignmentAdmitted(class) /\ source # ""
                   THEN "Assigned" ELSE "Unknown"
    /\ witness' = witness \cup {IF class = "VerifiedMapping" /\ source # "" THEN "mapping"
                                  ELSE IF class = "VerifiedStack" /\ source # "" THEN "stack" ELSE "rejected"}
    /\ phase' = IF Scenario \in {"success", "stack"} /\ phase = 0 THEN 1 ELSE 2
    /\ UNCHANGED <<class, source, tag, author>>

RejectAfterSuccess ==
    /\ Scenario \in {"success", "stack"}
    /\ phase = 1
    /\ outcome = "Assigned"
    /\ AssignmentAdmitted(class)
    /\ class' = EvidenceClass(FALSE, FALSE, FALSE, TRUE)
    /\ source' = ""
    /\ outcome' = "Pending"
    /\ phase' = 2
    /\ author' = TRUE
    /\ tag' = FALSE
    /\ UNCHANGED witness

Done == /\ outcome # "Pending" /\ phase = 2 /\ UNCHANGED vars
Next == Normalize \/ RejectAfterSuccess \/ Done
Spec == Init /\ [][Next]_vars /\ WF_vars(Normalize) /\ WF_vars(RejectAfterSuccess)

TypeOK == /\ class \in Classes /\ outcome \in Outcomes /\ source \in STRING
          /\ tag \in BOOLEAN /\ author \in BOOLEAN
          /\ witness \subseteq {"mapping", "stack", "rejected"}
          /\ phase \in {0, 1, 2}
PhaseOK == /\ (phase = 0 => outcome = "Pending")
          /\ (phase = 1 => outcome = "Assigned" /\ AssignmentAdmitted(class))
          /\ (Scenario = "stack" /\ outcome = "Assigned" => source # "")
WitnessStateOK == "mapping" \in witness => phase \in {1, 2}
MappingRequired == outcome = "Assigned" => AssignmentAdmitted(class)
ClassMatchesClaims ==
    /\ class = EvidenceClass(source = "mapping:reviewed", source = "stack:payments", tag, author)
    /\ (source = "mapping:reviewed" => tag)
VerifiedMappingHasSource == class = "VerifiedMapping" /\ outcome = "Assigned" => source # ""
VerifiedStackHasSource == class = "VerifiedStack" /\ outcome = "Assigned" => source # ""
AuthorNeverSufficient == class = "Author" => outcome # "Assigned"
TagNeverSufficient == class = "Tag" => outcome # "Assigned"
EventuallyDecision == <> (outcome # "Pending")
ReachedSuccess == <> ("mapping" \in witness /\ "rejected" \notin witness /\ outcome = "Assigned" /\ tag)
ReachedStack == <> ("stack" \in witness /\ "rejected" \notin witness /\ outcome = "Assigned")
RejectedAfterSuccess == <> ("mapping" \in witness /\ "rejected" \in witness
                            /\ outcome = "Unknown" /\ class = "Author" /\ author)
RejectedAfterStackSuccess == <> ("stack" \in witness /\ "rejected" \in witness
                                  /\ outcome = "Unknown" /\ class = "Author" /\ author)
ReachedTagRejection == <> ("rejected" \in witness /\ outcome = "Unknown" /\ class = "Tag" /\ tag)
NotReachedSuccess == ~("mapping" \in witness /\ outcome = "Assigned" /\ tag)
NotReachedStack == ~("stack" \in witness /\ outcome = "Assigned")
NotReachedTagRejection ==
    ~("rejected" \in witness /\ outcome = "Unknown" /\ class = "Tag" /\ tag)
NotRejectedAfterSuccess ==
    ~("mapping" \in witness /\ "rejected" \in witness
      /\ outcome = "Unknown" /\ class = "Author" /\ author)
NotRejectedAfterStackSuccess ==
    ~("stack" \in witness /\ "rejected" \in witness
      /\ outcome = "Unknown" /\ class = "Author" /\ author)
ReachedAdverse == <> ("rejected" \in witness /\ outcome = "Unknown" /\ author)
NotReachedAdverse == ~("rejected" \in witness /\ outcome = "Unknown" /\ author)
ReachedBoundary == <> ("rejected" \in witness /\ outcome = "Unknown" /\ class = "Missing")
NotReachedBoundary == ~("rejected" \in witness /\ outcome = "Unknown" /\ class = "Missing")
====
