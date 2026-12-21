---- MODULE AssessmentAiu04 ----
EXTENDS Naturals, Sequences

CONSTANT Scenario
Classes == {"VerifiedMapping", "VerifiedStack", "Tag", "Author", "Missing"}
EvidenceClass(mapping_verified, stack_verified, tag_claim, author_claim) ==
    LET mapping_rank == 0
        stack_rank == 1
        tag_rank == 2
        author_rank == 3
        missing_rank == 4
        selected_rank == IF mapping_verified THEN mapping_rank
                         ELSE IF stack_verified THEN stack_rank
                         ELSE IF tag_claim THEN tag_rank
                         ELSE IF author_claim THEN author_rank
                         ELSE missing_rank
    IN CASE selected_rank = mapping_rank -> "VerifiedMapping"
        [] selected_rank = stack_rank -> "VerifiedStack"
        [] selected_rank = tag_rank -> "Tag"
        [] selected_rank = author_rank -> "Author"
        [] OTHER -> "Missing"
Outcomes == {"Pending", "Assigned", "Unknown"}
VARIABLES class, outcome, source, tag, author, witness, phase
vars == <<class, outcome, source, tag, author, witness, phase>>

Init ==
    /\ class = EvidenceClass(
         Scenario = "success", Scenario = "stack",
         Scenario = "tag",
         Scenario = "adverse")
    /\ outcome = "Pending"
    /\ source = IF Scenario = "success" THEN "mapping:reviewed" ELSE ""
    /\ tag = (Scenario = "success" \/ Scenario = "tag")
    /\ author = (Scenario = "adverse")
    /\ witness = {}
    /\ phase = 0

Normalize ==
    /\ outcome = "Pending"
    /\ phase \in {0, 2}
    /\ outcome' = IF class = "VerifiedMapping" /\ source # "" THEN "Assigned"
                   ELSE IF class = "VerifiedStack" THEN "Assigned" ELSE "Unknown"
    /\ witness' = witness \cup {IF class = "VerifiedMapping" /\ source # "" THEN "mapping"
                                  ELSE IF class = "VerifiedStack" THEN "stack" ELSE "rejected"}
    /\ phase' = IF Scenario = "success" /\ phase = 0 THEN 1 ELSE 2
    /\ UNCHANGED <<class, source, tag, author>>

RejectAfterSuccess ==
    /\ Scenario = "success"
    /\ phase = 1
    /\ outcome = "Assigned"
    /\ class = "VerifiedMapping"
    /\ class' = "Author"
    /\ source' = ""
    /\ outcome' = "Pending"
    /\ phase' = 2
    /\ UNCHANGED <<tag, author, witness>>

Done == /\ outcome # "Pending" /\ phase = 2 /\ UNCHANGED vars
Next == Normalize \/ RejectAfterSuccess \/ Done
Spec == Init /\ [][Next]_vars /\ WF_vars(Normalize) /\ WF_vars(RejectAfterSuccess)

TypeOK == /\ class \in Classes /\ outcome \in Outcomes /\ source \in STRING
          /\ tag \in BOOLEAN /\ author \in BOOLEAN
          /\ witness \subseteq {"mapping", "stack", "rejected"}
          /\ phase \in {0, 1, 2}
PhaseOK == /\ (phase = 0 => outcome = "Pending")
          /\ (phase = 1 => outcome = "Assigned" /\ class = "VerifiedMapping")
WitnessStateOK == "mapping" \in witness => phase \in {1, 2}
MappingRequired == outcome = "Assigned" => class \in {"VerifiedMapping", "VerifiedStack"}
VerifiedMappingHasSource == class = "VerifiedMapping" /\ outcome = "Assigned" => source # ""
AuthorNeverSufficient == class = "Author" => outcome # "Assigned"
TagNeverSufficient == class = "Tag" => outcome # "Assigned"
EventuallyDecision == <> (outcome # "Pending")
ReachedSuccess == <> ("mapping" \in witness /\ outcome = "Assigned" /\ tag)
ReachedStack == <> ("stack" \in witness /\ outcome = "Assigned")
RejectedAfterSuccess == <> ("mapping" \in witness /\ "rejected" \in witness
                            /\ outcome = "Unknown" /\ tag)
NotReachedSuccess == ~("mapping" \in witness /\ outcome = "Assigned" /\ tag)
NotReachedStack == ~("stack" \in witness /\ outcome = "Assigned")
NotRejectedAfterSuccess == ~("mapping" \in witness /\ "rejected" \in witness
                              /\ outcome = "Unknown" /\ tag)
ReachedAdverse == <> ("rejected" \in witness /\ outcome = "Unknown" /\ author)
NotReachedAdverse == ~("rejected" \in witness /\ outcome = "Unknown" /\ author)
ReachedBoundary == <> ("rejected" \in witness /\ outcome = "Unknown" /\ class = "Missing")
NotReachedBoundary == ~("rejected" \in witness /\ outcome = "Unknown" /\ class = "Missing")
====
