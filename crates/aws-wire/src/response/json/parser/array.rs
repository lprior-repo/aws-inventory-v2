use super::*;

impl<'a, 'b> Engine<'a, 'b> {
    pub(super) fn array(&mut self, mut array: Array) -> Result<(), DecodeError> {
        let next = match array.position {
            Position::First => self.parser.next_array(),
            Position::Next => self.parser.array_step(),
        }
        .map_err(syntax)?;
        let Some(next) = next else {
            if array.target.is_some() {
                self.builder.end()?;
            }
            return Ok(());
        };
        let value = self.array_child(&mut array, next)?;
        array.position = Position::Next;
        self.push(Task::Array(array))?;
        self.push(Task::Value(value))
    }

    fn array_child(&self, array: &mut Array, next: Peek) -> Result<Value<'a>, DecodeError> {
        let target = if next == Peek::Null
            && !self.context.limits.raw_values
            && !array.preserves_null(self.context)?
        {
            if self.context.limits.preserve_fields && array.target.is_some() {
                return Err(DecodeError::Invalid(
                    "null collection element has no inventory value",
                ));
            }
            None
        } else {
            array.child
        };
        Ok(Value {
            target,
            key: Key::List(array.list_format(self.context)?),
            depth: array.depth,
        })
    }
}

impl Array {
    fn preserves_null(&mut self, context: ResponseContext<'_>) -> Result<bool, DecodeError> {
        if let Some(preserves) = self.preserves_null {
            return Ok(preserves);
        }
        let preserves = schema::preserves_null(context, self.target)?;
        self.preserves_null = Some(preserves);
        Ok(preserves)
    }

    fn list_format(
        &mut self,
        context: ResponseContext<'_>,
    ) -> Result<Option<TimestampFormat>, DecodeError> {
        if let Some(format) = self.format {
            return Ok(format);
        }
        let format = list_format(context, self.target)?;
        self.format = Some(format);
        Ok(format)
    }
}

fn list_format(
    context: ResponseContext<'_>,
    target: Option<Target>,
) -> Result<Option<TimestampFormat>, DecodeError> {
    let Some(Target::Shape(index)) = target else {
        return Ok(None);
    };
    let shape = context
        .service
        .shape(index)?
        .ok_or(DecodeError::Invalid("missing list shape"))?;
    if shape.kind()? == "list" {
        shape.element_wire()?.timestamp_format().map_err(Into::into)
    } else {
        Ok(None)
    }
}
