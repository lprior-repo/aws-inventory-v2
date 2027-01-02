use super::{
    Binding, BranchRef, ContextSource, MemberPath, OperationName, OperationRef,
    RuntimeCatalogCompileError, Value, binding_alternatives, binding_record, branch_binding,
    encode, nulls, operation_binding, path_error, selected_path, selection,
};
use crate::overlay::{ArnResourceKind, UrlResourceKind};
use crate::runtime_catalog::ServiceIndex;

pub(super) fn encode(
    service: &str,
    target: &MemberPath,
    binding: &Binding,
    services: &ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    Encoder {
        service,
        target,
        services,
    }
    .encode(binding)
}

struct Encoder<'a, 'catalog> {
    service: &'a str,
    target: &'a MemberPath,
    services: &'a ServiceIndex<'catalog>,
}

impl Encoder<'_, '_> {
    fn encode(&self, binding: &Binding) -> Result<Value, RuntimeCatalogCompileError> {
        match binding {
            Binding::Account => self.constant(0),
            Binding::AccountList => self.constant(14),
            Binding::Region => self.constant(1),
            Binding::RegionList => self.constant(11),
            Binding::FromAny(alternatives) => {
                binding_alternatives::encode(self.service, self.target, alternatives, self.services)
            }
            Binding::From { operation, path } => self.operation(self.service, operation, path, 4),
            Binding::FromService {
                service,
                operation,
                path,
            } => self.operation(service, operation, path, 4),
            Binding::Context {
                operation,
                source,
                path,
            } => {
                let tag = selection::source_tag(*source);
                self.operation(self.service, operation, path, tag)
            }
            Binding::FromBranch {
                operation,
                branch,
                path,
            } => self.branch(operation, branch, ContextSource::SelectedItem, path),
            Binding::ContextFromBranch {
                operation,
                branch,
                source,
                path,
            } => self.branch(operation, branch, *source, path),
            Binding::FromArn {
                operation,
                path,
                arn_service,
                resource_kind,
            } => self.arn(operation, path, arn_service, *resource_kind),
            Binding::FromUrl {
                operation,
                path,
                resource_kind,
            } => self.url(operation, path, *resource_kind),
            Binding::Transformed { .. } => Err(path_error(self.target)),
        }
    }

    fn constant(&self, tag: i64) -> Result<Value, RuntimeCatalogCompileError> {
        binding_record(self.target, tag, nulls(), self.services)
    }

    fn operation(
        &self,
        service: &str,
        operation: &OperationName,
        path: &MemberPath,
        tag: i64,
    ) -> Result<Value, RuntimeCatalogCompileError> {
        operation_binding(
            OperationRef { service, operation },
            self.target,
            path,
            tag,
            self.services,
        )
    }

    fn branch(
        &self,
        operation: &OperationName,
        branch: &str,
        source: ContextSource,
        path: &MemberPath,
    ) -> Result<Value, RuntimeCatalogCompileError> {
        branch_binding(
            OperationRef {
                service: self.service,
                operation,
            },
            self.target,
            BranchRef { branch, source },
            path,
            self.services,
        )
    }

    fn arn(
        &self,
        operation: &OperationName,
        path: &MemberPath,
        arn_service: &str,
        kind: ArnResourceKind,
    ) -> Result<Value, RuntimeCatalogCompileError> {
        self.resource(
            operation,
            path,
            8,
            [
                (6, Value::Text(arn_service.into())),
                (7, Value::Int(selection::arn_kind(kind))),
            ],
        )
    }

    fn url(
        &self,
        operation: &OperationName,
        path: &MemberPath,
        kind: UrlResourceKind,
    ) -> Result<Value, RuntimeCatalogCompileError> {
        let tag = match kind {
            UrlResourceKind::SqsQueue => 0,
        };
        self.resource(operation, path, 10, [(6, Value::Int(tag))])
    }

    fn resource(
        &self,
        operation: &OperationName,
        path: &MemberPath,
        tag: i64,
        tail: impl IntoIterator<Item = (u32, Value)>,
    ) -> Result<Value, RuntimeCatalogCompileError> {
        encode::map(
            [
                (1, encode::path(self.services, self.target.as_str())?),
                (2, Value::Int(tag)),
                (3, Value::Text(self.service.into())),
                (4, Value::Text(operation.to_string())),
                (5, selected_path(self.services, path.as_str())?),
            ]
            .into_iter()
            .chain(tail),
        )
    }
}
