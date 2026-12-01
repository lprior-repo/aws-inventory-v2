use super::*;

impl<'a> SourceParser<'a> {
    /// Resolves operation roots to their dedicated SDK declaration, while nested shapes use
    /// their public SDK type.
    pub(super) fn resolve_shape(
        &mut self,
        shape: &ShapeModel,
        roots: &RootIndex,
        nested: bool,
    ) -> Result<(Declaration, String), SourceLayoutError> {
        let crate_name = sdk_crate_name(&shape.sdk_type)?;
        if nested {
            return self.resolve_public_shape(shape, &crate_name);
        }
        if roots.contains_key(&shape.name) {
            return self.resolve_operation_root(shape, roots, &crate_name);
        }
        self.resolve_public_shape(shape, &crate_name)
    }

    fn resolve_public_shape(
        &mut self,
        shape: &ShapeModel,
        crate_name: &str,
    ) -> Result<(Declaration, String), SourceLayoutError> {
        self.ensure_types_index()?;
        if let Some(hint) = last_path_ident(&shape.sdk_type) {
            if let Some((public_name, (module, source_name))) = self.hinted_public_type(&hint)? {
                if let Some(candidate) = self.public_type_candidate(
                    shape,
                    crate_name,
                    &public_name,
                    &module,
                    &source_name,
                )? {
                    return Ok(candidate);
                }
            }
        }
        self.ensure_public_declarations()?;
        self.public_type_candidates(shape, crate_name)
    }

    fn resolve_operation_root(
        &mut self,
        shape: &ShapeModel,
        roots: &RootIndex,
        crate_name: &str,
    ) -> Result<(Declaration, String), SourceLayoutError> {
        let binding = roots
            .get(&shape.name)
            .and_then(|bindings| bindings.iter().next())
            .ok_or_else(|| {
                SourceLayoutError::Missing(format!("SDK type for Smithy shape {}", shape.name))
            })?;
        let declaration = self.operation_declaration(&binding.module, &binding.type_name)?;
        Ok((
            declaration,
            format!(
                "{crate_name}::operation::{}::{}",
                binding.module, binding.type_name
            ),
        ))
    }

    /// Extracts every indexed public type once; shapes are then matched against this list.
    fn ensure_public_declarations(&mut self) -> Result<(), SourceLayoutError> {
        if self.public_declarations.is_some() {
            return Ok(());
        }
        let index = self.type_index()?.clone();
        let mut declarations = Vec::with_capacity(index.len());
        for (public_name, (module, source_name)) in index {
            let path = self
                .root
                .join("src/types")
                .join(&module)
                .with_extension("rs");
            match self.declaration_from_file(&path, &source_name) {
                Ok(declaration) => declarations.push((public_name, declaration)),
                Err(SourceLayoutError::Missing(_)) => {}
                Err(error) => return Err(error),
            }
        }
        self.public_declarations = Some(declarations);
        Ok(())
    }

    fn ensure_types_index(&mut self) -> Result<(), SourceLayoutError> {
        if self.types_index.is_none() {
            self.types_index = Some(self.build_types_index()?);
        }
        Ok(())
    }

    fn type_index(&self) -> Result<&BTreeMap<String, (PathBuf, String)>, SourceLayoutError> {
        self.types_index
            .as_ref()
            .ok_or_else(|| SourceLayoutError::Missing("types index".to_owned()))
    }

    /// Finds the public SDK type a model hint names. An exact spelling wins; otherwise the
    /// single type whose name matches under case and underscore folding (`ACMManaged` ->
    /// `AcmManaged`). Several folded matches are ambiguous and yield no hint.
    fn hinted_public_type(
        &self,
        hint: &str,
    ) -> Result<Option<(String, (PathBuf, String))>, SourceLayoutError> {
        let index = self.type_index()?;
        if let Some((module, source_name)) = index.get(hint) {
            return Ok(Some((
                hint.to_owned(),
                (module.clone(), source_name.clone()),
            )));
        }
        let key = compact_name(hint);
        let mut folded = index
            .iter()
            .filter(|(public_name, _)| compact_name(public_name) == key);
        let first = folded.next();
        if folded.next().is_some() {
            return Ok(None);
        }
        Ok(first.map(|(public_name, (module, source_name))| {
            (public_name.clone(), (module.clone(), source_name.clone()))
        }))
    }

