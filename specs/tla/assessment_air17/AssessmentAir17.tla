---- MODULE AssessmentAir17 ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "service-only", "lifecycle-only", "lifecycle-unavailable", "lifecycle-unknown-parent"}
None == "none"
Accounts == {"123456789012", "210987654321", "999999999999"}
Regions == {"eu-west-1", "us-east-1", "ap-south-1"}
Services == {"ec2", "s3", "lambda"}
Lifecycles == {"active", "retired", "terminated"}
Dimensions == {"account", "region", "service", "lifecycle"}
AccountOrder == <<"123456789012", "210987654321", "999999999999">>
RegionOrder == <<"ap-south-1", "eu-west-1", "us-east-1">>
ServiceOrder == <<"ec2", "lambda", "s3">>
LifecycleOrder == <<"active", "retired">>

Resource(account, region, service, serviceKnown, lifecycle, lifecycleKnown, id) ==
    [account |-> account, region |-> region, service |-> service,
     service_known |-> serviceKnown, lifecycle |-> lifecycle,
     lifecycle_known |-> lifecycleKnown, id |-> id]
FirstResource == Resource("123456789012", "us-east-1", "ec2", TRUE, "active", TRUE, "i-first")
SecondResource == Resource("210987654321", "eu-west-1", "s3", TRUE, "retired", TRUE, "i-second")
UnknownLifecycleResource == Resource("210987654321", "eu-west-1", "s3", TRUE, "retired", FALSE, "i-second")
ResourceRows(scenario) ==
    IF scenario = "edge" THEN {}
    ELSE IF scenario = "lifecycle-unknown-parent" THEN {FirstResource, UnknownLifecycleResource}
    ELSE {FirstResource, SecondResource}
Scope(account, region, service, parent, id) ==
    [account |-> account, region |-> region, service |-> service,
     parent |-> parent, id |-> id]
ScopeRows(scenario) ==
    IF scenario = "edge" THEN {}
    ELSE IF scenario = "lifecycle-unknown-parent" THEN
        {Scope("123456789012", "us-east-1", "ec2", FirstResource, "s1"),
         Scope("210987654321", "eu-west-1", "s3", UnknownLifecycleResource, "s2")}
    ELSE {Scope("123456789012", "us-east-1", "ec2", FirstResource, "s1"),
          Scope("210987654321", "eu-west-1", "s3", SecondResource, "s2")}
SeqSet(values) == {values[index] : index \in 1..Len(values)}
CanonicalOptions(order, values) ==
    SelectSeq(order, LAMBDA value: value \in values)
OptionsFor(scenario) ==
    LET resources == ResourceRows(scenario)
        scopes == ScopeRows(scenario)
        accounts == {row.account : row \in resources} \cup {row.account : row \in scopes}
        regions == {row.region : row \in resources} \cup {row.region : row \in scopes}
        services == {row.service : row \in {item \in resources : item.service_known}}
                   \cup {row.service : row \in scopes}
        lifecycles == {row.lifecycle : row \in {item \in resources : item.lifecycle_known}}
    IN [account |-> CanonicalOptions(AccountOrder, accounts),
        region |-> CanonicalOptions(RegionOrder, regions),
        service |-> CanonicalOptions(ServiceOrder, services),
        lifecycle |-> CanonicalOptions(LifecycleOrder, lifecycles)]
EmptySelection == [account |-> None, region |-> None, service |-> None, lifecycle |-> None]
ValidSelection == [account |-> "123456789012", region |-> "us-east-1",
                   service |-> "ec2", lifecycle |-> "active"]
UnknownLifecycleSelection == [EmptySelection EXCEPT !.lifecycle = "active"]
ServiceOnlySelection == [EmptySelection EXCEPT !.service = "s3"]
LifecycleOnlySelection == [EmptySelection EXCEPT !.lifecycle = "retired"]
UnavailableAccountSelection == [ValidSelection EXCEPT !.account = "999999999999"]
UnavailableLifecycleSelection == [ValidSelection EXCEPT !.lifecycle = "terminated"]
FilterDecision(selected, found) ==
    IF selected = None THEN "unfiltered" ELSE IF found THEN "selected" ELSE "selected-unavailable"
OptionState(selected, available_options) ==
    [state |-> FilterDecision(selected, selected \in SeqSet(available_options)), value |-> selected]
