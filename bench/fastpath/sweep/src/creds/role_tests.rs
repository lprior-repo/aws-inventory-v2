//! Chain tests for web identity and assume-role, against the STS stub.

use super::testkit::{Scratch, creds_xml, env, error_xml, serve, serve_tls};
use super::*;

fn paths(dir: &Scratch, credentials: &str, config: &str) -> Paths {
    Paths {
        credentials: Some(dir.write("credentials", credentials)),
        config: Some(dir.write("config", config)),
    }
}

fn no_files() -> Paths {
    Paths {
        credentials: None,
        config: None,
    }
}

fn opts(url: &str) -> Options {
    Options {
        sts_endpoint: Some(url.to_owned()),
        tls: None,
        refresh_margin_secs: REFRESH_MARGIN_SECS,
        ..Options::default()
    }
}

fn no_run(_: &[String]) -> Result<String> {
    Err(Error::Credentials("unexpected process run".into()))
}

fn chain(
    profile: Option<&str>,
    get: &dyn Fn(&str) -> Option<String>,
    paths: &Paths,
    url: &str,
) -> Result<Loaded> {
    load_with_options(profile, get, paths, &no_run, &opts(url))
}

fn err_text(result: Result<Loaded>) -> String {
    match result {
        Ok(loaded) => panic!("expected a refusal, got {}", loaded.source),
        Err(e) => e.to_string(),
    }
}

#[test]
fn web_identity_from_the_environment_sends_an_unsigned_form_and_reads_the_xml() {
    let stub = serve(|_| {
        (
            200,
            creds_xml("ASIAWEB", "websecret", "tok&amp;x&#x2B;y", 3600),
        )
    });
    let dir = Scratch::new("env-web");
    let token = dir.write("token", "  jwt.value.here \n");
    let get = env(&[
        (
            "AWS_WEB_IDENTITY_TOKEN_FILE",
            token.display().to_string().as_str(),
        ),
        ("AWS_ROLE_ARN", "arn:aws:iam::123456789012:role/irsa"),
        ("AWS_ROLE_SESSION_NAME", "sess-1"),
    ]);
    let loaded = chain(None, &get, &no_files(), &stub.url).expect("web identity");
    assert_eq!(loaded.source, Source::WebIdentity);
    assert_eq!(loaded.credentials.access_key_id, "ASIAWEB");
    assert_eq!(loaded.credentials.session_token.as_deref(), Some("tok&x+y"));
    assert!(loaded.expires_at.is_some());

    let req = stub.requests()[0].clone();
    assert_eq!(req.method, "POST");
    assert_eq!(req.target, "/");
    assert!(
        req.header("authorization").is_none(),
        "STS web identity is unsigned"
    );
    assert_eq!(
        req.param("Action").as_deref(),
        Some("AssumeRoleWithWebIdentity")
    );
    assert_eq!(req.param("Version").as_deref(), Some("2011-06-15"));
    assert_eq!(
        req.param("RoleArn").as_deref(),
        Some("arn:aws:iam::123456789012:role/irsa")
    );
    assert_eq!(req.param("RoleSessionName").as_deref(), Some("sess-1"));
    assert_eq!(
        req.param("WebIdentityToken").as_deref(),
        Some("jwt.value.here")
    );
}

#[test]
fn the_session_name_defaults_to_fastsweep_and_the_unix_time() {
    let stub = serve(|_| (200, creds_xml("ASIAX", "s", "t", 3600)));
    let dir = Scratch::new("default-session");
    let token = dir.write("token", "t");
    let get = env(&[
        (
            "AWS_WEB_IDENTITY_TOKEN_FILE",
            token.display().to_string().as_str(),
        ),
        ("AWS_ROLE_ARN", "arn:aws:iam::1:role/x"),
    ]);
    chain(None, &get, &no_files(), &stub.url).expect("web identity");
    let name = stub.requests()[0]
        .param("RoleSessionName")
        .unwrap_or_default();
    let unix = name.strip_prefix("fastsweep-").unwrap_or("");
    assert!(
        !unix.is_empty() && unix.bytes().all(|b| b.is_ascii_digit()),
        "{name}"
    );
}

