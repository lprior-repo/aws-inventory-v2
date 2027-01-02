use inventory_assessment::query::library::capture_decision::{self, Reason};
use inventory_assessment::query::{
    library::{Question, Subject},
    q07, q08,
};
use inventory_core::inventory::{AccountId, Region};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Cli,
    Mcp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Bundled(q07::QueryId),
    Library(Subject, Question),
}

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

pub(crate) fn library_target(id: u32) -> Option<(Subject, Question)> {
    let (pack, ordinal) = capture_decision::library_coordinates(id)?;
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

pub(crate) fn resolve(
    surface: Surface,
    selector: &str,
    directory: &Directory<'_>,
) -> Result<Target, Reason> {
    let by_id = |id: q07::QueryId| {
        capture_decision::position_of(&directory.ids, id.get())
            .map(|_| target(id))
            .ok_or(Reason::UnknownId)
    };
    match surface {
        Surface::Mcp => by_id(q08::parse_query_id(selector).map_err(|_| Reason::InvalidId)?),
        Surface::Cli => {
            let position = directory.names.iter().position(|name| *name == selector);
            match q08::classify_selector(selector, position.is_some()) {
                q08::SelectorDisposition::ResolvedByName => position
                    .and_then(|item_position| directory.ids.get(item_position))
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

pub(crate) fn selection_message(reason: Reason, selector: &str) -> String {
    let detail = match reason {
        Reason::UnknownId => format!("unknown local query {selector}"),
        Reason::UnknownName => format!("unknown local query name {selector:?}"),
        Reason::InvalidId => match q08::parse_query_id(selector) {
            Err(error) => format!("query identifier has invalid syntax: {error}"),
            Ok(_) => "query identifier has invalid syntax".to_owned(),
        },
        Reason::DatabaseRequired
        | Reason::InvalidFilter
        | Reason::UnsupportedSchema
        | Reason::DbUnavailable
        | Reason::CatalogMismatch
        | Reason::TooManyScopes
        | Reason::NotSwept
        | Reason::CoverageIncomplete
        | Reason::SnapshotExpired
        | Reason::TooManyRows
        | Reason::TooLarge
        | Reason::Timeout
        | Reason::ResultTooLarge
        | Reason::Rejected
        | Reason::Unavailable
        | Reason::Cancelled
        | Reason::InvalidStoredData
        | Reason::NoCatalog
        | Reason::UnreadableCatalog => String::from(reason.as_str()),
    };
    format!("query refused: {}: {detail}", reason.as_str())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LibraryRequest {
    pub subject: Subject,
    pub question: Question,
    pub account: Option<AccountId>,
    pub region: Option<Region>,
}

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
    let inner_account = account
        .map(AccountId::parse)
        .transpose()
        .map_err(|_| Reason::InvalidFilter)?;
    let inner_region = region
        .map(Region::parse)
        .transpose()
        .map_err(|_| Reason::InvalidFilter)?;
    Ok(LibraryRequest {
        subject,
        question,
        account: inner_account,
        region: inner_region,
    })
}

#[cfg(test)]
mod tests;
