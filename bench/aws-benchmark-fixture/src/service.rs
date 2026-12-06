mod inventory;
mod ownership;

use std::io::{Cursor, Write};

use anyhow::{Result, bail, ensure};
use aws_sdk_dynamodb::types::{
    AttributeDefinition, BillingMode, KeySchemaElement, KeyType, ScalarAttributeType,
};
use aws_sdk_lambda::{
    primitives::Blob,
    types::{FunctionCode, Runtime},
};
use tokio_util::sync::CancellationToken;
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{
    aws::Aws,
    limits::{CallError, Rate, Retry, call, call_guarded},
    model::{Kind, Manifest},
};

const OWNER: &str = "InventoryBenchmark";
const EVENT_BUS: &str = "default";
const SFN_DEFINITION: &str = r#"{"StartAt":"Done","States":{"Done":{"Type":"Succeed"}}}"#;
const LAMBDA_SOURCE: &[u8] = b"def handler(event, context):\n    return None\n";

pub(crate) struct Quotas {
    pub(crate) sfn_write_rps: u32,
    pub(crate) sfn_write_burst: u32,
    pub(crate) sfn_tag_rps: u32,
    pub(crate) sfn_tag_burst: u32,
}

pub(crate) enum DeleteOutcome {
    Acknowledged,
    InitialNotFound,
    AlreadyAbsent,
}

pub(crate) struct Service<'a> {
    kind: Kind,
    aws: &'a Aws,
    plan: &'a Manifest,
    stop: &'a CancellationToken,
    write: Option<Rate>,
    tags: Rate,
    sfn_list: Rate,
    lambda_zip: Option<Blob>,
}

impl<'a> Service<'a> {
    pub(crate) fn new(
        kind: Kind,
        aws: &'a Aws,
        plan: &'a Manifest,
        stop: &'a CancellationToken,
        quotas: &Quotas,
    ) -> Result<Self> {
        let (write, tags) = match kind {
            Kind::Sfn => (
                Some(Rate::new(quotas.sfn_write_rps, quotas.sfn_write_burst)),
                Rate::new(quotas.sfn_tag_rps, quotas.sfn_tag_burst),
            ),
            Kind::Lambda => (Some(Rate::new(15, 1)), Rate::new(100, 1)),
            Kind::Ddb => (None, Rate::new(10, 1)),
            Kind::Rules => (Some(Rate::new(50, 1)), Rate::new(50, 1)),
        };
        Ok(Self {
            kind,
            aws,
            plan,
            stop,
            write,
            tags,
            sfn_list: Rate::new(5, 100),
            lambda_zip: (kind == Kind::Lambda).then(lambda_package).transpose()?,
        })
    }

    pub(crate) async fn apply(
        &self,
        name: &str,
        may_be_propagating: bool,
        recovering: bool,
    ) -> Result<()> {
        // PutRule is an upsert, unlike CreateTable and CreateFunction. Always
        // probe its exact ARN before writing, even if ListRules didn't show it.
        let existing = if may_be_propagating || recovering || self.kind == Kind::Rules {
            self.existing(name, may_be_propagating).await?
        } else {
            None
        };
        if existing.is_none() {
            self.create(name).await?;
            // Success requires proof of ownership, not just a returned create call.
            if matches!(self.kind, Kind::Sfn | Kind::Rules)
                && self.existing(name, false).await?.is_none()
            {
                bail!(
                    "{} was not visible after create; rerun apply to reconcile",
                    self.arn(name)
                );
            }
        }
        if self.kind == Kind::Lambda && existing != Some(Existing::LambdaBlocked) {
            // Finish securing an acknowledged create even if intake stopped
            // while AWS was creating the function.
            let finish_create = CancellationToken::new();
            let stop = if existing.is_none() {
                &finish_create
            } else {
                self.stop
            };
            self.block_invocation(name, stop).await?;
        }
        Ok(())
    }

