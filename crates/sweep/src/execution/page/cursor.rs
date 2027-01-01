mod fields;
mod last_item;
mod resume;
#[cfg(test)]
mod tests;
mod tokens;
use fields::{encode, token_digest};
use inventory_core::{
    catalog::runtime::{PagePlan, TokenBinding, TokenPlacement, TokenSelection, TokenType},
    inventory::sweep_cursor::{CURRENT, MAX_CURSOR, MAX_TOKEN_RECORD, PAGES, PARTIAL},
    record::{Exclusions, FieldId, Key, Record, Value, ValueRef},
};

use crate::input::empty_record;
use crate::{SweepError, input};

#[derive(Default)]
pub(crate) struct Cursor {
    pub pages: u32,
    pub current: Option<Record>,
    pub partial: bool,
}

pub(crate) struct Advance {
    pub cursor: Record,
    pub continuation_digest: Option<[u8; 32]>,
}

impl Cursor {
    pub(crate) fn decode(token: Option<&[u8]>) -> Result<Self, SweepError> {
        token.map_or_else(|| Ok(Self::default()), resume::decode)
    }

    pub(crate) fn request_fields(
        &self,
        plan: &PagePlan,
    ) -> Result<Vec<input::InputField>, SweepError> {
        self.current.as_ref().map_or_else(
            || Ok(Vec::new()),
            |current| resume::request_fields(plan, current),
        )
    }

    pub(crate) fn next(
        self,
        plan: &PagePlan,
        response: &Record,
        headers: &http::HeaderMap,
        limit: u32,
    ) -> Result<Option<Advance>, SweepError> {
        let Some(request) = tokens::request_record(plan, response, headers)? else {
            return Ok(None);
        };
        self.advance(request, limit).map(Some)
    }

    fn advance(self, request: Record, limit: u32) -> Result<Advance, SweepError> {
        let pages = self
            .pages
            .checked_add(1)
            .ok_or(SweepError::Operation("pagination page counter overflow"))?;
        let partial = pages >= limit || request.as_bytes().len() > MAX_TOKEN_RECORD;
        let continuation_digest = Some(token_digest(&request)?);
        let current = if partial { empty_record()? } else { request };
        let cursor = encode(pages, current.as_bytes(), partial)?;
        if cursor.as_bytes().len() > MAX_CURSOR {
            return Err(SweepError::Operation(
                "pagination checkpoint exceeds durable cursor bound",
            ));
        }
        Ok(Advance {
            cursor,
            continuation_digest,
        })
    }
}
