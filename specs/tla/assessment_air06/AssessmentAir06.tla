---- MODULE AssessmentAir06 ----
EXTENDS Naturals, Sequences, FiniteSets

None == "none"
ReportId == "aws-inventory-v2-air06"
OrganizationValues == {None, "Northstar Security"}
LogoValues == {None, "logo://northstar.example/mark.svg"}
NameValues == {None, "Avery Chen"}
EmailValues == {None, "security@northstar.example"}
PhoneValues == {None, "+1-555-0106"}
WebsiteValues == {None, "https://northstar.example/security"}
EvidenceStatuses == {"verified", "unverified"}
Scenarios == {"happy", "failure", "edge"}
Phases == {"ready", "optInFresh", "optInRendered", "defaultFresh",
    "defaultRendered", "optOutFresh", "failureRendered", "edgeFresh", "edgeRendered"}

NoContact == [name |-> None, email |-> None, phone |-> None, website |-> None]
DefaultBranding == [reportId |-> ReportId, kind |-> "default", optIn |-> FALSE,
    organization |-> None, logo |-> None, contact |-> NoContact]
OptedOutBranding == [reportId |-> ReportId, kind |-> "optedOut", optIn |-> FALSE,
    organization |-> None, logo |-> None, contact |-> NoContact]
OptOutRequest == [reportId |-> ReportId, kind |-> "optedOut", optIn |-> FALSE,
    organization |-> "Northstar Security", logo |-> "logo://northstar.example/mark.svg",
    contact |-> [name |-> "Avery Chen", email |-> "security@northstar.example",
        phone |-> "+1-555-0106", website |-> "https://northstar.example/security"]]
OptedInBrandingDomain == {[reportId |-> ReportId, kind |-> "optedIn", optIn |-> TRUE,
    organization |-> organization, logo |-> logo,
    contact |-> [name |-> name, email |-> email, phone |-> phone, website |-> website]] :
    organization \in OrganizationValues, logo \in LogoValues,
    name \in NameValues, email \in EmailValues, phone \in PhoneValues, website \in WebsiteValues}
BrandingDomain == {DefaultBranding, OptedOutBranding} \cup OptedInBrandingDomain
RequestDomain == BrandingDomain \cup {OptOutRequest}

AcceptedContact == [name |-> "Avery Chen", email |-> "security@northstar.example",
    phone |-> "+1-555-0106", website |-> "https://northstar.example/security"]
AcceptedBranding == [reportId |-> ReportId, kind |-> "optedIn", optIn |-> TRUE,
    organization |-> "Northstar Security", logo |-> "logo://northstar.example/mark.svg",
    contact |-> AcceptedContact]
EdgeBranding == [reportId |-> ReportId, kind |-> "optedIn", optIn |-> TRUE,
    organization |-> "Northstar Security", logo |-> None, contact |-> NoContact]

MixedEmptyFields == [AcceptedBranding EXCEPT !.organization = "", !.logo = "",
    !.contact.name = "", !.contact.phone = "", !.contact.website = ""]
AllEmptyFields == [MixedEmptyFields EXCEPT !.contact.email = ""]

Nonempty(value) == value # None /\ value # ""
VisibleText(optIn, value) == IF optIn /\ Nonempty(value) THEN value ELSE None
NormalizeContact(contact) == [name |-> VisibleText(TRUE, contact.name),
    email |-> VisibleText(TRUE, contact.email), phone |-> VisibleText(TRUE, contact.phone),
    website |-> VisibleText(TRUE, contact.website)]
ContactPresent(contact) == Nonempty(contact.name) \/ Nonempty(contact.email)
    \/ Nonempty(contact.phone) \/ Nonempty(contact.website)
NoRender == [present |-> FALSE]
RenderOf(branding, evidenceStatus) == [present |-> TRUE, reportId |-> branding.reportId,
    organization |-> VisibleText(branding.optIn, branding.organization),
    logo |-> VisibleText(branding.optIn, branding.logo),
    contact |-> IF branding.optIn THEN NormalizeContact(branding.contact) ELSE NoContact,
    contactBlock |-> branding.optIn /\ ContactPresent(branding.contact),
    reportSuccess |-> (evidenceStatus = "verified")]
RenderedDomain == {NoRender} \cup {RenderOf(branding, evidenceStatus) :
    branding \in RequestDomain, evidenceStatus \in EvidenceStatuses}

