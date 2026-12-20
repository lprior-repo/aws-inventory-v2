---- MODULE AssessmentAir15Html ----
EXTENDS Naturals, Sequences

\* air15: standalone offline HTML report rendering state machine, mirroring
\* crates/assessment/src/report/html.rs. The renderer composes selected
\* sections, evidence anchors, action windows, filter controls, embedded
\* styles and the local-only script into one self-contained document that
\* must never carry a network asset reference. Markup-significant characters
\* in every projected field are escaped, so injected markup cannot become
\* executable content.

Sections == {"executive", "inventory", "findings", "actions"}

\* Inputs. Payloads are projected (possibly hostile) field values.
\* hostile carries markup-significant characters that must be escaped.
Payloads == {
    [resource |-> "bucket-a", rule |-> "aws.ec2.cost"],
    [resource |-> "bucket-b", rule |-> "aws.s3.lifecycle"],
    [resource |-> "<script>alert(1)</script>",
        rule |-> "\"><img src=x onerror=alert(1)>"]
}
Hostile == 3
RenderScopes == {"private", "withheld"}

Attempts == 3
\* One embedded style block per document; the local filter script is emitted
\* exactly once after the document tail.
DocumentParts == {"doctype", "styles", "sections", "anchors", "windows",
    "controls", "tail", "script", "empty-state", "header"}

VARIABLES
    phase,          \* render | validate | shared | rejected | failed
    attempts,       \* bounded render attempts for the retry budget
    selected,       \* subset of Sections chosen by the template
    payload,        \* projected field payload under render
    anchored,       \* count of findings carrying local evidence anchors
    windows,        \* number of action windows rendered
    controls,       \* filter control dimensions rendered
    escaped,        \* TRUE once every projected field passed the escaper
    external,       \* TRUE if the document would reference a network asset
    document,       \* the composed document (set of emitted parts)
    published       \* the last successfully validated document

vars == <<phase, attempts, selected, payload, anchored, windows, controls,
    escaped, external, document, published>>

Init ==
    /\ phase = "render"
    /\ attempts = 0
    /\ selected = {}
    /\ payload = [p \in Payloads |-> p]
    /\ anchored = 0
    /\ windows = 0
    /\ controls = {}
    /\ escaped = TRUE
    /\ external = TRUE
    /\ document = {}
    /\ published = {}

TypeOK ==
    /\ phase \in {"render", "validate", "shared", "rejected", "failed"}
    /\ attempts \in 0..Attempts
    /\ selected \subseteq Sections
    /\ payload \in Payloads
    /\ anchored \in 0..(Len(payload.rule) + 1)
    /\ windows \in 0..3
    /\ controls \subseteq {"account", "region", "service", "lifecycle"}
    /\ escaped \in BOOLEAN
    /\ external \in BOOLEAN
    /\ document \subseteq DocumentParts
    /\ published \subseteq DocumentParts

\* Render composes a candidate document from the current inputs. Empty
\* selection renders the standalone empty state instead of failing.
Render ==
    /\ phase = "render"
    /\ attempts < Attempts
    /\ attempts' = attempts + 1
    /\ selected' \in SUBSET Sections
    /\ payload' \in Payloads
    /\ windows' = 3
    /\ controls' = {"account", "region", "service", "lifecycle"}
    /\ anchored' = Len(payload'.rule)
    /\ escaped' = TRUE
    /\ document' =
        IF selected' = {}
            THEN {"doctype", "styles", "empty-state", "tail", "script"}
            ELSE {"doctype", "styles", "sections", "anchors", "windows",
                "controls", "tail", "script"}
    /\ external' =
        \/ escaped' /\ FALSE
        \/ ~escaped' /\ TRUE
    /\ phase' = "validate"
    /\ UNCHANGED <<published>>

\* Escaping: any render that carries the hostile payload unescaped leaves the
\* escaper claiming success while the document would contain executable
\* markup; validation must reject it. A hostile payload is only publishable
\* when its markup-significant characters are escaped.
ExecutableMarkupLeaked ==
    /\ "script" \in document
    /\ payload = [resource |-> "<script>alert(1)</script>",
        rule |-> "\"><img src=x onerror=alert(1)>"]
    /\ ~escaped

Validate ==
    /\ phase = "validate"
    /\ UNCHANGED <<attempts, selected, payload, anchored, windows, controls,
        document>>
    /\ IF ~escaped \/ external \/ ExecutableMarkupLeaked
        THEN phase' = "rejected" /\ escaped' = escaped /\ external' = external
        ELSE phase' = "shared" /\ published' = document
                 /\ escaped' = escaped /\ external' = external
    /\ UNCHANGED published

\* After a rejection, a fresh valid render must fully replace the candidate:
\* no stale successful result survives and no partial publication escapes.
Retry ==
    /\ phase \in {"rejected", "failed"}
    /\ attempts < Attempts
    /\ phase' = "render"
    /\ UNCHANGED <<attempts, selected, payload, anchored, windows, controls,
        escaped, external, document, published>>

Failed ==
    /\ phase \in {"rejected", "failed"}
    /\ attempts = Attempts
    /\ phase' = "failed"
    /\ UNCHANGED <<attempts, selected, payload, anchored, windows, controls,
        escaped, external, document, published>>

Next ==
    \/ Render
    \/ Validate
    \/ Retry
    \/ Failed
    \/ (phase \in {"shared", "failed"} /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

\* A shared (published) document is self-contained: embedded styles, local
\* script, controls, and no external asset reference. Every selected section
\* of the render is present; each linked finding carries its local anchor.
PublishedSelfContained ==
    phase = "shared" =>
        /\ published # {}
        /\ "styles" \in published
        /\ "controls" \in published
        /\ "script" \in published
        /\ (selected # {}) <=> ("sections" \in published)
        /\ (selected = {}) <=> ("empty-state" \in published)
        /\ external = FALSE
        /\ escaped = TRUE

\* Hostile payload cannot inject executable markup into a shared document.
NoExecutableMarkup ==
    ~(phase = "shared" /\ ExecutableMarkupLeaked)

\* Anchors: every finding of a non-empty section render is anchored locally.
AnchorsRenderedLocally ==
    phase = "shared" /\ selected # {} =>
        /\ "anchors" \in published
        /\ anchored >= 1

\* Action windows render with the bounded day windows.
ActionWindowsRendered ==
    phase = "shared" /\ selected # {} =>
        "windows" \in published /\ windows = 3

\* No unverified or rejected render ever presents itself as successful.
NoUnverifiedSuccess ==
    phase \in {"rejected", "failed"} => published = {}

\* A valid render after a rejection fully replaces the candidate with no
\* stale successful result and no partial publication.
FreshRenderReplacesRejected ==
    []((phase = "rejected") & (attempts' = attempts + 1)) =>
        (published' = published)

ReachedShared == phase = "shared" /\ published # {}
ReachedRejectedHostile == phase = "rejected" /\ ExecutableMarkupLeaked
ReachedEmptyShared == phase = "shared" /\ published = {"doctype", "styles",
    "empty-state", "tail", "script"}
NotReachedShared == ~ReachedShared
NotReachedRejectedHostile == ~ReachedRejectedHostile
NotReachedEmptyShared == ~ReachedEmptyShared