    pub(crate) async fn destroy(
        &self,
        name: &str,
        may_be_propagating: bool,
        before_delete: impl AsyncFnOnce() -> Result<()>,
    ) -> Result<DeleteOutcome> {
        if self.existing(name, may_be_propagating).await?.is_none() {
            return Ok(DeleteOutcome::InitialNotFound);
        }
        // Keep the create's checkpoint until ownership is confirmed and a delete can be sent.
        before_delete().await?;
        let result = match self.kind {
            Kind::Sfn => {
                let arn = self.arn(name);
                call_guarded(
                    self.stop,
                    self.write.as_ref(),
                    "sfn:DeleteStateMachine",
                    Retry::Write,
                    || self.confirm_owned(name, may_be_propagating),
                    || {
                        self.aws
                            .sfn
                            .delete_state_machine()
                            .state_machine_arn(&arn)
                            .send()
                    },
                )
                .await
                .map(|_| ())
            }
            Kind::Lambda => {
                let arn = self.arn(name);
                call_guarded(
                    self.stop,
                    self.write.as_ref(),
                    "lambda:DeleteFunction",
                    Retry::Write,
                    || self.confirm_owned(name, may_be_propagating),
                    || self.aws.lambda.delete_function().function_name(&arn).send(),
                )
                .await
                .map(|_| ())
            }
            Kind::Ddb => call_guarded(
                self.stop,
                None,
                "dynamodb:DeleteTable",
                Retry::TableWrite,
                || self.confirm_owned(name, may_be_propagating),
                || self.aws.ddb.delete_table().table_name(name).send(),
            )
            .await
            .map(|_| ()),
            Kind::Rules => call_guarded(
                self.stop,
                self.write.as_ref(),
                "events:DeleteRule",
                Retry::Write,
                || self.confirm_owned(name, may_be_propagating),
                || {
                    self.aws
                        .rules
                        .delete_rule()
                        .name(name)
                        .event_bus_name(EVENT_BUS)
                        .send()
                },
            )
            .await
            .map(|_| ()),
        };
        match result {
            Ok(()) => Ok(DeleteOutcome::Acknowledged),
            Err(error) if error.is_missing() => Ok(DeleteOutcome::AlreadyAbsent),
            Err(error) => Err(error.into()),
        }
    }

    fn arn(&self, name: &str) -> String {
        let (service, prefix) = match self.kind {
            Kind::Sfn => ("states", "stateMachine:"),
            Kind::Lambda => ("lambda", "function:"),
            Kind::Ddb => ("dynamodb", "table/"),
            Kind::Rules => ("events", "rule/"),
        };
        format!(
            "arn:aws:{service}:{}:{}:{prefix}{name}",
            self.plan.region, self.plan.account
        )
    }

    /// Re-proves ownership for one destructive attempt. It runs after pacing and
    /// immediately before each send, so a retry never deletes on an older probe.
    async fn confirm_owned(&self, name: &str, may_be_propagating: bool) -> Result<(), CallError> {
        self.probe(name, may_be_propagating).await.map(|_| ())
    }

    async fn confirm_owned_with(
        &self,
        stop: &CancellationToken,
        name: &str,
        may_be_propagating: bool,
    ) -> Result<(), CallError> {
        self.probe_with(stop, name, may_be_propagating)
            .await
            .map(|_| ())
    }

    async fn create(&self, name: &str) -> Result<()> {
        match self.kind {
            Kind::Sfn => self.create_sfn(name).await,
            Kind::Lambda => self.create_lambda(name).await,
            Kind::Ddb => self.create_table(name).await,
            Kind::Rules => self.create_rule(name).await,
        }
    }

