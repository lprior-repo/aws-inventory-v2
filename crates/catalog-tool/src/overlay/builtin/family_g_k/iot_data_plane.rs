reviewed_service! {
    "iot-data-plane", vec![];
    defer "Shadow/retained-message payloads are content and retained-message enumeration documents messaging charges. Connection/subscription/shadow-name APIs need explicit device endpoint and identity review; none is approved." => [GetConnection ListNamedShadowsForThing ListSubscriptions];
    Mutating => [
        DeleteConnection DeleteThingShadow Publish SendDirectMessage UpdateThingShadow
    ];
    Content => [GetRetainedMessage GetThingShadow];
    Paid => [ListRetainedMessages];
}
