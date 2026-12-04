//! Credential loading: environment keys, then shared-config profiles with static
//! keys or `credential_process`. Values are never printed; errors name only
//! files, profiles and keys.

use crate::{Error, Result};
use fastpath::sigv4::Credentials;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Shared config files larger than this are refused.
const MAX_FILE: u64 = 1 << 20;
/// How long a `credential_process` may run before the sweep gives up on it.
const PROCESS_TIMEOUT: Duration = Duration::from_secs(30);
/// A `credential_process` answer larger than this is refused.
const MAX_PROCESS_OUTPUT: usize = 64 << 10;

/// Where the credentials came from, for the report. Never contains a secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Environment,
    Profile(String),
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Environment => write!(f, "environment"),
            Source::Profile(p) => write!(f, "profile {p}"),
        }
    }
}

pub struct Loaded {
    pub credentials: Credentials,
    pub source: Source,
}

/// Shared credential and config file locations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    pub credentials: Option<PathBuf>,
    pub config: Option<PathBuf>,
}

impl Paths {
    /// `AWS_SHARED_CREDENTIALS_FILE` and `AWS_CONFIG_FILE`, else `~/.aws/{credentials,config}`.
    pub fn from_env(get: &impl Fn(&str) -> Option<String>) -> Self {
        let home = get("HOME").map(|h| Path::new(&h).join(".aws"));
        let pick = |var: &str, file: &str| {
            get(var)
                .map(PathBuf::from)
                .or_else(|| home.as_ref().map(|h| h.join(file)))
        };
        Self {
            credentials: pick("AWS_SHARED_CREDENTIALS_FILE", "credentials"),
            config: pick("AWS_CONFIG_FILE", "config"),
        }
    }
}

/// Load credentials from the process environment and the shared files.
pub fn load(profile: Option<&str>) -> Result<Loaded> {
    let get = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let paths = Paths::from_env(&get);
    load_with(profile, &get, &paths, &run_process)
}

/// Same as [`load`] with the environment, files and process runner injected.
pub fn load_with(
    profile: Option<&str>,
    get: &impl Fn(&str) -> Option<String>,
    paths: &Paths,
    run: &impl Fn(&[String]) -> Result<String>,
) -> Result<Loaded> {
    if let Some(name) = profile {
        return from_profile(name, paths, run);
    }
    if let Some(keys) = env_keys(get)? {
        return Ok(Loaded {
            credentials: keys,
            source: Source::Environment,
        });
    }
    let name = get("AWS_PROFILE").unwrap_or_else(|| "default".to_owned());
    from_profile(&name, paths, run)
}

fn env_keys(get: &impl Fn(&str) -> Option<String>) -> Result<Option<Credentials>> {
    let access = get("AWS_ACCESS_KEY_ID");
    let secret = get("AWS_SECRET_ACCESS_KEY");
    match (access, secret) {
        (None, None) => Ok(None),
        (Some(access_key_id), Some(secret_access_key)) => Ok(Some(Credentials {
            access_key_id,
            secret_access_key,
            session_token: get("AWS_SESSION_TOKEN"),
        })),
        (Some(_), None) => Err(Error::Credentials(
            "AWS_ACCESS_KEY_ID is set but AWS_SECRET_ACCESS_KEY is not".into(),
        )),
        (None, Some(_)) => Err(Error::Credentials(
            "AWS_SECRET_ACCESS_KEY is set but AWS_ACCESS_KEY_ID is not".into(),
        )),
    }
}

fn from_profile(
    name: &str,
    paths: &Paths,
    run: &impl Fn(&[String]) -> Result<String>,
) -> Result<Loaded> {
    let creds_ini = read_ini(paths.credentials.as_deref())?;
    let config_ini = read_ini(paths.config.as_deref())?;
    let config_section = if name == "default" {
        "default".to_owned()
    } else {
        format!("profile {name}")
    };
    // Keys in the credentials file win over the config file for the same profile.
    let get = |key: &str| {
        creds_ini
            .get(name, key)
            .or_else(|| config_ini.get(&config_section, key))
    };
    let source = Source::Profile(name.to_owned());
    if let (Some(access), Some(secret)) = (get("aws_access_key_id"), get("aws_secret_access_key")) {
        return Ok(Loaded {
            credentials: Credentials {
                access_key_id: access.to_owned(),
                secret_access_key: secret.to_owned(),
                session_token: get("aws_session_token").map(str::to_owned),
            },
            source,
        });
    }
    if let Some(command) = get("credential_process") {
        let argv = split_command(command)?;
        let output = run(&argv).map_err(|e| {
            Error::Credentials(format!("credential_process of profile {name} failed: {e}"))
        })?;
        return Ok(Loaded {
            credentials: parse_process_output(&output, name)?,
            source,
        });
    }
    if ["role_arn", "sso_session", "source_profile"]
        .iter()
        .any(|k| get(k).is_some())
    {
        return Err(Error::Credentials(format!(
            "profile {name} uses assume-role or SSO, which fastsweep does not run; \
             add credential_process = aws configure export-credentials --profile {name} --format process"
        )));
    }
    Err(Error::Credentials(format!(
        "profile {name} has no aws_access_key_id/aws_secret_access_key or credential_process"
    )))
}