VARIABLES scenario, phase, request, branding, rendered, evidenceStatus, reportSuccess, history
vars == <<scenario, phase, request, branding, rendered, evidenceStatus, reportSuccess, history>>
Init == /\ scenario \in Scenarios
    /\ phase = "ready"
    /\ request = DefaultBranding
    /\ branding = DefaultBranding
    /\ rendered = NoRender
    /\ evidenceStatus = "unverified"
    /\ reportSuccess = FALSE
    /\ history = <<>>
StartOptedIn == /\ phase = "ready" /\ scenario \in {"happy", "failure"}
    /\ phase' = "optInFresh" /\ request' = AcceptedBranding /\ branding' = AcceptedBranding
    /\ rendered' = NoRender /\ evidenceStatus' = "verified" /\ reportSuccess' = FALSE
    /\ UNCHANGED <<scenario, history>>
RenderOptedIn == /\ phase = "optInFresh" /\ request = AcceptedBranding /\ branding = AcceptedBranding
    /\ evidenceStatus = "verified" /\ phase' = "optInRendered"
    /\ rendered' = RenderOf(request, "verified") /\ reportSuccess' = TRUE
    /\ history' = Append(history, RenderOf(request, "verified"))
    /\ UNCHANGED <<scenario, request, branding, evidenceStatus>>
ResetToDefault == /\ phase = "optInRendered" /\ scenario = "failure"
    /\ phase' = "defaultFresh" /\ request' = DefaultBranding /\ branding' = DefaultBranding /\ rendered' = NoRender
    /\ evidenceStatus' = "unverified" /\ reportSuccess' = FALSE
    /\ UNCHANGED <<scenario, history>>
RenderDefault == /\ phase = "defaultFresh" /\ request = DefaultBranding /\ branding = DefaultBranding
    /\ evidenceStatus = "unverified" /\ phase' = "defaultRendered"
    /\ rendered' = RenderOf(DefaultBranding, "unverified") /\ reportSuccess' = FALSE
    /\ history' = Append(history, RenderOf(DefaultBranding, "unverified"))
    /\ UNCHANGED <<scenario, request, branding, evidenceStatus>>
ResetToOptedOut == /\ phase = "defaultRendered" /\ scenario = "failure"
    /\ phase' = "optOutFresh" /\ request' = OptOutRequest /\ branding' = OptedOutBranding /\ rendered' = NoRender
    /\ evidenceStatus' = "unverified" /\ reportSuccess' = FALSE
    /\ UNCHANGED <<scenario, history>>
RenderOptedOut == /\ phase = "optOutFresh" /\ request = OptOutRequest /\ branding = OptedOutBranding
    /\ evidenceStatus = "unverified" /\ phase' = "failureRendered"
    /\ rendered' = RenderOf(request, "unverified") /\ reportSuccess' = FALSE
    /\ history' = Append(history, RenderOf(request, "unverified"))
    /\ UNCHANGED <<scenario, request, branding, evidenceStatus>>
StartBoundary == /\ phase = "ready" /\ scenario = "edge"
    /\ phase' = "edgeFresh" /\ request' = EdgeBranding /\ branding' = EdgeBranding /\ rendered' = NoRender
    /\ evidenceStatus' = "verified" /\ reportSuccess' = FALSE
    /\ UNCHANGED <<scenario, history>>
RenderBoundary == /\ phase = "edgeFresh" /\ branding = EdgeBranding
    /\ evidenceStatus = "verified" /\ phase' = "edgeRendered"
    /\ rendered' = RenderOf(EdgeBranding, "verified") /\ reportSuccess' = TRUE
    /\ history' = Append(history, RenderOf(EdgeBranding, "verified"))
    /\ UNCHANGED <<scenario, request, branding, evidenceStatus>>
TerminalStutter == phase \in {"optInRendered", "failureRendered", "edgeRendered"}
    /\ UNCHANGED vars
Next == StartOptedIn \/ RenderOptedIn \/ ResetToDefault \/ RenderDefault
    \/ ResetToOptedOut \/ RenderOptedOut \/ StartBoundary \/ RenderBoundary \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK == /\ scenario \in Scenarios /\ phase \in Phases
    /\ request \in RequestDomain /\ branding \in BrandingDomain /\ rendered \in RenderedDomain
    /\ evidenceStatus \in EvidenceStatuses /\ reportSuccess \in BOOLEAN
    /\ history \in Seq(RenderedDomain) /\ Len(history) <= 3
