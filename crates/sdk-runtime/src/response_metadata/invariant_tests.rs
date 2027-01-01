use super::{ResponseBodyEof, drops_endpoint_prefix, local_control_uri};

#[test]
fn response_body_eof_marks_once_and_shares_via_clone() -> Result<(), Box<dyn std::error::Error>> {
    let eof = ResponseBodyEof::new();
    assert_eq!(eof.completed_at(), None);
    let cloned = eof.clone();
    eof.mark_complete();
    let Some(first) = eof.completed_at() else {
        return Err("mark_complete must publish completed_at".into());
    };
    assert_eq!(ResponseBodyEof::new().completed_at(), None);
    assert_eq!(cloned.completed_at(), Some(first));
    eof.mark_complete();
    cloned.mark_complete();
    assert_eq!(eof.completed_at(), Some(first));
    assert_eq!(cloned.completed_at(), Some(first));
    Ok(())
}

#[test]
fn drops_endpoint_prefix_requires_modeled_prefix_and_loopback_https() {
    let cases = [
        (("IoTSiteWise", "monitor."), "https://localhost:8443", true),
        (("Location", "cp.tracking."), "https://[::1]:9", true),
        (("DevOps Agent", "dp."), "https://127.0.0.1", true),
        (
            ("HealthLake", "datatransformation."),
            "https://localhost",
            true,
        ),
        (("Location", "cp.tracking."), "https://10.0.0.1", false),
        (("IoTTwinMaker", "data."), "https://localhost", false),
        (("MWAA", "monitor."), "https://localhost", false),
        (("S3", "api."), "https://localhost", false),
        (("deadline", "management."), "http://localhost", false),
        (("Omics", "workflows-"), "localhost", false),
        (("WorkSpaces Thin Client", "api."), "", false),
    ];
    for ((service, prefix), endpoint, expected) in cases {
        assert_eq!(
            drops_endpoint_prefix(service, prefix, endpoint),
            expected,
            "{service} {prefix} {endpoint}",
        );
    }
}

#[test]
fn local_control_uri_rejects_fault_inputs() -> Result<(), Box<dyn std::error::Error>> {
    let endpoint = "https://localhost";
    let rewritten = local_control_uri(
        endpoint,
        "https://000000000000.localhost/jobs?x=1",
        "000000000000",
    )
    .ok_or("twelve digit account must rewrite the authority")?;
    assert_eq!(rewritten, "https://localhost/jobs?x=1");
    rewritten.parse::<http::Uri>()?;
    let faults = [
        ("https://12345678901a.localhost/jobs", "12345678901a"),
        ("https://12345678901.localhost/jobs", "12345678901"),
        ("https://123456789012.localhost/jobs", "123456789013"),
        ("https://123456789012localhost/jobs", "123456789012"),
        ("https://123456789012127.0.0.1/jobs", "123456789012"),
        ("https://1123456789012.localhost/jobs", "123456789012"),
        ("https://123456789012.127.0.0.1:9/jobs", "123456789012"),
        ("/jobs", "123456789012"),
        ("not a uri", "123456789012"),
    ];
    for (request, account) in faults {
        assert_eq!(
            local_control_uri(endpoint, request, account),
            None,
            "{request} {account}",
        );
    }
    Ok(())
}
