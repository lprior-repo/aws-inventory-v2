---- MODULE AssessmentAir02 ----
EXTENDS Naturals, Sequences

CONSTANTS MaxTemplateSections, TemplateCase, ViewSections

SectionIds == {"executive", "inventory", "findings", "actions"}
TemplateSections ==
    CASE TemplateCase = 1 -> <<"findings", "inventory">>
      [] TemplateCase = 2 -> <<"findings", "actions">>
      [] OTHER -> <<>>

Status(id) ==
    CASE id = "executive" -> "unknown"
      [] id = "inventory" -> "partial"
      [] id = "findings" -> "unavailable"
      [] OTHER -> "unknown"
SectionEntry(id) == [section |-> id, status |-> Status(id)]
SectionEntries == {SectionEntry(id) : id \in SectionIds}

VARIABLES phase, index, staged, published, unavailable, traversals
vars == <<phase, index, staged, published, unavailable, traversals>>

Init ==
    /\ MaxTemplateSections \in 0..2
    /\ TemplateCase \in {0, 1, 2}
    /\ TemplateSections \in Seq(SectionIds)
    /\ Len(TemplateSections) <= MaxTemplateSections
    /\ ViewSections \subseteq SectionIds
    /\ phase = "selecting"
    /\ index = 1
    /\ staged = <<>>
    /\ published = <<>>
    /\ unavailable = "none"
    /\ traversals = 0

StageAvailable ==
    /\ phase = "selecting"
    /\ index <= Len(TemplateSections)
    /\ TemplateSections[index] \in ViewSections
    /\ traversals < MaxTemplateSections
    /\ staged' = Append(staged, SectionEntry(TemplateSections[index]))
    /\ phase' = "selecting"
    /\ index' = index + 1
    /\ published' = <<>>
    /\ unavailable' = "none"
    /\ traversals' = traversals + 1

PublishSelection ==
    /\ phase = "selecting"
    /\ index = Len(TemplateSections) + 1
    /\ phase' = "selected"
    /\ index' = index
    /\ staged' = staged
    /\ published' = staged
    /\ unavailable' = "none"
    /\ traversals' = traversals

SelectUnavailable ==
    /\ phase = "selecting"
    /\ index <= Len(TemplateSections)
    /\ TemplateSections[index] \notin ViewSections
    /\ traversals < MaxTemplateSections
    /\ phase' = "unavailable"
    /\ index' = index
    /\ staged' = <<>>
    /\ published' = <<>>
    /\ unavailable' = TemplateSections[index]
    /\ traversals' = traversals + 1

SelectEmpty ==
    /\ phase = "selecting"
    /\ Len(TemplateSections) = 0
    /\ phase' = "selected"
    /\ index' = index
    /\ staged' = staged
    /\ published' = staged
    /\ unavailable' = "none"
    /\ traversals' = traversals

Terminal ==
    /\ phase \in {"selected", "unavailable"}
    /\ UNCHANGED vars

Next == StageAvailable \/ PublishSelection \/ SelectUnavailable \/ SelectEmpty \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"selecting", "selected", "unavailable"}
    /\ index \in 1..(MaxTemplateSections + 1)
    /\ staged \in Seq(SectionEntries)
    /\ Len(staged) <= MaxTemplateSections
    /\ published \in Seq(SectionEntries)
    /\ Len(published) <= MaxTemplateSections
    /\ unavailable \in SectionIds \cup {"none"}
    /\ traversals \in 0..MaxTemplateSections

SelectionBounds ==
    /\ traversals <= Len(TemplateSections)
    /\ Len(staged) <= traversals
    /\ Len(published) <= Len(TemplateSections)

RequestedOrderAndEvidencePreserved ==
    phase = "selected" =>
        /\ Len(published) = Len(TemplateSections)
        /\ \A i \in 1..Len(published):
            /\ published[i] = SectionEntry(TemplateSections[i])
            /\ TemplateSections[i] \in ViewSections
            /\ published[i].status = Status(TemplateSections[i])
            /\ published[i].section = TemplateSections[i]

MissingIsExplicitAndAtomic ==
    phase = "unavailable" =>
        /\ unavailable = TemplateSections[index]
        /\ unavailable \notin ViewSections
        /\ staged = <<>>
        /\ published = <<>>

NoPartialPublication == phase \notin {"selected", "unavailable"} => published = <<>>

AtomicUnavailableCleanup == phase = "unavailable" => staged = <<>>

EmptyTemplateDoesNotTraverse ==
    Len(TemplateSections) = 0 =>
        /\ phase = "selected" => published = <<>>
        /\ traversals = 0

NotReachedHappy ==
    ~(phase = "selected" /\ published = <<SectionEntry("findings"), SectionEntry("inventory")>>
      /\ traversals = 2)

NotReachedFailure ==
    ~(phase = "unavailable" /\ unavailable = "actions" /\ published = <<>>
      /\ staged = <<>> /\ index = 2 /\ traversals = 2)

NotReachedEdge ==
    ~(phase = "selected" /\ Len(TemplateSections) = 0 /\ published = <<>>
      /\ traversals = 0)
====