/// Parsed INI file: sections in file order, keys compared exactly.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Ini {
    sections: HashMap<String, HashMap<String, String>>,
}

impl Ini {
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections.get(section)?.get(key).map(String::as_str)
    }
}

/// Parses `[section]` headers and `key = value` lines. `#` and `;` start comments.
/// Keys before the first section are ignored. A repeated key keeps its first value.
pub fn parse_ini(text: &str) -> Ini {
    let mut ini = Ini::default();
    let mut current: Option<String> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let name = name.trim().to_owned();
            ini.sections.entry(name.clone()).or_default();
            current = Some(name);
            continue;
        }
        let (Some(section), Some((key, value))) = (&current, line.split_once('=')) else {
            continue;
        };
        let table = ini.sections.entry(section.clone()).or_default();
        table
            .entry(key.trim().to_owned())
            .or_insert_with(|| value.trim().to_owned());
    }
    ini
}

fn read_ini(path: Option<&Path>) -> Result<Ini> {
    let Some(path) = path else {
        return Ok(Ini::default());
    };
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Ini::default()),
        Err(e) => {
            return Err(Error::Credentials(format!(
                "cannot open {}: {}",
                path.display(),
                e.kind()
            )));
        }
    };
    let mut text = String::new();
    file.take(MAX_FILE + 1)
        .read_to_string(&mut text)
        .map_err(|e| Error::Credentials(format!("cannot read {}: {}", path.display(), e.kind())))?;
    if text.len() as u64 > MAX_FILE {
        return Err(Error::Credentials(format!(
            "{} is larger than 1 MiB",
            path.display()
        )));
    }
    Ok(parse_ini(&text))
}

/// Splits a `credential_process` command line: whitespace separates arguments,
/// single quotes keep text literally, double quotes allow `\"` and `\\`.
pub fn split_command(line: &str) -> Result<Vec<String>> {
    let mut argv = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if in_word {
                    argv.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => {
                            return Err(Error::Credentials(
                                "credential_process has an unterminated quote".into(),
                            ));
                        }
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\')) => word.push(c),
                            _ => {
                                return Err(Error::Credentials(
                                    "credential_process has a bad escape".into(),
                                ));
                            }
                        },
                        Some(c) => word.push(c),
                        None => {
                            return Err(Error::Credentials(
                                "credential_process has an unterminated quote".into(),
                            ));
                        }
                    }
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        argv.push(word);
    }
    if argv.is_empty() {
        return Err(Error::Credentials("credential_process is empty".into()));
    }
    Ok(argv)
}

/// Runs a `credential_process` argv directly (no shell) and returns its stdout.
/// Errors carry the exit status only, never the output.
fn run_process(argv: &[String]) -> Result<String> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Error::Credentials("credential_process is empty".into()))?;
    let child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| Error::Credentials(format!("cannot start {program}: {}", e.kind())))?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        // The receiver may already be gone after a timeout; nothing to report then.
        let _ = tx.send(child.wait_with_output());
    });
    let output = rx
        .recv_timeout(PROCESS_TIMEOUT)
        .map_err(|_| Error::Credentials(format!("{program} did not finish in 30 seconds")))?
        .map_err(|e| Error::Credentials(format!("{program} failed: {}", e.kind())))?;
    if !output.status.success() {
        return Err(Error::Credentials(format!(
            "{program} exited with {}",
            output.status
        )));
    }
    if output.stdout.len() > MAX_PROCESS_OUTPUT {
        return Err(Error::Credentials(format!(
            "{program} printed more than 64 KiB"
        )));
    }
    String::from_utf8(output.stdout)
        .map_err(|_| Error::Credentials(format!("{program} printed output that is not UTF-8")))
}