ConstructionInvariant ==
    /\ (branding.kind = "default" => branding = DefaultBranding)
    /\ (branding.kind = "optedOut" => branding = OptedOutBranding)
    /\ (branding.kind = "optedIn" => branding.optIn = TRUE)
    /\ (request.kind = "optedOut" => ~request.optIn)
    /\ (~branding.optIn => /\ branding.organization = None
        /\ branding.logo = None /\ branding.contact = NoContact)
    /\ (phase \in {"ready", "defaultFresh", "defaultRendered"} => request = DefaultBranding)
    /\ (phase \in {"optInFresh", "optInRendered"} => request = AcceptedBranding)
    /\ (phase \in {"optOutFresh", "failureRendered"} => request = OptOutRequest)
    /\ (request = OptOutRequest => request.kind = "optedOut" /\ ~request.optIn)
    /\ (phase \in {"edgeFresh", "edgeRendered"} => request = EdgeBranding)
    /\ (phase = "ready" => branding = DefaultBranding)
PresentationInvariant ==
    /\ (rendered = NoRender => ~reportSuccess)
    /\ (rendered # NoRender => rendered = RenderOf(branding, evidenceStatus))
    /\ (rendered # NoRender => rendered.reportId = ReportId)
    /\ (rendered # NoRender => rendered.contactBlock =
        (branding.optIn /\ ContactPresent(branding.contact)))
    /\ (rendered # NoRender => rendered.contactBlock \/ rendered.contact = NoContact)
    /\ (rendered # NoRender => rendered.reportSuccess = (evidenceStatus = "verified"))
    /\ (rendered # NoRender => (rendered.organization # None => branding.optIn))
    /\ (rendered # NoRender => (rendered.logo # None => branding.optIn))
    /\ (rendered # NoRender => (rendered.contactBlock => branding.optIn))
    /\ (rendered # NoRender => (rendered.contactBlock => ContactPresent(rendered.contact)))
    /\ (reportSuccess <=> (rendered # NoRender /\ evidenceStatus = "verified"))
HistoryProjection == \A index \in 1..Len(history):
    \E priorBranding \in RequestDomain:
    \E priorEvidence \in EvidenceStatuses:
        history[index] = RenderOf(priorBranding, priorEvidence)
NoStaleSuccessfulOutput ==
    /\ (phase \in {"defaultFresh", "optOutFresh"} =>
        rendered = NoRender /\ ~reportSuccess /\ evidenceStatus = "unverified")
EmptyFieldProjection ==
    /\ RenderOf(MixedEmptyFields, "verified").organization = None
    /\ RenderOf(MixedEmptyFields, "verified").logo = None
    /\ RenderOf(MixedEmptyFields, "verified").contact =
        [name |-> None, email |-> "security@northstar.example", phone |-> None, website |-> None]
    /\ RenderOf(MixedEmptyFields, "verified").contactBlock
    /\ RenderOf(AllEmptyFields, "verified").contact = NoContact
    /\ ~RenderOf(AllEmptyFields, "verified").contactBlock
Safety == EmptyFieldProjection /\ TypeOK /\ ConstructionInvariant /\ PresentationInvariant
    /\ HistoryProjection /\ NoStaleSuccessfulOutput

HappyOutcome == /\ scenario = "happy" /\ phase = "optInRendered"
    /\ branding = AcceptedBranding /\ rendered = RenderOf(AcceptedBranding, "verified")
    /\ rendered.organization = "Northstar Security"
    /\ rendered.logo = "logo://northstar.example/mark.svg"
    /\ rendered.contact = AcceptedContact /\ rendered.contactBlock /\ reportSuccess
FailureOutcome == /\ scenario = "failure" /\ phase = "failureRendered"
    /\ request = OptOutRequest /\ branding = OptedOutBranding
    /\ rendered = RenderOf(OptOutRequest, "unverified")
    /\ history = <<RenderOf(AcceptedBranding, "verified"),
        RenderOf(DefaultBranding, "unverified"), RenderOf(OptOutRequest, "unverified")>>
    /\ rendered.organization = None /\ rendered.logo = None /\ rendered.contact = NoContact
    /\ request.organization # None /\ request.logo # None
    /\ ContactPresent(request.contact)
    /\ ~rendered.contactBlock /\ ~rendered.reportSuccess /\ ~reportSuccess
EdgeOutcome == /\ scenario = "edge" /\ phase = "edgeRendered"
    /\ branding = EdgeBranding /\ rendered = RenderOf(EdgeBranding, "verified")
    /\ rendered.organization = "Northstar Security" /\ rendered.logo = None
    /\ rendered.contact = NoContact /\ ~rendered.contactBlock /\ reportSuccess
NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
====
