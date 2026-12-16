use anyhow::Result;
use tokio_util::sync::CancellationToken;

use crate::{
    limits::{CallError, Retry, call},
    model::Kind,
};

use super::{Existing, OWNER, Service};

impl Service<'_> {
    pub(super) async fn confirm_absent(&self, name: &str) -> Result<(), CallError> {
        let arn = self.arn(name);
        match self.probe(name, false).await {
            Err(error) if error.is_missing() => Ok(()),
            Ok(_) => Err(CallError::AlreadyPresent { arn }),
            Err(error @ CallError::Foreign { .. }) => Err(error),
            Err(error) => Err(error),
        }
    }

    /// Proves the exact resource is present and tagged with this plan's owner.
    /// Absence is a missing-resource `CallError` (`is_missing`); a present
    /// resource owned by anything else is `CallError::Foreign`.
    pub(super) async fn probe(
        &self,
        name: &str,
        may_be_propagating: bool,
    ) -> Result<Existing, CallError> {
        self.probe_with(self.stop, name, may_be_propagating).await
    }

    pub(super) async fn probe_with(
        &self,
        stop: &CancellationToken,
        name: &str,
        may_be_propagating: bool,
    ) -> Result<Existing, CallError> {
        let arn = self.arn(name);
        let owned = match self.kind {
            Kind::Sfn => self.sfn_ownership(stop, &arn).await?,
            Kind::Lambda => self.lambda_ownership(stop, &arn).await?,
            Kind::Ddb => self.table_ownership(&arn, may_be_propagating).await?,
            Kind::Rules => call(
                self.stop,
                Some(&self.tags),
                "events:ListTagsForResource",
                Retry::Read,
                || {
                    self.aws
                        .rules
                        .list_tags_for_resource()
                        .resource_arn(&arn)
                        .send()
                },
            )
            .await
            .map(|out| {
                owns(
                    out.tags().iter().map(|tag| (tag.key(), tag.value())),
                    &self.plan.id,
                )
            })?,
        };
        owned.ok_or_else(|| CallError::Foreign { arn, owner: OWNER })
    }

    /// Like `probe`, but an absent resource is `None`. Foreign and other
    /// errors are returned unchanged.
    pub(super) async fn existing(
        &self,
        name: &str,
        may_be_propagating: bool,
    ) -> Result<Option<Existing>> {
        match self.probe(name, may_be_propagating).await {
            Ok(owned) => Ok(Some(owned)),
            Err(error) if error.is_missing() => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    async fn sfn_ownership(
        &self,
        stop: &CancellationToken,
        arn: &str,
    ) -> Result<Option<Existing>, CallError> {
        let out = call(
            stop,
            Some(&self.tags),
            "sfn:ListTagsForResource",
            Retry::Read,
            || {
                self.aws
                    .sfn
                    .list_tags_for_resource()
                    .resource_arn(arn)
                    .send()
            },
        )
        .await?;
        if out.tags().is_empty() {
            call(stop, None, "sfn:DescribeStateMachine", Retry::Read, || {
                self.aws
                    .sfn
                    .describe_state_machine()
                    .state_machine_arn(arn)
                    .send()
            })
            .await?;
            return Ok(None);
        }
        Ok(owns(
            out.tags()
                .iter()
                .filter_map(|tag| tag.key().zip(tag.value())),
            &self.plan.id,
        ))
    }

    async fn lambda_ownership(
        &self,
        stop: &CancellationToken,
        arn: &str,
    ) -> Result<Option<Existing>, CallError> {
        // GetFunction has a dedicated 100 rps budget, unlike ListTags. It
        // returns a code URL, which we neither access nor log.
        let out = call(
            stop,
            Some(&self.tags),
            "lambda:GetFunction",
            Retry::Read,
            || self.aws.lambda.get_function().function_name(arn).send(),
        )
        .await?;
        let owned = out.tags_error().is_none()
            && out.tags().and_then(|tags| tags.get(OWNER)) == Some(&self.plan.id);
        Ok(owned.then(|| {
            if out
                .concurrency()
                .and_then(|item| item.reserved_concurrent_executions())
                == Some(0)
            {
                Existing::LambdaBlocked
            } else {
                Existing::Owned
            }
        }))
    }

    async fn table_ownership(
        &self,
        arn: &str,
        may_be_propagating: bool,
    ) -> Result<Option<Existing>, CallError> {
        // DynamoDB allows at most 50 tags on a table, but exposes pagination.
        // A listed or recently created table can still be inactive for tag reads.
        let retry = if may_be_propagating {
            Retry::SettlingTableTags
        } else {
            Retry::Read
        };
        let mut token = None;
        for _ in 0..50 {
            let output = call(
                self.stop,
                Some(&self.tags),
                "dynamodb:ListTagsOfResource",
                retry,
                || {
                    self.aws
                        .ddb
                        .list_tags_of_resource()
                        .resource_arn(arn)
                        .set_next_token(token.clone())
                        .send()
                },
            )
            .await?;
            if let Some(owned) = owns(
                output.tags().iter().map(|tag| (tag.key(), tag.value())),
                &self.plan.id,
            ) {
                return Ok(Some(owned));
            }
            match output.next_token() {
                Some(next) if !next.is_empty() && Some(next) != token.as_deref() => {
                    token = Some(next.to_owned())
                }
                _ => return Ok(None),
            }
        }
        Ok(None)
    }
}

fn owns<'a>(tags: impl Iterator<Item = (&'a str, &'a str)>, id: &str) -> Option<Existing> {
    tags.into_iter()
        .any(|(key, value)| key == OWNER && value == id)
        .then_some(Existing::Owned)
}
