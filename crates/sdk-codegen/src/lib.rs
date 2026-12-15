mod discovery;
pub mod exceptions;
pub mod model;
mod sdk_names;
mod sdk_source;
pub mod source_layout;

pub mod dispatch;
pub mod inputs;
pub mod outputs;

pub use model::{
    CodegenError, FieldModel, InputShape, ModelError, OperationModel, OutputShape, ServiceModel,
    ShapeModel, ShapeRef,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedFile {
    pub path: std::path::PathBuf,
    pub contents: String,
}