Controls(selected, available_options) ==
    [account |-> OptionState(selected.account, available_options.account),
     region |-> OptionState(selected.region, available_options.region),
     service |-> OptionState(selected.service, available_options.service),
     lifecycle |-> OptionState(selected.lifecycle, available_options.lifecycle)]
SelectionsAvailable(selected, available_options) ==
    \A dimension \in Dimensions :
        selected[dimension] = None \/ selected[dimension] \in SeqSet(available_options[dimension])
ResourceMatches(row, selected, available_options) ==
    SelectionsAvailable(selected, available_options)
    /\ (selected.account = None \/ selected.account = row.account)
    /\ (selected.region = None \/ selected.region = row.region)
    /\ (selected.service = None \/ ~row.service_known \/ selected.service = row.service)
    /\ (selected.lifecycle = None \/ ~row.lifecycle_known \/ selected.lifecycle = row.lifecycle)
ScopeMatches(row, selected, available_options) ==
    SelectionsAvailable(selected, available_options)
    /\ (selected.account = None \/ selected.account = row.account)
    /\ (selected.region = None \/ selected.region = row.region)
    /\ (selected.service = None \/ selected.service = row.service)
    /\ (selected.lifecycle = None \/ ~row.parent.lifecycle_known
        \/ selected.lifecycle = row.parent.lifecycle)
Report(selected, available_options, scenario) ==
    IF SelectionsAvailable(selected, available_options)
    THEN [resources |-> {row \in ResourceRows(scenario) : ResourceMatches(row, selected, available_options)},
          scopes |-> {row \in ScopeRows(scenario) : ScopeMatches(row, selected, available_options)}]
    ELSE [resources |-> {}, scopes |-> {}]
OptionsExactlyRepresentView ==
    LET options == OptionsFor(Scenario)
        resources == ResourceRows(Scenario)
        scopes == ScopeRows(Scenario)
    IN /\ SeqSet(options.account) = {row.account : row \in resources} \cup {row.account : row \in scopes}
       /\ SeqSet(options.region) = {row.region : row \in resources} \cup {row.region : row \in scopes}
       /\ SeqSet(options.service) =
            {row.service : row \in {item \in resources : item.service_known}} \cup
            {row.service : row \in scopes}
       /\ SeqSet(options.lifecycle) =
            {row.lifecycle : row \in {item \in resources : item.lifecycle_known}}
OptionsAreCanonical ==
    LET options == OptionsFor(Scenario)
    IN /\ options.account = CanonicalOptions(AccountOrder, SeqSet(options.account))
       /\ options.region = CanonicalOptions(RegionOrder, SeqSet(options.region))
       /\ options.service = CanonicalOptions(ServiceOrder, SeqSet(options.service))
       /\ options.lifecycle = CanonicalOptions(LifecycleOrder, SeqSet(options.lifecycle))

VARIABLES phase, selection, options, controls, report, html_controls, html_result
vars == <<phase, selection, options, controls, report, html_controls, html_result>>

HtmlOptionState(value, available_options, chosen) ==
    [value |-> value,
     selected |-> value = chosen,
     state |-> IF chosen = None THEN "unfiltered"
               ELSE IF value = chosen
                    THEN IF value \in SeqSet(available_options) THEN "selected" ELSE "selected-unavailable"
                    ELSE "available"]
HtmlControlOptions(available_options, chosen) ==
    LET available == [index \in 1..Len(available_options) |->
        HtmlOptionState(available_options[index], available_options, chosen)]
        all_option == [value |-> "", selected |-> chosen = None,
                       state |-> IF chosen = None THEN "unfiltered" ELSE "available"]
        missing == IF chosen # None /\ chosen \notin SeqSet(available_options)
                   THEN <<HtmlOptionState(chosen, available_options, chosen)>> ELSE <<>>
    IN <<all_option>> \o missing \o available
