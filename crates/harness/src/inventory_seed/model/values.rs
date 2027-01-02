#[cfg(test)]
use super::locate;
use super::{
    FieldPath, PreparedInputValue, SeedError, SeedInputValue, SeedOperation, Service, Target,
    members, previous_output, template,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use inventory_core::{
    catalog::Shape,
    record::{Key, Value},
};

enum Task<'a> {
    Visit(Target, &'a SeedInputValue),
    Finish(Option<Vec<Key>>, usize),
}

struct Compiler<'a, 's> {
    operations: &'s [SeedOperation<'a>],
    service: Service<'a>,
}

pub(super) fn prepare<'a>(
    operations: &[SeedOperation<'a>],
    operation: SeedOperation<'a>,
    field: &FieldPath,
    value: &SeedInputValue,
) -> Result<PreparedInputValue, SeedError> {
    let target = members::path_target(operation.service, operation.operation.input()?, field)?;
    let compiler = Compiler {
        operations,
        service: operation.service,
    };
    compiler.compile(target, value)
}

impl Compiler<'_, '_> {
    fn compile(
        &self,
        target: Target,
        value: &SeedInputValue,
    ) -> Result<PreparedInputValue, SeedError> {
        let mut tasks = vec![Task::Visit(target, value)];
        let mut values = Vec::new();
        (0..514)
            .find_map(|_| self.advance(&mut tasks, &mut values))
            .ok_or(SeedError::Invalid("seed preparation exceeds node limit"))?
    }

    fn advance<'a>(
        &self,
        tasks: &mut Vec<Task<'a>>,
        values: &mut Vec<PreparedInputValue>,
    ) -> Option<Result<PreparedInputValue, SeedError>> {
        let result = match tasks.pop() {
            Some(Task::Visit(target, value)) => self.visit(target, value, tasks, values),
            Some(Task::Finish(keys, count)) => finish(keys, count, values),
            None => {
                return Some(
                    values
                        .pop()
                        .ok_or(SeedError::Invalid("prepared seed value is missing")),
                );
            }
        };
        result.err().map(Err)
    }

    fn visit<'a>(
        &self,
        target: Target,
        value: &'a SeedInputValue,
        tasks: &mut Vec<Task<'a>>,
        values: &mut Vec<PreparedInputValue>,
    ) -> Result<(), SeedError> {
        match value {
            SeedInputValue::List(items) => {
                let element = members::element(&self.service, target)?;
                tasks.push(Task::Finish(None, items.len()));
                tasks.extend(
                    items
                        .iter()
                        .rev()
                        .map(|visit_value| Task::Visit(element, visit_value)),
                );
            }
            SeedInputValue::Structure(fields) => self.fields(target, fields, tasks)?,
            matched_value @ (SeedInputValue::Text(_)
            | SeedInputValue::Boolean(_)
            | SeedInputValue::Integer(_)
            | SeedInputValue::PreviousOutput { .. }
            | SeedInputValue::Literal(_)
            | SeedInputValue::Template(_)) => values.push(self.scalar(target, matched_value)?),
        }
        Ok(())
    }

    fn scalar(
        &self,
        target: Target,
        value: &SeedInputValue,
    ) -> Result<PreparedInputValue, SeedError> {
        match value {
            SeedInputValue::Text(text_value) => self.text(target, text_value),
            SeedInputValue::Boolean(boolean_value) => {
                Ok(PreparedInputValue::Boolean(*boolean_value))
            }
            SeedInputValue::Integer(integer_value) => {
                Ok(PreparedInputValue::Integer(*integer_value))
            }
            SeedInputValue::Literal(literal_value) => Ok(PreparedInputValue::Literal(
                super::super::literal::resolve(self.service, target, literal_value)?,
            )),
            SeedInputValue::Template(template_value) => {
                template::prepare(self.operations, &self.service, target, template_value)
            }
            SeedInputValue::PreviousOutput { step, path } => {
                previous_output(self.operations, *step, path)
            }
            SeedInputValue::List(_) | SeedInputValue::Structure(_) => {
                Err(SeedError::Invalid("seed container was not prepared"))
            }
        }
    }

    fn text(&self, target: Target, value: &str) -> Result<PreparedInputValue, SeedError> {
        let kind = match target {
            Target::Prelude(kind) => kind,
            Target::Shape(_) => shape(&self.service, target)?.kind()?,
            _ => return Err(SeedError::Invalid("seed text target is unsupported")),
        };
        if kind != "blob" {
            return Ok(PreparedInputValue::Text(value.to_owned()));
        }
        if value.len() > 1024 {
            return Err(SeedError::Invalid(
                "seed blob exceeds encoded length bound 1024",
            ));
        }
        let bytes = STANDARD
            .decode(value)
            .map_err(|_| SeedError::Invalid("seed blob must be canonical padded base64"))?;
        Ok(PreparedInputValue::Literal(Value::Bytes(bytes)))
    }

    fn fields<'a>(
        &self,
        target: Target,
        fields: &'a [(String, SeedInputValue)],
        tasks: &mut Vec<Task<'a>>,
    ) -> Result<(), SeedError> {
        let mut keys = Vec::with_capacity(fields.len());
        let children = fields
            .iter()
            .map(|(name, value)| {
                let (key, resolved_target) = self.field(target, name)?;
                keys.push(key);
                Ok(Task::Visit(resolved_target, value))
            })
            .collect::<Result<Vec<_>, SeedError>>()?;
        tasks.push(Task::Finish(Some(keys), fields.len()));
        tasks.extend(children.into_iter().rev());
        Ok(())
    }

    fn field(&self, target: Target, name: &str) -> Result<(Key, Target), SeedError> {
        if members::is_document(&self.service, target)? {
            return Ok((Key::Name(name.to_owned()), target));
        }
        let shape = shape(&self.service, target)?;
        match shape.kind()? {
            "structure" | "union" => {
                let member = members::member(&self.service, target, name)?;
                Ok((Key::Field(member.id), member.target))
            }
            "map" => Ok((
                Key::Name(name.to_owned()),
                shape
                    .map_value()?
                    .ok_or(SeedError::Invalid("seed map value shape is missing"))?,
            )),
            _ => Err(SeedError::Invalid("seed structure targets a non-map shape")),
        }
    }
}

fn shape<'a>(service: &Service<'a>, target: Target) -> Result<Shape<'a>, SeedError> {
    let Target::Shape(index) = target else {
        return Err(SeedError::Invalid(
            "seed container requires a modeled shape",
        ));
    };
    service
        .shape(index)?
        .ok_or(SeedError::Invalid("seed container shape is missing"))
}

fn finish(
    keys: Option<Vec<Key>>,
    count: usize,
    values: &mut Vec<PreparedInputValue>,
) -> Result<(), SeedError> {
    let start = values
        .len()
        .checked_sub(count)
        .ok_or(SeedError::Invalid("prepared seed container is incomplete"))?;
    let children = values.split_off(start);
    values.push(match keys {
        Some(present_keys) => {
            PreparedInputValue::Structure(present_keys.into_iter().zip(children).collect())
        }
        None => PreparedInputValue::List(children),
    });
    Ok(())
}

#[cfg(test)]
mod tests;
