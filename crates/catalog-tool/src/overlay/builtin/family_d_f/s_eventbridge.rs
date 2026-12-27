use super::support::{Review, inventory_rows, karn, kkey, next_token, page};

service_policy! {
    "eventbridge", inventory_rows! {
        "ListApiDestinations" => listed("ApiDestinations", karn("ApiDestinationArn"),
            next_token(),
            &["ApiDestinationArn", "ConnectionArn", "Name", "ApiDestinationState"]),
        "ListArchives" => listed("Archives", kkey(&["ArchiveName"]), next_token(),
            &["ArchiveName", "EventSourceArn", "State", "StateReason"]),
        "ListConnections" => listed("Connections", karn("ConnectionArn"), next_token(),
            &["ConnectionArn", "Name", "ConnectionState", "StateReason", "AuthorizationType"]),
        "ListEndpoints" => listed("Endpoints", karn("Arn"), next_token(),
            &["Arn", "Name", "EndpointId", "State", "StateReason"]).account(),
        "DescribeEventBus" => bound("$", karn("Arn"), page(), &[("Name", "ListEventBuses", "Name")],
            &["Arn", "Name", "Policy", "Description"]),
        "DescribeEventSource" => bound("$", karn("Arn"), page(), &[("Name", "ListEventSources", "Name")],
            &["Arn", "Name", "State"]),
        "DescribeEndpoint" => bound("$", karn("Arn"), page(), &[("Name", "ListEndpoints", "Name")],
            &["Arn", "Name", "EndpointId", "State"]),
        "ListEventBuses" => listed("EventBuses", karn("Arn"), next_token(),
            &["Arn", "Name"]),
        "ListEventSources" => listed("EventSources", karn("Arn"), next_token(),
            &["Arn", "Name", "State"]),
        "ListReplays" => listed("Replays", kkey(&["ReplayName"]), next_token(),
            &["ReplayName", "EventSourceArn", "State", "StateReason"]),
        "ListRules" => bound("Rules", karn("Arn"), next_token(),
            &[("EventBusName", "ListEventBuses", "Name")],
            &["Arn", "RoleArn", "Name", "State", "EventBusName"]),
        "DescribeRule" => bound("$", karn("Arn"), page(),
            &[("Name", "ListRules", "Name"), ("EventBusName", "ListRules", "EventBusName")],
            &["Arn", "Name", "State", "EventPattern", "Description"]),
    }?;
    defer {
        ListTargetsByRule => Review::Custom("Targets.Id is unique only within its rule; response lacks the rule and bus identity. Runtime cannot include bound input in selected-item identity; Target.Arn alone is not association identity.", "Lists the targets assigned to the specified rule."),
        PutPermission => Review::Summary("Running PutPermission permits the specified Amazon Web Services account or Amazon Web Services organization to put events to the specified event bus ."),
        RemovePermission => Review::Summary("Revokes the permission of another Amazon Web Services account to be able to put events to the specified event bus."),
        UpdateEventBus => Review::Summary("Updates the specified event bus."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    ActivateEventSource, CancelReplay, CreateApiDestination, CreateArchive, CreateConnection,
    CreateEndpoint, CreateEventBus, CreatePartnerEventSource, DeactivateEventSource,
    DeauthorizeConnection, DeleteApiDestination, DeleteArchive, DeleteConnection, DeleteEndpoint,
    DeleteEventBus, DeletePartnerEventSource, DeleteRule, DescribeApiDestination, DescribeArchive,
    DescribeConnection, DescribePartnerEventSource, DescribeReplay, DisableRule, EnableRule,
    ListPartnerEventSourceAccounts, ListPartnerEventSources, ListRuleNamesByTarget,
    ListTagsForResource, PutEvents, PutPartnerEvents, PutRule, PutTargets, RemoveTargets,
    StartReplay, TagResource, TestEventPattern, UntagResource, UpdateApiDestination, UpdateArchive,
    UpdateConnection, UpdateEndpoint,
}