HtmlControls(chosen, available_options) ==
    [account |-> [state |-> FilterDecision(chosen.account,
                         chosen.account \in SeqSet(available_options.account)),
                 options |-> HtmlControlOptions(available_options.account, chosen.account)],
     region |-> [state |-> FilterDecision(chosen.region,
                         chosen.region \in SeqSet(available_options.region)),
                 options |-> HtmlControlOptions(available_options.region, chosen.region)],
     service |-> [state |-> FilterDecision(chosen.service,
                         chosen.service \in SeqSet(available_options.service)),
                 options |-> HtmlControlOptions(available_options.service, chosen.service)],
     lifecycle |-> [state |-> FilterDecision(chosen.lifecycle,
                         chosen.lifecycle \in SeqSet(available_options.lifecycle)),
                    options |-> HtmlControlOptions(available_options.lifecycle, chosen.lifecycle)]]
RenderedSelectionPreserved ==
    \A dimension \in Dimensions :
        LET control == html_controls[dimension]
            selected_options == {option \in SeqSet(control.options) : option.selected}
        IN IF selection[dimension] = None
           THEN control.state = "unfiltered" /\ Cardinality(selected_options) = 1
                /\ \E option \in selected_options : option.value = ""
           ELSE control.state \in {"selected", "selected-unavailable"}
                /\ Cardinality(selected_options) = 1
                /\ \E option \in selected_options : option.value = selection[dimension]
RenderedUnavailableIsVisible ==
    \A dimension \in Dimensions :
        selection[dimension] \notin {None} \cup SeqSet(options[dimension])
        => /\ html_controls[dimension].state = "selected-unavailable"
           /\ \E option \in SeqSet(html_controls[dimension].options) :
                option.value = selection[dimension] /\ option.selected
                /\ option.state = "selected-unavailable"
RenderedResult(chosen, available_options, scenario) ==
    IF SelectionsAvailable(chosen, available_options)
    THEN [state |-> "report",
          resources |-> {item \in ResourceRows(scenario) : ResourceMatches(item, chosen, available_options)},
          scopes |-> {item \in ScopeRows(scenario) : ScopeMatches(item, chosen, available_options)}]
    ELSE [state |-> "unavailable", resources |-> {}, scopes |-> {}]
RenderedHtmlResultMatchesReport ==
    /\ html_result.state = IF SelectionsAvailable(selection, options) THEN "report" ELSE "unavailable"
    /\ html_result.resources = report.resources
    /\ html_result.scopes = report.scopes
Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ selection = EmptySelection
    /\ options = OptionsFor(Scenario)
    /\ controls = Controls(EmptySelection, options)
    /\ report = Report(EmptySelection, options, Scenario)
    /\ html_controls = HtmlControls(EmptySelection, options)
    /\ html_result = RenderedResult(EmptySelection, options, Scenario)
SelectServiceOnly ==
    /\ Scenario = "service-only"
    /\ phase = "ready"
    /\ phase' = "accepted"
    /\ selection' = ServiceOnlySelection
    /\ controls' = Controls(selection', options)
    /\ report' = Report(selection', options, Scenario)
    /\ html_controls' = HtmlControls(selection', options)
    /\ html_result' = RenderedResult(selection', options, Scenario)
    /\ UNCHANGED options
SelectLifecycleOnly ==
    /\ Scenario = "lifecycle-only"
    /\ phase = "ready"
    /\ phase' = "accepted"
    /\ selection' = LifecycleOnlySelection
    /\ controls' = Controls(selection', options)
    /\ report' = Report(selection', options, Scenario)
    /\ html_controls' = HtmlControls(selection', options)
    /\ html_result' = RenderedResult(selection', options, Scenario)
    /\ UNCHANGED options
SelectValid ==
    /\ Scenario \in {"happy", "failure", "lifecycle-unavailable"}
    /\ phase = "ready"
    /\ phase' = "accepted"
    /\ selection' = ValidSelection
    /\ controls' = Controls(selection', options)
    /\ report' = Report(selection', options, Scenario)
    /\ html_controls' = HtmlControls(selection', options)
    /\ html_result' = RenderedResult(selection', options, Scenario)
    /\ UNCHANGED options
SelectLifecycleUnknownParent ==
    /\ Scenario = "lifecycle-unknown-parent"
    /\ phase = "ready"
    /\ phase' = "accepted"
    /\ selection' = UnknownLifecycleSelection
    /\ controls' = Controls(selection', options)
    /\ report' = Report(selection', options, Scenario)
    /\ html_controls' = HtmlControls(selection', options)
    /\ html_result' = RenderedResult(selection', options, Scenario)
    /\ UNCHANGED options
