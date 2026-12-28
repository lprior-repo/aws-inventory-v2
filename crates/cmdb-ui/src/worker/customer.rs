use std::collections::HashSet;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    account: String,
    region: String,
    kind: String,
    id: String,
    key_manager: String,
}

fn valid_region(region: &str) -> bool {
    let Some((area, number)) = region.rsplit_once('-') else {
        return false;
    };
    let Some((prefix, location)) = area.split_once('-') else {
        return false;
    };
    prefix.len() == 2
        && prefix.bytes().all(|b| b.is_ascii_lowercase())
        && location
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase()))
        && number
            .parse::<u16>()
            .is_ok_and(|n| n > 0 && n.to_string() == number)
}

fn valid_key(id: &str) -> bool {
    if let Some(hex) = id.strip_prefix("mrk-") {
        return hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

pub(super) fn confirmed() -> Result<HashSet<[String; 4]>, String> {
    let Some(path) = std::env::var_os("CMDB_UI_CUSTOMER_KEYS") else {
        return Ok(HashSet::new());
    };
    let metadata = std::fs::symlink_metadata(&path)
        .map_err(|e| format!("Cannot inspect customer key evidence ({e})"))?;
    if !metadata.is_file() || metadata.len() > 1_048_576 {
        return Err("Invalid customer key evidence file".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err("Customer key evidence must be private".into());
        }
    }
    let bytes =
        std::fs::read(path).map_err(|e| format!("Cannot read customer key evidence ({e})"))?;
    let rows: Vec<Evidence> =
        serde_json::from_slice(&bytes).map_err(|_| "Malformed customer key evidence".to_owned())?;
    let mut keys = HashSet::new();
    for Evidence {
        account,
        region,
        kind,
        id,
        key_manager,
    } in rows
    {
        let prefix = format!("arn:aws:kms:{region}:{account}:key/");
        if key_manager != "CUSTOMER"
            || kind != "AWS::KMS::Key"
            || account.len() != 12
            || !account.bytes().all(|b| b.is_ascii_digit())
            || !valid_region(&region)
            || !id.strip_prefix(&prefix).is_some_and(valid_key)
            || !keys.insert([account, region, kind, id])
        {
            return Err("Invalid or duplicate customer key evidence".into());
        }
    }
    Ok(keys)
}
