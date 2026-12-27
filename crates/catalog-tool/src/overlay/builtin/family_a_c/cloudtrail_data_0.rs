service_policy! { "cloudtrail-data";
    calls plans [
        ("PutAuditEvents", deferred_missing_binding(&["auditEvents", "channelArn"], "Ingests your application events into CloudTrail Lake. A required parameter, auditEvents , accepts the JSON records (also called payload ) of events that you want CloudTrail to ingest. You can add up to 100 of these events (or up…")),
    ]
}