/// Parses the JSON a `credential_process` prints (`Version` 1, `AccessKeyId`,
/// `SecretAccessKey`, optional `SessionToken`, `Expiration`).
pub fn parse_process_output(text: &str, profile: &str) -> Result<Credentials> {
    let bad = || {
        Error::Credentials(format!(
            "credential_process of profile {profile} printed unusable JSON"
        ))
    };
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| bad())?;
    if value.get("Version").and_then(serde_json::Value::as_u64) != Some(1) {
        return Err(bad());
    }
    let field = |k: &str| {
        value
            .get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let access_key_id = field("AccessKeyId")
        .filter(|v| !v.is_empty())
        .ok_or_else(bad)?;
    let secret_access_key = field("SecretAccessKey")
        .filter(|v| !v.is_empty())
        .ok_or_else(bad)?;
    Ok(Credentials {
        access_key_id,
        secret_access_key,
        session_token: field("SessionToken").filter(|v| !v.is_empty()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch directory removed on drop. The name includes the pid and a counter.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir()
                .join(format!("fastsweep-creds-{}-{tag}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("scratch dir");
            Self(dir)
        }
        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, text).expect("write fixture");
            path
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| map.get(k).cloned()
    }

    fn no_process(_: &[String]) -> Result<String> {
        Err(Error::Credentials("unexpected process run".into()))
    }

    #[test]
    fn ini_parses_sections_comments_and_first_value() {
        let ini = parse_ini(
            "# top\nstray = 1\n[default]\nregion = us-east-1\n; note\nregion=eu\n[profile dev]\n aws_access_key_id =  AK \n",
        );
        assert_eq!(ini.get("default", "region"), Some("us-east-1"));
        assert_eq!(ini.get("profile dev", "aws_access_key_id"), Some("AK"));
        assert_eq!(ini.get("default", "stray"), None);
    }

    #[test]
    fn static_keys_come_from_the_credentials_file_for_a_named_profile() {
        let dir = Scratch::new("static");
        let creds = dir.write(
            "credentials",
            "[dev]\naws_access_key_id = AKIADEV\naws_secret_access_key = secretdev\naws_session_token = tok\n",
        );
        let config = dir.write("config", "[profile dev]\nregion = eu-west-1\n");
        let paths = Paths {
            credentials: Some(creds),
            config: Some(config),
        };
        let loaded = load_with(Some("dev"), &env(&[]), &paths, &no_process).unwrap();
        assert_eq!(loaded.credentials.access_key_id, "AKIADEV");
        assert_eq!(loaded.credentials.secret_access_key, "secretdev");
        assert_eq!(loaded.credentials.session_token.as_deref(), Some("tok"));
        assert_eq!(loaded.source, Source::Profile("dev".into()));
    }

    #[test]
    fn credentials_file_wins_over_config_for_the_same_profile() {
        let dir = Scratch::new("precedence");
        let creds = dir.write(
            "credentials",
            "[default]\naws_access_key_id = FROMFILE\naws_secret_access_key = s\n",
        );
        let config = dir.write(
            "config",
            "[default]\naws_access_key_id = FROMCONFIG\naws_secret_access_key = t\n",
        );
        let paths = Paths {
            credentials: Some(creds),
            config: Some(config),
        };
        let loaded = load_with(None, &env(&[]), &paths, &no_process).unwrap();
        assert_eq!(loaded.credentials.access_key_id, "FROMFILE");
    }

    #[test]
    fn environment_keys_beat_profiles_and_partial_keys_are_errors() {
        let paths = Paths {
            credentials: None,
            config: None,
        };
        let got = load_with(
            None,
            &env(&[
                ("AWS_ACCESS_KEY_ID", "AKIAENV"),
                ("AWS_SECRET_ACCESS_KEY", "s"),
                ("AWS_SESSION_TOKEN", "t"),
            ]),
            &paths,
            &no_process,
        )
        .unwrap();
        assert_eq!(got.source, Source::Environment);
        assert_eq!(got.credentials.session_token.as_deref(), Some("t"));
        let partial = load_with(
            None,
            &env(&[("AWS_ACCESS_KEY_ID", "AKIAENV")]),
            &paths,
            &no_process,
        );
        assert!(matches!(partial, Err(Error::Credentials(m)) if !m.contains("AKIAENV")));
    }

    #[test]
    fn aws_profile_selects_the_profile_when_no_environment_keys_are_set() {
        let dir = Scratch::new("awsprofile");
        let creds = dir.write(
            "credentials",
            "[ops]\naws_access_key_id = AKIAOPS\naws_secret_access_key = s\n",
        );
        let paths = Paths {
            credentials: Some(creds),
            config: None,
        };
        let loaded = load_with(None, &env(&[("AWS_PROFILE", "ops")]), &paths, &no_process).unwrap();
        assert_eq!(loaded.source, Source::Profile("ops".into()));
    }

    #[test]
    fn missing_profile_error_names_profile_but_no_key_material() {
        let dir = Scratch::new("missing");
        let creds = dir.write(
            "credentials",
            "[other]\naws_access_key_id = AKIASECRETLOOKING\naws_secret_access_key = hush\n",
        );
        let paths = Paths {
            credentials: Some(creds),
            config: None,
        };
        let err = load_with(Some("nope"), &env(&[]), &paths, &no_process)
            .err()
            .unwrap();
        let text = err.to_string();
        assert!(text.contains("nope"), "{text}");
        assert!(!text.contains("hush"), "{text}");
    }

    #[test]
    fn assume_role_and_sso_profiles_get_a_clear_error() {
        let dir = Scratch::new("assume");
        let config = dir.write(
            "config",
            "[profile role]\nrole_arn = arn:aws:iam::1:role/x\nsource_profile = base\n",
        );
        let paths = Paths {
            credentials: None,
            config: Some(config),
        };
        let err = load_with(Some("role"), &env(&[]), &paths, &no_process)
            .err()
            .unwrap();
        assert!(err.to_string().contains("credential_process"), "{err}");
    }

    #[test]
    fn oversized_shared_file_is_refused() {
        let dir = Scratch::new("big");
        let big = "# pad\n".repeat(300_000);
        let creds = dir.write("credentials", &big);
        let paths = Paths {
            credentials: Some(creds),
            config: None,
        };
        assert!(load_with(Some("x"), &env(&[]), &paths, &no_process).is_err());
    }

    #[test]
    fn credential_process_runs_and_its_json_is_parsed() {
        let dir = Scratch::new("process");
        let config = dir.write(
            "config",
            "[profile sso]\ncredential_process = printf '%s' '{\"Version\":1,\"AccessKeyId\":\"ASIAPROC\",\"SecretAccessKey\":\"sp\",\"SessionToken\":\"st\",\"Expiration\":\"2030-01-01T00:00:00Z\"}'\n",
        );
        let paths = Paths {
            credentials: None,
            config: Some(config),
        };
        let loaded = load_with(Some("sso"), &env(&[]), &paths, &run_process).unwrap();
        assert_eq!(loaded.credentials.access_key_id, "ASIAPROC");
        assert_eq!(loaded.credentials.session_token.as_deref(), Some("st"));
    }

    #[test]
    fn process_output_needs_version_one_and_both_keys() {
        let ok = parse_process_output(
            r#"{"Version":1,"AccessKeyId":"A","SecretAccessKey":"S"}"#,
            "p",
        )
        .unwrap();
        assert!(ok.session_token.is_none());
        assert!(
            parse_process_output(
                r#"{"Version":2,"AccessKeyId":"A","SecretAccessKey":"S"}"#,
                "p"
            )
            .is_err()
        );
        assert!(parse_process_output(r#"{"Version":1,"AccessKeyId":"A"}"#, "p").is_err());
        assert!(parse_process_output("not json", "p").is_err());
    }

    #[test]
    fn command_lines_split_like_a_shell_word_list() {
        assert_eq!(
            split_command("aws configure export-credentials --profile sso --format process")
                .unwrap(),
            [
                "aws",
                "configure",
                "export-credentials",
                "--profile",
                "sso",
                "--format",
                "process"
            ]
        );
        assert_eq!(
            split_command(r#"a 'b c' "d \"e\"" f"#).unwrap(),
            ["a", "b c", "d \"e\"", "f"]
        );
        assert_eq!(split_command("x ''").unwrap(), ["x", ""]);
        assert!(split_command("x 'open").is_err());
        assert!(split_command("   ").is_err());
    }

    #[test]
    fn paths_follow_environment_overrides_then_home() {
        let p = Paths::from_env(&env(&[
            ("HOME", "/home/u"),
            ("AWS_CONFIG_FILE", "/x/config"),
        ]));
        assert_eq!(
            p.credentials,
            Some(PathBuf::from("/home/u/.aws/credentials"))
        );
        assert_eq!(p.config, Some(PathBuf::from("/x/config")));
    }
}