SelectUnavailableAccount ==
    /\ Scenario = "failure"
    /\ phase = "accepted"
    /\ phase' = "adverse"
    /\ selection' = UnavailableAccountSelection
    /\ controls' = Controls(selection', options)
    /\ report' = Report(selection', options, Scenario)
    /\ html_controls' = HtmlControls(selection', options)
    /\ html_result' = RenderedResult(selection', options, Scenario)
    /\ UNCHANGED options
SelectUnavailableLifecycle ==
    /\ Scenario = "lifecycle-unavailable"
    /\ phase = "accepted"
    /\ phase' = "adverse-lifecycle"
    /\ selection' = UnavailableLifecycleSelection
    /\ controls' = Controls(selection', options)
    /\ report' = Report(selection', options, Scenario)
    /\ html_controls' = HtmlControls(selection', options)
    /\ html_result' = RenderedResult(selection', options, Scenario)
    /\ UNCHANGED options
Recover ==
    /\ Scenario \in {"failure", "lifecycle-unavailable"}
    /\ phase \in {"adverse", "adverse-lifecycle"}
    /\ phase' = "recovered"
    /\ selection' = EmptySelection
    /\ controls' = Controls(selection', options)
    /\ report' = Report(selection', options, Scenario)
    /\ html_controls' = HtmlControls(selection', options)
    /\ html_result' = RenderedResult(selection', options, Scenario)
    /\ UNCHANGED options
AcceptEmptyView ==
    /\ Scenario = "edge"
    /\ phase = "ready"
    /\ phase' = "boundary"
    /\ selection' = EmptySelection
    /\ controls' = Controls(selection', options)
    /\ report' = Report(selection', options, Scenario)
    /\ html_controls' = HtmlControls(selection', options)
    /\ html_result' = RenderedResult(selection', options, Scenario)
    /\ UNCHANGED options
Terminal ==
    /\ phase \in {"accepted", "recovered", "boundary", "adverse-lifecycle"}
    /\ UNCHANGED vars
Next == SelectValid \/ SelectServiceOnly \/ SelectLifecycleOnly \/ SelectLifecycleUnknownParent \/ SelectUnavailableAccount \/ SelectUnavailableLifecycle \/ Recover \/ AcceptEmptyView \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "accepted", "adverse", "adverse-lifecycle", "recovered", "boundary"}
    /\ selection \in [account : Accounts \cup {None}, region : Regions \cup {None},
                       service : Services \cup {None}, lifecycle : Lifecycles \cup {None}]
    /\ options = OptionsFor(Scenario)
    /\ controls = Controls(selection, options)
    /\ report = Report(selection, options, Scenario)
    /\ html_controls = HtmlControls(selection, options)
    /\ html_result = RenderedResult(selection, options, Scenario)
PublishedControlsMatchSelection == controls = Controls(selection, options)
AcceptedProjectionMatches ==
    phase = "accepted" /\ Scenario \in {"happy", "failure", "lifecycle-unavailable"}
    => /\ selection = ValidSelection
       /\ report.resources = {FirstResource}
       /\ report.scopes = {Scope("123456789012", "us-east-1", "ec2", FirstResource, "s1")}
       /\ html_result.state = "report"
       /\ html_result.resources = {FirstResource}
       /\ html_result.scopes = {Scope("123456789012", "us-east-1", "ec2", FirstResource, "s1")}
UnavailableSelectionNeverBroadens ==
    phase \in {"adverse", "adverse-lifecycle"}
    => /\ (IF phase = "adverse" THEN controls.account ELSE controls.lifecycle).state = "selected-unavailable"
       /\ (IF phase = "adverse" THEN controls.account ELSE controls.lifecycle).value =
             (IF phase = "adverse" THEN "999999999999" ELSE "terminated")
       /\ report.resources = {} /\ report.scopes = {}
       /\ RenderedUnavailableIsVisible
       /\ html_controls = HtmlControls(selection, options)
       /\ RenderedHtmlResultMatchesReport
RecoveryRestoresUnfilteredView ==
    phase = "recovered"
    => /\ selection = EmptySelection
       /\ \A dimension \in Dimensions : controls[dimension].state = "unfiltered"
       /\ RenderedSelectionPreserved
       /\ RenderedHtmlResultMatchesReport
       /\ report.resources = ResourceRows(Scenario)
       /\ report.scopes = ScopeRows(Scenario)