#[test]
fn a_web_identity_profile_uses_its_own_session_name_and_token_file() {
    let stub = serve(|_| (200, creds_xml("ASIAPROF", "s", "t", 3600)));
    let dir = Scratch::new("profile-web");
    let token = dir.write("token", "profile-token");
    let config = format!(
        "[profile irsa]\nweb_identity_token_file = {}\nrole_arn = arn:aws:iam::1:role/p\n\
         role_session_name = named\nregion = ap-south-1\n",
        token.display()
    );
    let paths = paths(&dir, "", &config);
    let loaded = chain(Some("irsa"), &env(&[]), &paths, &stub.url).expect("profile web identity");
    assert_eq!(loaded.source, Source::AssumedRole("irsa".into()));
    assert_eq!(loaded.credentials.access_key_id, "ASIAPROF");
    let req = stub.requests()[0].clone();
    assert_eq!(req.param("RoleSessionName").as_deref(), Some("named"));
    assert_eq!(
        req.param("WebIdentityToken").as_deref(),
        Some("profile-token")
    );
}

#[test]
fn the_token_file_is_read_again_on_every_call() {
    let stub = serve(|_| (200, creds_xml("ASIAR", "s", "t", 3600)));
    let dir = Scratch::new("reread");
    let token = dir.write("token", "first-token");
    let get = env(&[
        (
            "AWS_WEB_IDENTITY_TOKEN_FILE",
            token.display().to_string().as_str(),
        ),
        ("AWS_ROLE_ARN", "arn:aws:iam::1:role/x"),
    ]);
    chain(None, &get, &no_files(), &stub.url).expect("first");
    std::fs::write(&token, "rotated-token").expect("rotate");
    chain(None, &get, &no_files(), &stub.url).expect("second");
    let seen = stub.requests();
    assert_eq!(
        seen[0].param("WebIdentityToken").as_deref(),
        Some("first-token")
    );
    assert_eq!(
        seen[1].param("WebIdentityToken").as_deref(),
        Some("rotated-token")
    );
}

#[test]
fn sts_error_codes_are_surfaced_and_no_token_is_printed() {
    let stub = serve(|req| match req.param("WebIdentityToken").as_deref() {
        Some("denied-secret") => (403, error_xml("AccessDenied")),
        Some("invalid-secret") => (400, error_xml("InvalidIdentityToken")),
        _ => (400, error_xml("ExpiredTokenException")),
    });
    let dir = Scratch::new("codes");
    for (token, code) in [
        ("denied-secret", "AccessDenied"),
        ("invalid-secret", "InvalidIdentityToken"),
        ("expired-secret", "ExpiredTokenException"),
    ] {
        let file = dir.write(&format!("token-{code}"), token);
        let get = env(&[
            (
                "AWS_WEB_IDENTITY_TOKEN_FILE",
                file.display().to_string().as_str(),
            ),
            ("AWS_ROLE_ARN", "arn:aws:iam::1:role/x"),
        ]);
        let text = err_text(chain(None, &get, &no_files(), &stub.url));
        assert!(text.contains(code), "{text}");
        assert!(!text.contains("secret"), "the token leaked: {text}");
    }
}

#[test]
fn assume_role_walks_source_profiles_and_signs_each_hop_with_the_one_before() {
    let stub = serve(|req| {
        let arn = req.param("RoleArn").unwrap_or_default();
        let key = if arn.ends_with("/mid") {
            "ASIAMID"
        } else {
            "ASIATARGET"
        };
        (200, creds_xml(key, "sec", "tok", 3600))
    });
    let dir = Scratch::new("chain");
    let config = "[profile base]\naws_access_key_id = AKIABASE\naws_secret_access_key = basesecret\n\
         [profile mid]\nsource_profile = base\nrole_arn = arn:aws:iam::1:role/mid\nregion = eu-west-1\n\
         [profile role]\nsource_profile = mid\nrole_arn = arn:aws:iam::1:role/target\n\
         external_id = ext-1\nregion = eu-west-1\n";
    let paths = paths(&dir, "", config);
    let loaded = chain(Some("role"), &env(&[]), &paths, &stub.url).expect("assume chain");
    assert_eq!(loaded.credentials.access_key_id, "ASIATARGET");
    assert_eq!(loaded.source, Source::AssumedRole("role".into()));

    let seen = stub.requests();
    assert_eq!(seen.len(), 2, "one AssumeRole per role hop");
    let first = seen[0].header("authorization").unwrap_or("");
    assert!(first.contains("Credential=AKIABASE/"), "{first}");
    assert!(first.contains("/eu-west-1/sts/aws4_request,"), "{first}");
    assert_eq!(seen[0].param("ExternalId"), None);
    let second = seen[1].header("authorization").unwrap_or("");
    assert!(second.contains("Credential=ASIAMID/"), "{second}");
    assert_eq!(seen[1].param("ExternalId").as_deref(), Some("ext-1"));
    assert_eq!(seen[1].param("Action").as_deref(), Some("AssumeRole"));
}

