use super::validate;
use anyhow::ensure;

const CREDENTIALS: &str =
    "[default]\naws_access_key_id=fixture-key\naws_secret_access_key=fixture-secret\n";
const ENDPOINT: &str = "https://127.0.0.1:47666";

#[test]
fn static_credentials_accept_normalized_profile_headers() -> anyhow::Result<()> {
    for heading in [
        "[default]",
        "[ default ]",
        "[profile default]",
        "[profile   default]",
    ] {
        ensure!(
            validate(
                CREDENTIALS,
                &format!("{heading}\nregion=us-east-1\nendpoint_url={ENDPOINT}\n"),
                "default",
                ENDPOINT
            )?,
            "normalized static profile was rejected: {heading}"
        );
    }
    Ok(())
}

#[test]
fn provider_chains_cannot_hide_in_either_selected_profile_file() -> anyhow::Result<()> {
    for key in [
        "role_arn",
        "source_profile",
        "credential_process",
        "credential_source",
        "sso_session",
        "sso_start_url",
        "web_identity_token_file",
    ] {
        let property = format!("{key}=forbidden\n");
        ensure!(
            !validate(&format!("{CREDENTIALS}{property}"), "", "default", ENDPOINT)?,
            "provider chain accepted from credentials: {property}"
        );
        ensure!(
            !validate(
                CREDENTIALS,
                &format!("[profile   default]\n{property}"),
                "default",
                ENDPOINT
            )?,
            "provider chain accepted from config: {property}"
        );
    }
    Ok(())
}

#[test]
fn ambiguous_or_malformed_profile_properties_fail_closed() {
    for config in [
        "[default]\n[profile default]\n",
        "[default]\nregion=us-east-1\nregion=us-west-2\n",
        "[default]\ncredential_process command\n",
        "[profile default\ncredential_process=command\n",
    ] {
        assert!(validate(CREDENTIALS, config, "default", ENDPOINT).is_err());
    }
}

#[test]
fn alternate_provider_or_endpoint_cannot_be_selected_accidentally() -> anyhow::Result<()> {
    ensure!(
        !validate(CREDENTIALS, "", "missing", ENDPOINT)?,
        "missing profile unexpectedly accepted"
    );
    ensure!(
        !validate(
            CREDENTIALS,
            "[default]\nendpoint_url=https://aws.amazon.com\n",
            "default",
            ENDPOINT
        )?,
        "alternate endpoint unexpectedly accepted"
    );
    ensure!(
        validate(
            CREDENTIALS,
            "[other]\ncredential_process=command\n",
            "default",
            ENDPOINT
        )?,
        "unselected profile affected selected profile"
    );
    Ok(())
}