EmptyViewIsUnfiltered ==
    phase = "boundary"
    => /\ options = [account |-> <<>>, region |-> <<>>, service |-> <<>>, lifecycle |-> <<>>]
       /\ \A dimension \in Dimensions : controls[dimension].state = "unfiltered"
       /\ RenderedSelectionPreserved
       /\ RenderedHtmlResultMatchesReport
       /\ report = [resources |-> {}, scopes |-> {}]
HappyWitness == Scenario = "happy" /\ phase = "accepted"
    /\ report.resources = {FirstResource} /\ controls.account.state = "selected"
    /\ html_result.resources = {FirstResource}
    /\ html_result = RenderedResult(selection, options, Scenario)
FailureWitness == Scenario = "failure" /\ phase = "adverse"
    /\ controls.account = [state |-> "selected-unavailable", value |-> "999999999999"]
    /\ report.resources = {} /\ report.scopes = {}
    /\ html_result = [state |-> "unavailable", resources |-> {}, scopes |-> {}]
RecoveryWitness == Scenario = "failure" /\ phase = "recovered"
    /\ report.resources = ResourceRows(Scenario) /\ selection = EmptySelection
    /\ html_result = RenderedResult(EmptySelection, options, Scenario)
BoundaryWitness == Scenario = "edge" /\ phase = "boundary"
    /\ options = [account |-> <<>>, region |-> <<>>, service |-> <<>>, lifecycle |-> <<>>]
    /\ report = [resources |-> {}, scopes |-> {}]
    /\ html_result = [state |-> "report", resources |-> {}, scopes |-> {}]
UnavailableLifecycleWitness == Scenario = "lifecycle-unavailable" /\ phase = "adverse-lifecycle"
    /\ controls.lifecycle = [state |-> "selected-unavailable", value |-> "terminated"]
    /\ report.resources = {} /\ report.scopes = {}
    /\ html_result = [state |-> "unavailable", resources |-> {}, scopes |-> {}]
ServiceOnlyMatches ==
    Scenario = "service-only" /\ phase = "accepted"
    => /\ selection = ServiceOnlySelection
       /\ report.resources = {SecondResource}
       /\ report.scopes = {Scope("210987654321", "eu-west-1", "s3", SecondResource, "s2")}
       /\ html_result.resources = {SecondResource}
       /\ html_controls.service.state = "selected"
LifecycleOnlyMatches ==
    Scenario = "lifecycle-only" /\ phase = "accepted"
    => /\ selection = LifecycleOnlySelection
       /\ report.resources = {SecondResource}
       /\ report.scopes = {Scope("210987654321", "eu-west-1", "s3", SecondResource, "s2")}
       /\ html_result.resources = {SecondResource}
       /\ html_controls.lifecycle.state = "selected"
ServiceSelectionWitness == Scenario = "service-only" /\ phase = "accepted"
    /\ ServiceOnlyMatches
LifecycleSelectionWitness == Scenario = "lifecycle-only" /\ phase = "accepted"
    /\ LifecycleOnlyMatches
LifecycleUnknownParentMatches ==
    Scenario = "lifecycle-unknown-parent" /\ phase = "accepted"
    => /\ selection = UnknownLifecycleSelection
       /\ options.lifecycle = <<"active">>
       /\ report.resources = {FirstResource, UnknownLifecycleResource}
       /\ report.scopes = ScopeRows(Scenario)
       /\ html_result.state = "report"
       /\ html_result.resources = {FirstResource, UnknownLifecycleResource}
       /\ html_result.scopes = ScopeRows(Scenario)
       /\ html_controls.lifecycle.state = "selected"
       /\ \E option \in SeqSet(html_controls.lifecycle.options) :
            option.value = "active" /\ option.selected
LifecycleUnknownParentWitness == Scenario = "lifecycle-unknown-parent" /\ phase = "accepted"
    /\ LifecycleUnknownParentMatches
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedBoundary == ~BoundaryWitness
NotReachedUnavailableLifecycle == ~UnavailableLifecycleWitness
NotReachedServiceSelection == ~ServiceSelectionWitness
NotReachedLifecycleSelection == ~LifecycleSelectionWitness
NotReachedLifecycleUnknownParent == ~LifecycleUnknownParentWitness
====
