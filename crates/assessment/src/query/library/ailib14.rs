use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

#[path = "ailib14_core.rs"]
mod ailib14_core;

pub use super::{InventoryPack as TopicsPack, Question as TopicsQuestion};

pub const SUBJECT: Subject = Subject::Topics;

pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

pub const QUESTIONS: [Question; ailib14_core::QUESTION_COUNT] = Question::ALL;

#[must_use]
pub const fn query_id(question: Question) -> u32 {
    match question {
        Question::Identifiers => ailib14_core::IDENTIFIERS_ID,
        Question::CountByAccount => ailib14_core::COUNT_BY_ACCOUNT_ID,
        Question::CountByRegion => ailib14_core::COUNT_BY_REGION_ID,
        Question::ByState => ailib14_core::BY_STATE_ID,
        Question::MissingDetails => ailib14_core::MISSING_DETAILS_ID,
    }
}

const _: () = assert!(SUBJECT.pack_number() == ailib14_core::PACK_NUMBER);
const _: () = assert!(Question::Identifiers.id_value(SUBJECT) == query_id(Question::Identifiers));
const _: () =
    assert!(Question::CountByAccount.id_value(SUBJECT) == query_id(Question::CountByAccount));
const _: () =
    assert!(Question::CountByRegion.id_value(SUBJECT) == query_id(Question::CountByRegion));
const _: () = assert!(Question::ByState.id_value(SUBJECT) == query_id(Question::ByState));
const _: () =
    assert!(Question::MissingDetails.id_value(SUBJECT) == query_id(Question::MissingDetails));

pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
