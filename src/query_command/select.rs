//! `Select` of the model: exact resolution over the bundled samples and the
//! library, then the request checks that need no database. Pure.

use super::decision::{self, Reason};
use inventory_assessment::query::{
    library::{Question, Subject},
    q07, q08,
};
use inventory_core::inventory::{AccountId, Region};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    /// A known name first, then a `Q`-prefixed canonical id.
    Cli,
    /// `query_id` only: a name is an invalid id.
    Mcp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Bundled(q07::QueryId),
    Library(Subject, Question),
}

/// The selectable queries, by name and id (102: 2 bundled + 100 library).
pub(crate) struct Directory<'a> {
    names: Vec<&'a str>,
    ids: Vec<u32>,
}

impl<'a> Directory<'a> {
    pub(crate) fn new(
        definitions: impl IntoIterator<Item = &'a q07::NamedQueryDefinition>,
    ) -> Self {
        let (names, ids) = definitions
            .into_iter()
            .map(|definition| (definition.name(), definition.id().get()))
            .unzip();
        Self { names, ids }
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.ids.len()
    }
}

/// The library question an id names, or `None` for any other id.
pub(crate) fn library_target(id: u32) -> Option<(Subject, Question)> {
    let (pack, ordinal) = decision::library_coordinates(id)?;
    let subject = Subject::ALL
        .into_iter()
        .find(|subject| subject.pack_number() == pack)?;
    let question = Question::ALL
        .into_iter()
        .find(|question| question.ordinal() == u32::from(ordinal))?;
    Some((subject, question))
}

fn target(id: q07::QueryId) -> Target {
    match library_target(id.get()) {
        Some((subject, question)) => Target::Library(subject, question),
        None => Target::Bundled(id),
    }
}

/// `resolve`: exactly the query the selector names, never a fallback.
pub(crate) fn resolve(
    surface: Surface,
    selector: &str,
    directory: &Directory<'_>,
) -> Result<Target, Reason> {
    let by_id = |id: q07::QueryId| {
        decision::position_of(&directory.ids, id.get())
            .map(|_| target(id))
            .ok_or(Reason::UnknownId)
    };
    match surface {
        Surface::Mcp => by_id(q08::parse_query_id(selector).map_err(|_| Reason::InvalidId)?),
        Surface::Cli => {
            let position = directory.names.iter().position(|name| *name == selector);
            match q08::classify_selector(selector, position.is_some()) {
                q08::SelectorDisposition::ResolvedByName => position
                    .and_then(|position| directory.ids.get(position))
                    .and_then(|id| q07::QueryId::new(*id).ok())
                    .map(target)
                    .ok_or(Reason::UnknownName),
                q08::SelectorDisposition::ResolvedById(id) => by_id(id),
                q08::SelectorDisposition::UnknownName => Err(Reason::UnknownName),
                q08::SelectorDisposition::InvalidId(_) => Err(Reason::InvalidId),
            }
        }
    }
}

/// The diagnostic a selection refusal prints: the words the bundled catalog
/// has always used for the same selector.
pub(crate) fn selection_message(reason: Reason, selector: &str) -> String {
    let detail = match reason {
        Reason::UnknownId => format!("unknown local query {selector}"),
        Reason::UnknownName => format!("unknown local query name {selector:?}"),
        Reason::InvalidId => match q08::parse_query_id(selector) {
            Err(error) => format!("query identifier has invalid syntax: {error}"),
            Ok(_) => "query identifier has invalid syntax".to_owned(),
        },
        other => other.as_str().to_owned(),
    };
    format!("query refused: {}: {detail}", reason.as_str())
}

/// A library request that passed every check needing no database.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LibraryRequest {
    pub subject: Subject,
    pub question: Question,
    pub account: Option<AccountId>,
    pub region: Option<Region>,
}

/// `check_request`: a database is required, and each filter given must
/// parse (an explicitly empty value is invalid; an absent one is `None`).
pub(crate) fn check_request(
    subject: Subject,
    question: Question,
    database_configured: bool,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<LibraryRequest, Reason> {
    if !database_configured {
        return Err(Reason::DatabaseRequired);
    }
    let account = account
        .map(AccountId::parse)
        .transpose()
        .map_err(|_| Reason::InvalidFilter)?;
    let region = region
        .map(Region::parse)
        .transpose()
        .map_err(|_| Reason::InvalidFilter)?;
    Ok(LibraryRequest {
        subject,
        question,
        account,
        region,
    })
}

#[cfg(test)]
mod tests;
