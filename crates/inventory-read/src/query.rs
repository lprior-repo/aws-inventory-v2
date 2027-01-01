use crate::model::TagFilter;
use crate::native::NativeFilter;
use inventory_core::inventory::{AccountId, Kind, Region};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ReadError;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuerySpec {
    pub account: Option<String>,
    pub region: Option<String>,
    pub kind: Option<String>,
    pub text: Option<String>,
    pub tag: Option<TagSpec>,
    pub changed_since_ms: Option<i64>,
    pub changed_before_ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagSpec {
    pub key: String,
    pub value: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Query {
    pub(crate) filter: NativeFilter,
    spec: QuerySpec,
    fingerprint: String,
}

impl Query {
    pub fn new(mut spec: QuerySpec) -> Result<Self, ReadError> {
        if spec.text.as_ref().is_some_and(String::is_empty) {
            spec.text = None;
        }
        let filter = NativeFilter {
            account: spec
                .account
                .as_deref()
                .map(AccountId::parse)
                .transpose()
                .map_err(|_| ReadError::Query("account must contain twelve digits"))?,
            region: spec
                .region
                .as_deref()
                .map(Region::parse)
                .transpose()
                .map_err(|_| ReadError::Query("invalid region"))?,
            kind: spec
                .kind
                .as_deref()
                .map(Kind::parse)
                .transpose()
                .map_err(|_| ReadError::Query("invalid resource kind"))?,
            text: spec.text.take(),
            tag: spec.tag.take().map(|tag| TagFilter {
                key: tag.key,
                value: tag.value,
            }),
            changed_since_ms: spec.changed_since_ms,
            changed_before_ms: spec.changed_before_ms,
        };
        filter.validate()?;
        spec.text.clone_from(&filter.text);
        spec.tag = filter.tag.as_ref().map(|tag| TagSpec {
            key: tag.key.clone(),
            value: tag.value.clone(),
        });
        let bytes = serde_json::to_vec(&spec)?;
        let mut hash = Sha256::new();
        hash.update(b"inventory-read/query/v1\0");
        hash.update(bytes);
        Ok(Self {
            filter,
            spec,
            fingerprint: base16ct::lower::encode_string(&hash.finalize()),
        })
    }

    #[must_use]
    pub fn spec(&self) -> &QuerySpec {
        &self.spec
    }
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}
