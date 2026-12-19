use crate::native::{NativeHeader, NativePageBudget, NativeReader, NativeSnapshot};
use inventory_core::inventory::ResourceKey;
use inventory_core::record::ContentHash;
use serde::{Deserialize, Serialize, Serializer};
use tokio_util::sync::CancellationToken;

use crate::error::cancel_read;
use crate::{Cursor, Query, QuerySpec, ReadError, StoredResource, cursor};

mod finish_delivery;

pub type ReaderOptions = crate::native::NativeReadOptions;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageBudget {
    pub max_rows: u16,
    pub max_bytes: usize,
}

impl Default for PageBudget {
    fn default() -> Self {
        Self {
            max_rows: 256,
            max_bytes: 1_048_576,
        }
    }
}

impl PageBudget {
    pub fn validate(self) -> Result<Self, ReadError> {
        self.native().validate()?;
        Ok(self)
    }
    pub(crate) fn native(self) -> NativePageBudget {
        NativePageBudget {
            max_rows: self.max_rows,
            max_bytes: self.max_bytes,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceHeader {
    pub key: ResourceKey,
    pub name: Option<String>,
    pub content_hash: ContentHash,
    pub first_seen_ms: i64,
    pub last_changed_ms: i64,
}

impl From<NativeHeader> for ResourceHeader {
    fn from(row: NativeHeader) -> Self {
        Self {
            key: row.key,
            name: row.name,
            content_hash: row.content_hash,
            first_seen_ms: row.first_seen_ms,
            last_changed_ms: row.last_changed_ms,
        }
    }
}

impl Serialize for ResourceHeader {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        crate::wire::header(self).serialize(serializer)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct HeaderPage {
    pub rows: Vec<ResourceHeader>,
    pub next: Option<Cursor>,
    pub retained_bytes: usize,
    pub contract: String,
}

pub struct Reader {
    pub(crate) native: NativeReader,
}

pub struct Snapshot {
    pub(crate) native: NativeSnapshot,
    query: Query,
    contract: String,
    nonce: String,
}

impl Reader {
    pub async fn open(url: &str, options: ReaderOptions) -> Result<Self, ReadError> {
        Ok(Self {
            native: NativeReader::open(url, options).await?,
        })
    }
    pub fn prepare(&self, spec: QuerySpec) -> Result<Query, ReadError> {
        Query::new(spec)
    }

    /// Return global latest-outcome counts and up to `limit` oldest observed scopes.
    pub async fn scope_freshness(
        &self,
        now_ms: i64,
        limit: usize,
        cancel: &CancellationToken,
    ) -> Result<crate::model::ScopeFreshnessReport, ReadError> {
        cancel_read(cancel, self.native.scope_freshness(now_ms, limit)).await
    }

    pub async fn scope_freshness_matching(
        &self,
        now_ms: i64,
        limit: usize,
        query: &crate::model::ScopeFreshnessQuery,
        cancel: &CancellationToken,
    ) -> Result<crate::model::ScopeFreshnessReport, ReadError> {
        cancel_read(
            cancel,
            self.native.scope_freshness_matching(now_ms, limit, query),
        )
        .await
    }

    /// Report observed history and pending work separately on one snapshot.
    pub async fn scope_coverage(
        &self,
        now_ms: i64,
        limit: usize,
        cancel: &CancellationToken,
    ) -> Result<crate::model::ScopeCoverageReport, ReadError> {
        cancel_read(cancel, self.native.scope_coverage(now_ms, limit)).await
    }

    pub async fn live_page(
        &self,
        query: &Query,
        after: Option<&Cursor>,
        budget: PageBudget,
        cancel: &CancellationToken,
    ) -> Result<HeaderPage, ReadError> {
        let mut snapshot = cancel_read(cancel, self.native.snapshot()).await?;
        let result = native_page(&mut snapshot, query, after, budget, None, cancel).await?;
        let finish = cancel_read(cancel, snapshot.finish()).await;
        finish_delivery::release(result, finish)
    }

    pub async fn snapshot(
        &self,
        query: &Query,
        cancel: &CancellationToken,
    ) -> Result<Snapshot, ReadError> {
        let native = cancel_read(cancel, self.native.snapshot()).await?;
        let contract = cursor::contract(native.contract());
        Ok(Snapshot {
            native,
            query: query.clone(),
            contract,
            nonce: uuid::Uuid::new_v4().to_string(),
        })
    }

    pub async fn detail(
        &self,
        query: &Query,
        key: &ResourceKey,
        max_bytes: usize,
        cancel: &CancellationToken,
    ) -> Result<Option<StoredResource>, ReadError> {
        let mut snapshot = self.snapshot(query, cancel).await?;
        let detail = snapshot.detail(key, max_bytes, cancel).await?;
        snapshot.finish(cancel).await?;
        Ok(detail)
    }

    pub async fn close(&self) {
        self.native.close().await;
    }
}

impl Snapshot {
    pub fn contract(&self) -> &str {
        &self.contract
    }
    pub fn catalog_digest(&self) -> String {
        base16ct::lower::encode_string(&self.native.contract().catalog_digest)
    }
    pub async fn page(
        &mut self,
        after: Option<&Cursor>,
        budget: PageBudget,
        cancel: &CancellationToken,
    ) -> Result<HeaderPage, ReadError> {
        native_page(
            &mut self.native,
            &self.query,
            after,
            budget,
            Some(&self.nonce),
            cancel,
        )
        .await
    }
    pub async fn detail(
        &mut self,
        key: &ResourceKey,
        max_bytes: usize,
        cancel: &CancellationToken,
    ) -> Result<Option<StoredResource>, ReadError> {
        cancel_read(
            cancel,
            self.native.detail(&self.query.filter, key, max_bytes),
        )
        .await
    }
    pub async fn finish(self, cancel: &CancellationToken) -> Result<(), ReadError> {
        cancel_read(cancel, self.native.finish()).await
    }
}

pub(crate) async fn native_page(
    native: &mut NativeSnapshot,
    query: &Query,
    after: Option<&Cursor>,
    budget: PageBudget,
    nonce: Option<&str>,
    cancel: &CancellationToken,
) -> Result<HeaderPage, ReadError> {
    budget.validate()?;
    let contract = cursor::contract(native.contract());
    let key = after
        .map(|cursor| cursor.after(query, &contract, nonce))
        .transpose()?;
    let page = cancel_read(
        cancel,
        native.page(&query.filter, key.as_ref(), budget.native()),
    )
    .await?;
    let next = page
        .next
        .as_ref()
        .map(|key| Cursor::new(query, &contract, nonce, key))
        .transpose()?;
    Ok(HeaderPage {
        rows: page.rows.into_iter().map(ResourceHeader::from).collect(),
        next,
        retained_bytes: page.retained_bytes,
        contract,
    })
}