#[test]
fn credential_source_environment_signs_with_the_environment_keys_and_session_token() {
    let stub = serve(|_| (200, creds_xml("ASIAENVROLE", "s", "tok", 3600)));
    let dir = Scratch::new("env-source");
    let config =
        "[profile role]\nrole_arn = arn:aws:iam::1:role/env\ncredential_source = Environment\n";
    let paths = paths(&dir, "", config);
    let get = env(&[
        ("AWS_ACCESS_KEY_ID", "AKIAENV"),
        ("AWS_SECRET_ACCESS_KEY", "envsecret"),
        ("AWS_SESSION_TOKEN", "SESSENV"),
    ]);
    let loaded = chain(Some("role"), &get, &paths, &stub.url).expect("credential_source");
    assert_eq!(loaded.credentials.access_key_id, "ASIAENVROLE");
    let req = stub.requests()[0].clone();
    let auth = req.header("authorization").unwrap_or("");
    assert!(auth.contains("Credential=AKIAENV/"), "{auth}");
    assert!(
        auth.contains("SignedHeaders=content-type;host;x-amz-date;x-amz-security-token,"),
        "{auth}"
    );
    assert_eq!(req.header("x-amz-security-token"), Some("SESSENV"));
}

#[test]
fn a_source_profile_cycle_is_refused_before_any_call() {
    let stub = serve(|_| (200, creds_xml("ASIA", "s", "t", 3600)));
    let dir = Scratch::new("cycle");
    let config = "[profile a]\nsource_profile = b\nrole_arn = arn:aws:iam::1:role/a\n\
         [profile b]\nsource_profile = a\nrole_arn = arn:aws:iam::1:role/b\n";
    let text = err_text(chain(
        Some("a"),
        &env(&[]),
        &paths(&dir, "", config),
        &stub.url,
    ));
    assert!(text.contains("cycle"), "{text}");
    assert!(text.contains("a -> b -> a"), "{text}");
    assert!(stub.requests().is_empty());
}

#[test]
fn source_profile_chains_stop_at_four_profiles() {
    let stub = serve(|_| (200, creds_xml("ASIA", "s", "t", 3600)));
    let dir = Scratch::new("depth");
    let config = "[profile base]\naws_access_key_id = AKIABASE\naws_secret_access_key = s\n\
         [profile d1]\nsource_profile = d2\nrole_arn = arn:aws:iam::1:role/1\n\
         [profile d2]\nsource_profile = d3\nrole_arn = arn:aws:iam::1:role/2\n\
         [profile d3]\nsource_profile = base\nrole_arn = arn:aws:iam::1:role/3\n\
         [profile e1]\nsource_profile = e2\nrole_arn = arn:aws:iam::1:role/4\n\
         [profile e2]\nsource_profile = e3\nrole_arn = arn:aws:iam::1:role/5\n\
         [profile e3]\nsource_profile = e4\nrole_arn = arn:aws:iam::1:role/6\n\
         [profile e4]\nsource_profile = base\nrole_arn = arn:aws:iam::1:role/7\n";
    let paths = paths(&dir, "", config);
    chain(Some("d1"), &env(&[]), &paths, &stub.url).expect("four profiles deep is allowed");
    let text = err_text(chain(Some("e1"), &env(&[]), &paths, &stub.url));
    assert!(text.contains("more than 4 profiles deep"), "{text}");
}