    fn public_type_candidate(
        &mut self,
        shape: &ShapeModel,
        crate_name: &str,
        public_name: &str,
        module: &Path,
        source_name: &str,
    ) -> Result<Option<(Declaration, String)>, SourceLayoutError> {
        let path = self
            .root
            .join("src/types")
            .join(module)
            .with_extension("rs");
        let declaration = self.declaration_from_file(&path, source_name)?;
        Ok(declaration_matches_shape(&declaration, shape)
            .then(|| (declaration, format!("{crate_name}::types::{public_name}"))))
    }

    fn public_type_candidates(
        &self,
        shape: &ShapeModel,
        crate_name: &str,
    ) -> Result<(Declaration, String), SourceLayoutError> {
        let declarations = match self.public_declarations.as_deref() {
            Some(decls) => decls,
            None => &[],
        };
        let matches = declarations
            .iter()
            .filter(|(_, declaration)| declaration_matches_shape(declaration, shape))
            .map(|(public_name, declaration)| {
                (
                    declaration.clone(),
                    format!("{crate_name}::types::{public_name}"),
                )
            })
            .collect();
        unique_match(matches, &shape.name)?.ok_or_else(|| {
            SourceLayoutError::Missing(format!("SDK type for Smithy shape {}", shape.name))
        })
    }
}

fn unique_match(
    mut matches: Vec<(Declaration, String)>,
    smithy_name: &str,
) -> Result<Option<(Declaration, String)>, SourceLayoutError> {
    match matches.len() {
        0 => Ok(None),
        1 => Ok(matches.pop()),
        _ => Err(SourceLayoutError::Ambiguous(format!(
            "SDK type for Smithy shape {smithy_name}"
        ))),
    }
}

fn sdk_crate_name(sdk_type: &str) -> Result<String, SourceLayoutError> {
    sdk_type
        .split("::")
        .find(|segment| !segment.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| SourceLayoutError::Unsupported(format!("SDK type path {sdk_type}")))
}

fn declaration_matches_shape(declaration: &Declaration, shape: &ShapeModel) -> bool {
    if !shape.enum_values.is_empty() {
        return match &declaration.item {
            StorageItem::Enum(item) => shape.enum_values.iter().all(|value| {
                enum_variant_for(
                    item.variants
                        .iter()
                        .filter(|variant| variant.ident != "Unknown")
                        .map(|variant| variant.ident.to_string()),
                    value,
                )
                .is_some()
            }),
            StorageItem::StringEnum { values, .. } => {
                shape.enum_values.len() == values.len()
                    && shape.enum_values.iter().all(|value| values.contains(value))
            }
            StorageItem::Struct(_) => false,
        };
    }
    match (shape.kind.as_str(), &declaration.item) {
        ("structure", StorageItem::Struct(item)) => {
            let syn::Fields::Named(fields) = &item.fields else {
                return false;
            };
            shape.members.iter().all(|member| {
                fields
                    .named
                    .iter()
                    .filter_map(|field| field.ident.as_ref())
                    .filter(|ident| member_matches(member, &ident.to_string()))
                    .count()
                    == 1
            })
        }
        ("union", StorageItem::Enum(item)) => shape.members.iter().all(|member| {
            item.variants
                .iter()
                .filter(|variant| {
                    variant_matches(
                        &member.name,
                        member.sdk_name.as_deref(),
                        &variant.ident.to_string(),
                    )
                })
                .count()
                == 1
        }),
        _ => false,
    }
}
#[cfg(test)]
#[path = "source_type_resolution_tests.rs"]
mod tests;