    async fn create_sfn(&self, name: &str) -> Result<()> {
        use aws_sdk_sfn::types::{StateMachineType, Tag};
        let role = self
            .plan
            .role(Kind::Sfn)
            .ok_or_else(|| anyhow::anyhow!("missing Step Functions execution role"))?;
        let tag = Tag::builder().key(OWNER).value(&self.plan.id).build();
        let created = call(
            self.stop,
            self.write.as_ref(),
            "sfn:CreateStateMachine",
            Retry::Write,
            || {
                self.aws
                    .sfn
                    .create_state_machine()
                    .name(name)
                    .role_arn(role)
                    .definition(SFN_DEFINITION)
                    .r#type(StateMachineType::Standard)
                    .tags(tag.clone())
                    .send()
            },
        )
        .await;
        match created {
            Ok(_) => Ok(()),
            // Same-name state machine already present: apply's post-create probe
            // decides whether it is ours or foreign.
            Err(error) if error.is_code("StateMachineAlreadyExists") => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    async fn create_lambda(&self, name: &str) -> Result<()> {
        let role = self
            .plan
            .role(Kind::Lambda)
            .ok_or_else(|| anyhow::anyhow!("missing Lambda execution role"))?;
        let zip = self
            .lambda_zip
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("missing Lambda package"))?;
        call(
            self.stop,
            self.write.as_ref(),
            "lambda:CreateFunction",
            Retry::Write,
            || {
                self.aws
                    .lambda
                    .create_function()
                    .function_name(name)
                    .role(role)
                    .runtime(Runtime::Python313)
                    .handler("index.handler")
                    .code(FunctionCode::builder().zip_file(zip.clone()).build())
                    .tags(OWNER, &self.plan.id)
                    .send()
            },
        )
        .await?;
        Ok(())
    }

    async fn block_invocation(&self, name: &str, stop: &CancellationToken) -> Result<()> {
        let arn = self.arn(name);
        let output = call_guarded(
            stop,
            self.write.as_ref(),
            "lambda:PutFunctionConcurrency",
            Retry::LambdaConcurrency,
            || self.confirm_owned_with(stop, name, false),
            || {
                self.aws
                    .lambda
                    .put_function_concurrency()
                    .function_name(&arn)
                    .reserved_concurrent_executions(0)
                    .send()
            },
        )
        .await?;
        ensure!(
            output.reserved_concurrent_executions() == Some(0),
            "Lambda did not confirm zero reserved concurrency"
        );
        Ok(())
    }

    async fn create_table(&self, name: &str) -> Result<()> {
        let key = KeySchemaElement::builder()
            .attribute_name("id")
            .key_type(KeyType::Hash)
            .build()?;
        let attribute = AttributeDefinition::builder()
            .attribute_name("id")
            .attribute_type(ScalarAttributeType::S)
            .build()?;
        let tag = aws_sdk_dynamodb::types::Tag::builder()
            .key(OWNER)
            .value(&self.plan.id)
            .build()?;
        call(
            self.stop,
            None,
            "dynamodb:CreateTable",
            Retry::TableWrite,
            || {
                self.aws
                    .ddb
                    .create_table()
                    .table_name(name)
                    .billing_mode(BillingMode::PayPerRequest)
                    .key_schema(key.clone())
                    .attribute_definitions(attribute.clone())
                    .tags(tag.clone())
                    .send()
            },
        )
        .await?;
        Ok(())
    }

    async fn create_rule(&self, name: &str) -> Result<()> {
        use aws_sdk_eventbridge::types::{RuleState, Tag};
        let tag = Tag::builder().key(OWNER).value(&self.plan.id).build()?;
        let pattern = format!(r#"{{"source":["{name}"]}}"#);
        call_guarded(
            self.stop,
            self.write.as_ref(),
            "events:PutRule",
            Retry::Write,
            || self.confirm_absent(name),
            || {
                self.aws
                    .rules
                    .put_rule()
                    .name(name)
                    .event_bus_name(EVENT_BUS)
                    .state(RuleState::Disabled)
                    .event_pattern(&pattern)
                    .tags(tag.clone())
                    .send()
            },
        )
        .await?;

        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Existing {
    Owned,
    LambdaBlocked,
}

fn lambda_package() -> Result<Blob> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive.start_file(
        "index.py",
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )?;
    archive.write_all(LAMBDA_SOURCE)?;
    Ok(Blob::new(archive.finish()?.into_inner()))
}
