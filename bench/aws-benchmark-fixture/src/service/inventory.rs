use std::collections::HashSet;

use anyhow::{Result, bail, ensure};

use crate::{
    limits::{Retry, call},
    model::Kind,
};

use super::Service;

const MAX_PAGES: usize = 10_000;

impl Service<'_> {
    pub(crate) async fn inventory(&self) -> Result<HashSet<String>> {
        let prefix = format!("{}-{}-", self.plan.id, self.kind.label());
        let mut names = HashSet::with_capacity(self.plan.count(self.kind));
        let mut token = None;
        for _ in 0..MAX_PAGES {
            let next = self.page(&prefix, &mut names, &token).await?;
            let Some(next) = next.filter(|value| !value.is_empty()) else {
                return Ok(names);
            };
            ensure!(
                Some(&next) != token.as_ref(),
                "{} listing returned the same continuation token",
                self.kind
            );
            token = Some(next);
        }
        bail!("{} listing exceeded {MAX_PAGES} pages", self.kind)
    }

    async fn page(
        &self,
        prefix: &str,
        names: &mut HashSet<String>,
        token: &Option<String>,
    ) -> Result<Option<String>> {
        let next = match self.kind {
            Kind::Sfn => {
                let out = call(
                    self.stop,
                    Some(&self.sfn_list),
                    "sfn:ListStateMachines",
                    Retry::Read,
                    || {
                        self.aws
                            .sfn
                            .list_state_machines()
                            .max_results(1_000)
                            .set_next_token(token.clone())
                            .send()
                    },
                )
                .await?;
                keep(names, prefix, out.state_machines().iter().map(|r| r.name()));
                out.next_token().map(str::to_owned)
            }
            Kind::Lambda => {
                let out = call(
                    self.stop,
                    self.write.as_ref(),
                    "lambda:ListFunctions",
                    Retry::Read,
                    || {
                        self.aws
                            .lambda
                            .list_functions()
                            .max_items(50)
                            .set_marker(token.clone())
                            .send()
                    },
                )
                .await?;
                keep(
                    names,
                    prefix,
                    out.functions().iter().filter_map(|r| r.function_name()),
                );
                out.next_marker().map(str::to_owned)
            }
            Kind::Ddb => {
                let out = call(self.stop, None, "dynamodb:ListTables", Retry::Read, || {
                    self.aws
                        .ddb
                        .list_tables()
                        .limit(100)
                        .set_exclusive_start_table_name(token.clone())
                        .send()
                })
                .await?;
                keep(names, prefix, out.table_names().iter().map(String::as_str));
                out.last_evaluated_table_name().map(str::to_owned)
            }
            Kind::Rules => {
                let out = call(
                    self.stop,
                    self.write.as_ref(),
                    "events:ListRules",
                    Retry::Read,
                    || {
                        self.aws
                            .rules
                            .list_rules()
                            .name_prefix(prefix)
                            .limit(100)
                            .set_next_token(token.clone())
                            .send()
                    },
                )
                .await?;
                keep(names, prefix, out.rules().iter().filter_map(|r| r.name()));
                out.next_token().map(str::to_owned)
            }
        };
        Ok(next)
    }
}

fn keep<'a>(names: &mut HashSet<String>, prefix: &str, page: impl Iterator<Item = &'a str>) {
    names.extend(
        page.filter(|name| name.starts_with(prefix))
            .map(str::to_owned),
    );
}