#[test]
fn an_mfa_serial_is_refused_because_nobody_can_type_the_code() {
    let stub = serve(|_| (200, creds_xml("ASIA", "s", "t", 3600)));
    let dir = Scratch::new("mfa");
    let config = "[profile base]\naws_access_key_id = AKIABASE\naws_secret_access_key = s\n\
         [profile mfa]\nsource_profile = base\nrole_arn = arn:aws:iam::1:role/m\n\
         mfa_serial = arn:aws:iam::1:mfa/me\n";
    let text = err_text(chain(
        Some("mfa"),
        &env(&[]),
        &paths(&dir, "", config),
        &stub.url,
    ));
    assert!(text.contains("MFA"), "{text}");
    assert!(stub.requests().is_empty());
}

#[test]
fn duration_seconds_is_bounded_and_sent_when_valid() {
    let stub = serve(|_| (200, creds_xml("ASIA", "s", "t", 3600)));
    let dir = Scratch::new("duration");
    let config = "[profile base]\naws_access_key_id = AKIABASE\naws_secret_access_key = s\n\
         [profile short]\nsource_profile = base\nrole_arn = arn:aws:iam::1:role/s\nduration_seconds = 100\n\
         [profile long]\nsource_profile = base\nrole_arn = arn:aws:iam::1:role/l\nduration_seconds = 3600\n";
    let paths = paths(&dir, "", config);
    let text = err_text(chain(Some("short"), &env(&[]), &paths, &stub.url));
    assert!(
        text.contains("duration_seconds must be between 900 and 43200"),
        "{text}"
    );
    assert!(stub.requests().is_empty());
    chain(Some("long"), &env(&[]), &paths, &stub.url).expect("valid duration");
    assert_eq!(
        stub.requests()[0].param("DurationSeconds").as_deref(),
        Some("3600")
    );
}

#[test]
fn an_invalid_region_for_sts_is_refused_without_a_call() {
    let stub = serve(|_| (200, creds_xml("ASIA", "s", "t", 3600)));
    let dir = Scratch::new("region");
    let config = "[profile base]\naws_access_key_id = AKIABASE\naws_secret_access_key = s\n\
         [profile r]\nsource_profile = base\nrole_arn = arn:aws:iam::1:role/r\nregion = US_EAST\n";
    let text = err_text(chain(
        Some("r"),
        &env(&[]),
        &paths(&dir, "", config),
        &stub.url,
    ));
    assert!(text.contains("not a valid AWS region"), "{text}");
    assert!(stub.requests().is_empty());
}

#[test]
fn the_https_path_verifies_the_certificate_and_sends_the_request() {
    let (stub, trusted) = serve_tls(|_| (200, creds_xml("ASIATLS", "s", "t", 3600)));
    let dir = Scratch::new("tls");
    let token = dir.write("token", "tls-token");
    let get = env(&[
        (
            "AWS_WEB_IDENTITY_TOKEN_FILE",
            token.display().to_string().as_str(),
        ),
        ("AWS_ROLE_ARN", "arn:aws:iam::1:role/tls"),
    ]);
    let with_roots = Options {
        sts_endpoint: Some(stub.url.clone()),
        tls: Some(trusted),
        refresh_margin_secs: REFRESH_MARGIN_SECS,
        ..Options::default()
    };
    let loaded = load_with_options(None, &get, &no_files(), &no_run, &with_roots)
        .expect("the trusted certificate is accepted");
    assert_eq!(loaded.credentials.access_key_id, "ASIATLS");
    assert_eq!(
        stub.requests()[0].param("WebIdentityToken").as_deref(),
        Some("tls-token")
    );

    // The system roots do not trust the stub's self-signed certificate.
    let system = Options {
        sts_endpoint: Some(stub.url.clone()),
        tls: None,
        refresh_margin_secs: REFRESH_MARGIN_SECS,
        ..Options::default()
    };
    assert!(load_with_options(None, &get, &no_files(), &no_run, &system).is_err());
}
