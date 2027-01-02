use super::{
    ColumnSchema, EvalError, MAX_AST_DEPTH, MAX_AST_NODES, MAX_BIND_VALUES, MAX_CTES, MAX_JOINS,
    MAX_OUTPUT_COLUMNS, MAX_SQL_BYTES, Scalar, ScalarType, SnapshotSchema,
    types::{RelationSchema, valid_identifier},
};
use sha2::Digest;
use sqlparser::{
    ast::{self, Visit, Visitor},
    dialect::PostgreSqlDialect,
    parser::{Parser, ParserError},
    tokenizer::{Token, Tokenizer},
};
use std::{collections::BTreeSet, ops::ControlFlow};

const EXPR_TRAVERSAL_LIMIT: usize = MAX_AST_NODES.saturating_mul(2).saturating_add(8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AstLimits {
    pub sql_bytes: usize,
    pub ast_nodes: usize,
    pub nesting: usize,
    pub joins: usize,
    pub ctes: usize,
    pub bind_values: usize,
}

impl Default for AstLimits {
    fn default() -> Self {
        Self {
            sql_bytes: MAX_SQL_BYTES,
            ast_nodes: MAX_AST_NODES,
            nesting: MAX_AST_DEPTH,
            joins: MAX_JOINS,
            ctes: MAX_CTES,
            bind_values: MAX_BIND_VALUES,
        }
    }
}

record! {
    #[derive(Clone, Debug)]
    pub struct ReadAst<'a> {
        sql: &'a str => value &str,
        statements: Vec<ast::Statement>,
        node_count: usize => value,
        bind_limit: usize,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum QueryReject {
    #[error("SQL source exceeds byte limit")]
    SqlBytesLimit,
    #[error("SQL AST exceeds node limit")]
    AstNodeLimit,
    #[error("SQL nesting exceeds limit")]
    NestingLimit,
    #[error("SQL contains too many joins, CTEs, or bind values")]
    AstBudget,
    #[error("SQL is not a single valid statement")]
    Parse,
    #[error("only read-only SELECT statements are allowed")]
    ForbiddenStatement,
    #[error("SQL AST node is outside the supported offline query subset")]
    UnsupportedAstNode,
    #[error("SQL references a relation or column outside the supplied schema")]
    UnknownIdentifier,
    #[error("SQL projection does not match the supported result shape")]
    InvalidProjection,
    #[error("query budget is invalid")]
    InvalidBudget,
    #[error("snapshot schema does not match the compiled query")]
    SchemaMismatch,
    #[error("query evaluation failed: {0:?}")]
    Evaluation(EvalError),
    #[error("bounded allocation failed")]
    Allocation,
    #[error("query has invalid positional parameter references")]
    ParameterIndex,
    #[error("positional parameter slots must be contiguous from $1")]
    ParameterGap,
    #[error("parameter type cannot be inferred from the query schema")]
    UnconstrainedParameter,
    #[error("parameter is used with conflicting types")]
    ParameterTypeConflict,
    #[error("query is missing parameter bindings: {0}")]
    Bind(#[from] BindError),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BindError {
    #[error("missing parameter bindings: expected {expected}, received {actual}")]
    MissingBindings { expected: usize, actual: usize },
    #[error("unexpected parameter bindings: expected {expected}, received {actual}")]
    UnexpectedBindings { expected: usize, actual: usize },
    #[error("parameter ${index} requires {expected:?}, received {actual:?}")]
    TypeMismatch {
        index: usize,
        expected: ScalarType,
        actual: Option<ScalarType>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanDependency {
    pub relation: String,
    pub columns: Vec<String>,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ReadPlanTemplate {
        plan: CompiledReadPlan,
        parameter_types: Vec<ScalarType> => borrow &[ScalarType],
        dependencies: Vec<PlanDependency> => borrow &[PlanDependency],
        fingerprint: [u8; 32] => value,
    }
}

impl ReadPlanTemplate {
    pub fn bind(&self, values: &[Scalar]) -> Result<CompiledReadPlan, BindError> {
        if values.len() < self.parameter_types.len() {
            return Err(BindError::MissingBindings {
                expected: self.parameter_types.len(),
                actual: values.len(),
            });
        }
        if values.len() > self.parameter_types.len() {
            return Err(BindError::UnexpectedBindings {
                expected: self.parameter_types.len(),
                actual: values.len(),
            });
        }
        for (index, (value, expected)) in values.iter().zip(&self.parameter_types).enumerate() {
            let actual = value.scalar_type();
            let expected_code = scalar_type_code_present(*expected);
            let actual_code = scalar_type_code(actual);
            if !super::decision::parameter_binding_matches(expected_code, actual_code) {
                let position = index.checked_add(1).ok_or(BindError::UnexpectedBindings {
                    expected: self.parameter_types.len(),
                    actual: values.len(),
                })?;
                return Err(BindError::TypeMismatch {
                    index: position,
                    expected: *expected,
                    actual,
                });
            }
        }
        let mut plan = self.plan.clone();
        plan.parameters.clone_from_slice(values);
        plan.fingerprint = bound_fingerprint(&self.fingerprint, values);
        Ok(plan)
    }
}

impl CompiledReadPlan {
    #[must_use]
    pub fn output_schema(&self) -> &[ColumnSchema] {
        &self.output_schema
    }
    pub fn sources(&self) -> impl Iterator<Item = (&str, &str)> {
        self.sources
            .iter()
            .map(|source| (source.relation.as_str(), source.alias.as_str()))
    }
    read_fields! {
        borrow source_schema: &[RelationSchema];
        borrow dependencies: &[PlanDependency];
    }
    pub fn projection(&self) -> impl Iterator<Item = (&ExprPlan, &ColumnSchema)> {
        self.projection
            .iter()
            .map(|item| (&item.expression, &item.output))
    }
    #[must_use]
    pub fn selection(&self) -> Option<&ExprPlan> {
        self.selection.as_ref()
    }
    #[must_use]
    pub fn group_by(&self) -> &[ExprPlan] {
        &self.group_by
    }
    pub fn joins(&self) -> impl Iterator<Item = (usize, JoinKind, Option<&ExprPlan>)> {
        self.joins
            .iter()
            .map(|join| (join.source_index, join.kind, join.on.as_ref()))
    }
    pub fn order_by(&self) -> impl Iterator<Item = (&ExprPlan, bool)> {
        self.order_by
            .iter()
            .map(|item| (&item.expression, item.descending))
    }
    #[must_use]
    pub fn has_aggregates(&self) -> bool {
        self.projection
            .iter()
            .any(|item| contains_aggregate(&item.expression))
    }
    read_fields! {
        borrow parameters: &[Scalar];
        borrow parameter_types: &[ScalarType];
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledReadPlan {
    pub(super) sources: Vec<SourcePlan>,
    pub(super) dependencies: Vec<PlanDependency>,
    pub(super) joins: Vec<JoinPlan>,
    pub(super) projection: Vec<ProjectionPlan>,
    pub(super) selection: Option<ExprPlan>,
    pub(super) group_by: Vec<ExprPlan>,
    pub(super) order_by: Vec<OrderPlan>,
    pub(super) limit: Option<usize>,
    pub(super) offset: usize,
    pub(super) output_schema: Vec<ColumnSchema>,
    pub(super) source_schema: Vec<RelationSchema>,
    pub(super) parameters: Vec<Scalar>,
    pub(super) parameter_types: Vec<ScalarType>,
    pub(super) fingerprint: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SourcePlan {
    pub relation: String,
    pub alias: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct JoinPlan {
    pub source_index: usize,
    pub kind: JoinKind,
    pub on: Option<ExprPlan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinKind {
    Inner,
    Left,
    Cross,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ProjectionPlan {
    pub expression: ExprPlan,
    pub output: ColumnSchema,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OrderPlan {
    pub expression: ExprPlan,
    pub descending: bool,
    pub nulls_first: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprPlan {
    Column {
        source: usize,
        column: usize,
    },
    Literal(Scalar),
    Parameter {
        index: usize,
    },
    Unary {
        operator: UnaryKind,
        expression: Box<ExprPlan>,
    },
    Binary {
        operator: BinaryKind,
        left: Box<ExprPlan>,
        right: Box<ExprPlan>,
    },
    IsNull {
        expression: Box<ExprPlan>,
        negated: bool,
    },
    Function {
        function: AggregateKind,
        argument: Option<Box<ExprPlan>>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryKind {
    Not,
    Plus,
    Minus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryKind {
    And,
    Or,
    Eq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Add,
    Subtract,
    Multiply,
    Divide,
}

use super::decision::AggregateKind;

impl UnaryKind {
    const fn operand_type(self) -> ScalarType {
        match self {
            Self::Not => ScalarType::Boolean,
            Self::Plus | Self::Minus => ScalarType::Integer,
        }
    }
}

impl BinaryKind {
    const fn is_comparison(self) -> bool {
        matches!(
            self,
            Self::Eq | Self::NotEq | Self::Lt | Self::LtEq | Self::Gt | Self::GtEq
        )
    }

    const fn operand_type(self) -> Option<ScalarType> {
        match self {
            Self::And | Self::Or => Some(ScalarType::Boolean),
            Self::Add | Self::Subtract | Self::Multiply | Self::Divide => Some(ScalarType::Integer),
            Self::Eq | Self::NotEq | Self::Lt | Self::LtEq | Self::Gt | Self::GtEq => None,
        }
    }

    const fn result_type(self) -> ScalarType {
        if matches!(
            self,
            Self::Add | Self::Subtract | Self::Multiply | Self::Divide
        ) {
            ScalarType::Integer
        } else {
            ScalarType::Boolean
        }
    }
}

fn walk_expr(expr: &ExprPlan, visit: &mut impl FnMut(&ExprPlan)) {
    let mut stack = vec![expr];
    for _ in 0..EXPR_TRAVERSAL_LIMIT {
        let Some(current) = stack.pop() else {
            break;
        };
        visit(current);
        push_expr_children(&mut stack, current);
    }
}

fn push_expr_children<'a>(stack: &mut Vec<&'a ExprPlan>, expr: &'a ExprPlan) {
    match expr {
        ExprPlan::Unary { expression, .. } | ExprPlan::IsNull { expression, .. } => {
            stack.push(expression)
        }
        ExprPlan::Binary { left, right, .. } => {
            stack.push(right);
            stack.push(left);
        }
        ExprPlan::Function {
            argument: Some(argument),
            ..
        } => stack.push(argument),
        ExprPlan::Column { .. }
        | ExprPlan::Literal(_)
        | ExprPlan::Parameter { .. }
        | ExprPlan::Function { .. } => {}
    }
}

fn contains_aggregate(expression: &ExprPlan) -> bool {
    let mut found = false;
    walk_expr(expression, &mut |expr| {
        found |= matches!(expr, ExprPlan::Function { .. })
    });
    found
}

pub fn parse_read_ast(sql: &str, limits: AstLimits) -> Result<ReadAst<'_>, QueryReject> {
    let resolved_limits = validate_ast_limits(&limits)?;
    if sql.len() > resolved_limits.sql_bytes {
        return Err(QueryReject::SqlBytesLimit);
    }
    let dialect = PostgreSqlDialect {};
    let mut tokens = Tokenizer::new(&dialect, sql)
        .tokenize_with_location()
        .map_err(|_| QueryReject::Parse)?;
    let significant = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .count();
    if significant > resolved_limits.ast_nodes {
        return Err(QueryReject::AstNodeLimit);
    }
    let mut parser = Parser::new(&dialect)
        .with_recursion_limit(resolved_limits.nesting)
        .with_tokens_with_locations(std::mem::take(&mut tokens));
    let statements = parser
        .parse_statements()
        .map_err(|error| map_parse_error(error, resolved_limits.nesting))?;
    if statements.len() != 1 {
        return Err(QueryReject::Parse);
    }
    let mut counter = AstCounter {
        count: 0,
        limit: resolved_limits.ast_nodes,
        exceeded: false,
    };
    let visit_result = statements.visit(&mut counter);
    if counter.exceeded || visit_result.is_break() {
        return Err(QueryReject::AstNodeLimit);
    }
    let statement = statements.first().ok_or(QueryReject::Parse)?;
    let statement_class = if matches!(statement, ast::Statement::Query(_)) {
        super::decision::StatementClass::ReadQuery
    } else {
        super::decision::StatementClass::MutationOrOther
    };
    if super::decision::authorize_statement(statement_class).is_err() {
        return Err(QueryReject::ForbiddenStatement);
    }
    let ast::Statement::Query(query) = statement else {
        return Err(QueryReject::ForbiddenStatement);
    };
    validate_query_shape(query, resolved_limits)?;
    Ok(ReadAst {
        sql,
        statements,
        node_count: counter.count,
        bind_limit: resolved_limits.bind_values,
    })
}

struct AstCounter {
    count: usize,
    limit: usize,
    exceeded: bool,
}
impl Visitor for AstCounter {
    type Break = ();
    fn pre_visit_query(&mut self, _: &ast::Query) -> ControlFlow<Self::Break> {
        self.bump()
    }
    fn pre_visit_expr(&mut self, _: &ast::Expr) -> ControlFlow<Self::Break> {
        self.bump()
    }
    fn pre_visit_relation(&mut self, _: &ast::ObjectName) -> ControlFlow<Self::Break> {
        self.bump()
    }
    fn pre_visit_table_factor(&mut self, _: &ast::TableFactor) -> ControlFlow<Self::Break> {
        self.bump()
    }
    fn pre_visit_statement(&mut self, _: &ast::Statement) -> ControlFlow<Self::Break> {
        self.bump()
    }
}
impl AstCounter {
    fn bump(&mut self) -> ControlFlow<()> {
        self.count = match self.count.checked_add(1) {
            Some(count) => count,
            None => {
                self.exceeded = true;
                return ControlFlow::Break(());
            }
        };
        if self.count > self.limit {
            self.exceeded = true;
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}
fn validate_ast_limits(limits: &AstLimits) -> Result<&AstLimits, QueryReject> {
    if limits.sql_bytes == 0
        || limits.sql_bytes > MAX_SQL_BYTES
        || limits.ast_nodes == 0
        || limits.ast_nodes > MAX_AST_NODES
        || limits.nesting == 0
        || limits.nesting > MAX_AST_DEPTH
        || limits.joins > MAX_JOINS
        || limits.ctes > MAX_CTES
        || limits.bind_values > MAX_BIND_VALUES
    {
        return Err(QueryReject::AstBudget);
    }
    Ok(limits)
}

fn map_parse_error(error: ParserError, _: usize) -> QueryReject {
    match error {
        ParserError::RecursionLimitExceeded => QueryReject::NestingLimit,
        ParserError::TokenizerError(_) | ParserError::ParserError(_) => QueryReject::Parse,
    }
}

fn validate_query_shape(query: &ast::Query, limits: &AstLimits) -> Result<(), QueryReject> {
    if query.locks.is_empty()
        && query.for_clause.is_none()
        && query.settings.is_none()
        && query.format_clause.is_none()
        && query.pipe_operators.is_empty()
        && query.fetch.is_none()
    {
        let ctes = query.with.as_ref().map_or(0, |with| with.cte_tables.len());
        if query.with.as_ref().is_some_and(|with| with.recursive) || ctes > limits.ctes {
            return Err(QueryReject::AstBudget);
        }
        let joins = count_joins(&query.body)?;
        if joins > limits.joins {
            return Err(QueryReject::AstBudget);
        }
        return Ok(());
    }
    Err(QueryReject::UnsupportedAstNode)
}

fn count_joins(body: &ast::SetExpr) -> Result<usize, QueryReject> {
    let select = body.as_select().ok_or(QueryReject::UnsupportedAstNode)?;
    let mut count = 0usize;
    for from in &select.from {
        count = count
            .checked_add(from.joins.len())
            .ok_or(QueryReject::AstBudget)?;
    }
    Ok(count)
}

pub fn compile_read_plan(
    ast: ReadAst<'_>,
    schema: &SnapshotSchema,
) -> Result<CompiledReadPlan, QueryReject> {
    compile_read_plan_template(ast, schema)?
        .bind(&[])
        .map_err(QueryReject::Bind)
}

pub fn compile_read_plan_template(
    ast: ReadAst<'_>,
    schema: &SnapshotSchema,
) -> Result<ReadPlanTemplate, QueryReject> {
    let statement = ast.statements.first().ok_or(QueryReject::Parse)?;
    let ast::Statement::Query(query) = statement else {
        return Err(QueryReject::ForbiddenStatement);
    };
    let ctes = compile_cte_bindings(query.with.as_ref(), schema)?;
    let select = query
        .body
        .as_select()
        .ok_or(QueryReject::UnsupportedAstNode)?;
    if !select.from.is_empty() && !matches!(select.from.as_slice(), [_]) {
        return Err(QueryReject::UnsupportedAstNode);
    }
    validate_select_features(select)?;
    let mut plan = compile_select(query, select, schema, &ctes)?;
    let parameter_types = infer_parameter_types(&plan, ast.bind_limit)?;
    let dependencies = plan_dependencies(&plan, schema)?;
    plan.dependencies = dependencies.clone();
    plan.parameters
        .try_reserve(parameter_types.len())
        .map_err(|_| QueryReject::Allocation)?;
    plan.parameters.resize(parameter_types.len(), Scalar::Null);
    plan.parameter_types = parameter_types.clone();
    let output_types = plan
        .projection
        .iter()
        .map(|projection| infer_plan_type(&projection.expression, &plan, &parameter_types))
        .collect::<Result<Vec<_>, _>>()?;
    for (output, scalar_type) in plan.output_schema.iter_mut().zip(output_types) {
        output.scalar_type = scalar_type;
    }
    let fingerprint = template_fingerprint(&parameter_types, &dependencies, &plan);
    Ok(ReadPlanTemplate {
        plan,
        parameter_types,
        dependencies,
        fingerprint,
    })
}

fn compile_cte_bindings(
    with: Option<&ast::With>,
    schema: &SnapshotSchema,
) -> Result<Vec<(String, String)>, QueryReject> {
    let Some(present_with) = with else {
        return Ok(Vec::new());
    };
    if present_with.recursive || present_with.cte_tables.len() > MAX_CTES {
        return Err(QueryReject::UnsupportedAstNode);
    }
    let mut bindings = crate::try_vec(present_with.cte_tables.len(), QueryReject::Allocation)?;
    for cte in &present_with.cte_tables {
        if bindings.len() >= MAX_CTES {
            return Err(QueryReject::UnsupportedAstNode);
        }
        let name = &cte.alias.name.value;
        if !cte.alias.columns.is_empty()
            || cte.from.is_some()
            || cte.materialized.is_some()
            || bindings
                .iter()
                .any(|(prior, _): &(String, String)| prior.eq_ignore_ascii_case(name))
            || schema.relation(name).is_some()
            || !valid_identifier(name)
        {
            return Err(QueryReject::UnsupportedAstNode);
        }
        let query = cte.query.as_ref();
        let from = cte_source(query)?;
        let source = source_from_factor(&from.relation, schema, &bindings)?;
        bindings.push((name.clone(), source.relation));
    }
    Ok(bindings)
}

fn cte_source(query: &ast::Query) -> Result<&ast::TableWithJoins, QueryReject> {
    validate_query_shape(query, &AstLimits::default())?;
    if query.with.is_some()
        || query.order_by.is_some()
        || query.limit_clause.is_some()
        || query.fetch.is_some()
        || query.for_clause.is_some()
        || query.settings.is_some()
    {
        return Err(QueryReject::UnsupportedAstNode);
    }
    let body_was_read_only = matches!(query.body.as_ref(), ast::SetExpr::Select(_));
    if !body_was_read_only {
        return Err(QueryReject::UnsupportedAstNode);
    }
    let select = query
        .body
        .as_select()
        .ok_or(QueryReject::UnsupportedAstNode)?;
    let wildcard_only = matches!(select.projection.as_slice(), [ast::SelectItem::Wildcard(options)]
            if options.opt_ilike.is_none() && options.opt_exclude.is_none() && options.opt_except.is_none()
                && options.opt_replace.is_none() && options.opt_rename.is_none());
    let no_grouping = matches!(&select.group_by, ast::GroupByExpr::Expressions(expressions, modifiers)
            if expressions.is_empty() && modifiers.is_empty());
    if !wildcard_only
        || validate_select_features(select).is_err()
        || select.from.len() != 1
        || select
            .from
            .first()
            .is_none_or(|from| !from.joins.is_empty())
        || select.selection.is_some()
        || !select.lateral_views.is_empty()
        || !select.prewhere.is_none()
        || !select.connect_by.is_empty()
        || !select.cluster_by.is_empty()
        || !select.distribute_by.is_empty()
        || !select.sort_by.is_empty()
        || select.having.is_some()
        || !select.named_window.is_empty()
        || select.qualify.is_some()
        || select.value_table_mode.is_some()
        || !no_grouping
    {
        return Err(QueryReject::UnsupportedAstNode);
    }
    select.from.first().ok_or(QueryReject::UnsupportedAstNode)
}

fn validate_select_features(select: &ast::Select) -> Result<(), QueryReject> {
    if select.into.is_some()
        || select.top.is_some()
        || select.distinct.is_some()
        || select.select_modifiers.is_some()
        || select.exclude.is_some()
        || !select.lateral_views.is_empty()
        || select.prewhere.is_some()
        || !select.connect_by.is_empty()
        || !select.cluster_by.is_empty()
        || !select.distribute_by.is_empty()
        || !select.sort_by.is_empty()
        || select.having.is_some()
        || !select.named_window.is_empty()
        || select.qualify.is_some()
        || select.value_table_mode.is_some()
    {
        return Err(QueryReject::UnsupportedAstNode);
    }
    Ok(())
}

struct SelectSources {
    sources: Vec<SourcePlan>,
    refs: Vec<(String, RelationSchema)>,
    joins: Vec<JoinPlan>,
}
fn compile_sources(
    select: &ast::Select,
    schema: &SnapshotSchema,
    ctes: &[(String, String)],
) -> Result<SelectSources, QueryReject> {
    let table = select.from.first().ok_or(QueryReject::UnsupportedAstNode)?;
    let mut sources = vec![source_from_factor(&table.relation, schema, ctes)?];
    let mut joins_ast = Vec::new();
    for join in &table.joins {
        let source = source_from_factor(&join.relation, schema, ctes)?;
        let (kind, on) = join_info(&join.join_operator)?;
        joins_ast.push((source.alias.is_empty(), kind, on));
        sources.push(source);
    }
    let refs = resolve_relations(&sources, schema)?;
    let mut joins = Vec::new();
    for (index, (empty_alias, kind, on)) in joins_ast.iter().enumerate() {
        let source_index = index.checked_add(1).ok_or(QueryReject::AstBudget)?;
        let visible = refs
            .get(..source_index.saturating_add(1))
            .ok_or(QueryReject::AstBudget)?;
        let expression = on
            .as_ref()
            .map(|expr| compile_predicate(expr, visible, schema))
            .transpose()?;
        if *kind != JoinKind::Cross && expression.is_none() {
            return Err(QueryReject::UnsupportedAstNode);
        }
        if *empty_alias {
            return Err(QueryReject::UnknownIdentifier);
        }
        joins.push(JoinPlan {
            source_index,
            kind: *kind,
            on: expression,
        });
    }
    Ok(SelectSources {
        sources,
        refs,
        joins,
    })
}

fn compile_select(
    query: &ast::Query,
    select: &ast::Select,
    schema: &SnapshotSchema,
    ctes: &[(String, String)],
) -> Result<CompiledReadPlan, QueryReject> {
    let SelectSources {
        sources,
        refs,
        joins,
    } = compile_sources(select, schema, ctes)?;
    let selection = select
        .selection
        .as_ref()
        .map(|expr| compile_predicate(expr, &refs, schema))
        .transpose()?;
    let group_by = match &select.group_by {
        ast::GroupByExpr::Expressions(expressions, modifiers) if modifiers.is_empty() => {
            expressions
                .iter()
                .map(|expr| compile_expr(expr, &refs, schema))
                .collect::<Result<Vec<_>, _>>()?
        }
        ast::GroupByExpr::All(_) => return Err(QueryReject::UnsupportedAstNode),
        ast::GroupByExpr::Expressions(_, _) => return Err(QueryReject::UnsupportedAstNode),
    };
    let mut projection = compile_projection(&select.projection, &refs, schema)?;
    mark_left_join_outputs_nullable(&mut projection, &joins);
    let order_by = compile_order(query.order_by.as_ref(), &projection, &refs, schema)?;
    validate_aggregate_context(
        selection.as_ref(),
        &joins,
        &group_by,
        &projection,
        &order_by,
    )?;
    validate_grouped_projection(&projection, &group_by, &order_by)?;
    let (limit, offset) = compile_limit(query.limit_clause.as_ref())?;
    let output_schema = projection.iter().map(|item| item.output.clone()).collect();
    Ok(CompiledReadPlan {
        dependencies: Vec::new(),
        sources,
        joins,
        projection,
        selection,
        group_by,
        order_by,
        limit,
        offset,
        output_schema,
        source_schema: schema.relations().to_vec(),
        parameters: Vec::new(),
        parameter_types: Vec::new(),
        fingerprint: sha2::Sha256::digest(query.to_string().as_bytes()).into(),
    })
}

fn mark_left_join_outputs_nullable(projection: &mut [ProjectionPlan], joins: &[JoinPlan]) {
    for item in projection {
        if let ExprPlan::Column { source, .. } = &item.expression
            && joins
                .iter()
                .any(|join| join.kind == JoinKind::Left && join.source_index == *source)
        {
            item.output.nullable = true;
        }
    }
}

fn aggregate_context_bad(
    selection: Option<&ExprPlan>,
    joins: &[JoinPlan],
    group_by: &[ExprPlan],
) -> bool {
    selection.is_some_and(contains_aggregate)
        || joins
            .iter()
            .filter_map(|join| join.on.as_ref())
            .any(contains_aggregate)
        || group_by.iter().any(contains_aggregate)
}

fn validate_aggregate_context(
    selection: Option<&ExprPlan>,
    joins: &[JoinPlan],
    group_by: &[ExprPlan],
    projection: &[ProjectionPlan],
    order_by: &[OrderPlan],
) -> Result<(), QueryReject> {
    if aggregate_context_bad(selection, joins, group_by) {
        return Err(QueryReject::UnsupportedAstNode);
    }
    if projection.iter().any(|item| {
        contains_aggregate(&item.expression)
            && !matches!(&item.expression, ExprPlan::Function { .. })
    }) {
        return Err(QueryReject::InvalidProjection);
    }
    if order_by.iter().any(|order| {
        contains_aggregate(&order.expression)
            && !projection
                .iter()
                .any(|item| item.expression == order.expression)
    }) {
        return Err(QueryReject::InvalidProjection);
    }
    Ok(())
}

fn validate_grouped_projection(
    projection: &[ProjectionPlan],
    group_by: &[ExprPlan],
    order_by: &[OrderPlan],
) -> Result<(), QueryReject> {
    let aggregate = projection
        .iter()
        .any(|item| contains_aggregate(&item.expression));
    if !aggregate && group_by.is_empty() {
        return Ok(());
    }
    for item in projection {
        if !grouped_projection_item_ok(&item.expression, group_by) {
            return Err(QueryReject::InvalidProjection);
        }
    }
    if order_by.iter().any(|order| {
        !projection
            .iter()
            .any(|item| item.expression == order.expression)
    }) {
        return Err(QueryReject::InvalidProjection);
    }
    Ok(())
}

fn grouped_projection_item_ok(expression: &ExprPlan, group_by: &[ExprPlan]) -> bool {
    match expression {
        ExprPlan::Function { .. } => !contains_nested_aggregate(expression),
        expression if group_by.contains(expression) => true,
        ExprPlan::Column { .. }
        | ExprPlan::Literal(_)
        | ExprPlan::Parameter { .. }
        | ExprPlan::Unary { .. }
        | ExprPlan::Binary { .. }
        | ExprPlan::IsNull { .. } => false,
    }
}

fn contains_nested_aggregate(expression: &ExprPlan) -> bool {
    let mut stack = vec![expression];
    for _ in 0..EXPR_TRAVERSAL_LIMIT {
        let Some(current) = stack.pop() else {
            break;
        };
        if nested_aggregate_at(current) {
            return true;
        }
        push_expr_children(&mut stack, current);
    }
    false
}

fn nested_aggregate_at(expression: &ExprPlan) -> bool {
    match expression {
        ExprPlan::Function {
            argument: Some(argument),
            ..
        } => contains_aggregate(argument),
        _ => false,
    }
}

fn source_factor_kind(factor: &ast::TableFactor) -> super::decision::SourceFactorKind {
    match factor {
        ast::TableFactor::Table { .. } => super::decision::SourceFactorKind::SnapshotTable,
        ast::TableFactor::Function { .. } => super::decision::SourceFactorKind::ExternalFunction,
        ast::TableFactor::Derived { .. }
        | ast::TableFactor::TableFunction { .. }
        | ast::TableFactor::UNNEST { .. }
        | ast::TableFactor::JsonTable { .. }
        | ast::TableFactor::OpenJsonTable { .. }
        | ast::TableFactor::NestedJoin { .. }
        | ast::TableFactor::Pivot { .. }
        | ast::TableFactor::Unpivot { .. }
        | ast::TableFactor::MatchRecognize { .. }
        | ast::TableFactor::XmlTable { .. }
        | ast::TableFactor::SemanticView { .. } => super::decision::SourceFactorKind::Other,
    }
}

fn source_from_factor(
    factor: &ast::TableFactor,
    schema: &SnapshotSchema,
    ctes: &[(String, String)],
) -> Result<SourcePlan, QueryReject> {
    let kind = source_factor_kind(factor);
    if matches!(super::decision::authorize_source_factor(kind), Err(())) {
        return Err(QueryReject::UnsupportedAstNode);
    }
    match factor {
        ast::TableFactor::Table {
            name,
            alias,
            args: None,
            with_hints,
            version: None,
            with_ordinality: false,
            partitions,
            json_path: None,
            sample: None,
            index_hints,
        } if with_hints.is_empty()
            && partitions.is_empty()
            && index_hints.is_empty()
            && alias
                .as_ref()
                .is_none_or(|matched_alias| matched_alias.columns.is_empty()) =>
        {
            let relation = name
                .0
                .first()
                .and_then(ast::ObjectNamePart::as_ident)
                .ok_or(QueryReject::UnsupportedAstNode)?;
            if name.0.len() != 1 {
                return Err(QueryReject::UnknownIdentifier);
            }
            let source_name = &relation.value;
            let resolved = ctes
                .iter()
                .find(|(item_name, _)| item_name.eq_ignore_ascii_case(source_name))
                .map_or(source_name.as_str(), |(_, item_relation)| {
                    item_relation.as_str()
                });
            let relation_name = schema
                .relation(resolved)
                .map(|item_relation| item_relation.name.clone())
                .ok_or(QueryReject::UnknownIdentifier)?;
            let inner_alias = alias
                .as_ref()
                .map_or_else(|| source_name.clone(), |value| value.name.value.clone());
            Ok(SourcePlan {
                relation: relation_name,
                alias: inner_alias,
            })
        }
        ast::TableFactor::Table { .. }
        | ast::TableFactor::Derived { .. }
        | ast::TableFactor::TableFunction { .. }
        | ast::TableFactor::Function { .. }
        | ast::TableFactor::UNNEST { .. }
        | ast::TableFactor::JsonTable { .. }
        | ast::TableFactor::OpenJsonTable { .. }
        | ast::TableFactor::NestedJoin { .. }
        | ast::TableFactor::Pivot { .. }
        | ast::TableFactor::Unpivot { .. }
        | ast::TableFactor::MatchRecognize { .. }
        | ast::TableFactor::XmlTable { .. }
        | ast::TableFactor::SemanticView { .. } => Err(QueryReject::UnsupportedAstNode),
    }
}

fn resolve_relations(
    sources: &[SourcePlan],
    schema: &SnapshotSchema,
) -> Result<Vec<(String, RelationSchema)>, QueryReject> {
    let mut refs = Vec::new();
    for source in sources {
        if refs
            .iter()
            .any(|(alias, _): &(String, RelationSchema)| alias.eq_ignore_ascii_case(&source.alias))
        {
            return Err(QueryReject::UnknownIdentifier);
        }
        let relation = schema
            .relation(&source.relation)
            .ok_or(QueryReject::UnknownIdentifier)?;
        refs.push((source.alias.clone(), relation.clone()));
    }
    Ok(refs)
}

fn join_info(operator: &ast::JoinOperator) -> Result<(JoinKind, Option<ast::Expr>), QueryReject> {
    match operator {
        ast::JoinOperator::Inner(ast::JoinConstraint::On(expr))
        | ast::JoinOperator::Join(ast::JoinConstraint::On(expr)) => {
            Ok((JoinKind::Inner, Some(expr.clone())))
        }
        ast::JoinOperator::Left(ast::JoinConstraint::On(expr))
        | ast::JoinOperator::LeftOuter(ast::JoinConstraint::On(expr)) => {
            Ok((JoinKind::Left, Some(expr.clone())))
        }
        ast::JoinOperator::CrossJoin(ast::JoinConstraint::None) => Ok((JoinKind::Cross, None)),
        ast::JoinOperator::Join(_)
        | ast::JoinOperator::Inner(_)
        | ast::JoinOperator::Left(_)
        | ast::JoinOperator::LeftOuter(_)
        | ast::JoinOperator::Right(_)
        | ast::JoinOperator::RightOuter(_)
        | ast::JoinOperator::FullOuter(_)
        | ast::JoinOperator::CrossJoin(_)
        | ast::JoinOperator::Semi(_)
        | ast::JoinOperator::LeftSemi(_)
        | ast::JoinOperator::RightSemi(_)
        | ast::JoinOperator::Anti(_)
        | ast::JoinOperator::LeftAnti(_)
        | ast::JoinOperator::RightAnti(_)
        | ast::JoinOperator::CrossApply
        | ast::JoinOperator::OuterApply
        | ast::JoinOperator::AsOf { .. }
        | ast::JoinOperator::StraightJoin(_) => Err(QueryReject::UnsupportedAstNode),
    }
}

fn expand_wildcard(output: &mut Vec<ProjectionPlan>, refs: &[(String, RelationSchema)]) {
    for (source_index, (_, relation)) in refs.iter().enumerate() {
        for (column_index, column) in relation.columns.iter().enumerate() {
            output.push(ProjectionPlan {
                expression: ExprPlan::Column {
                    source: source_index,
                    column: column_index,
                },
                output: ColumnSchema::new(
                    column.name.as_str(),
                    column.scalar_type,
                    column.nullable,
                ),
            });
        }
    }
}

fn compile_projection(
    items: &[ast::SelectItem],
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<Vec<ProjectionPlan>, QueryReject> {
    if items.is_empty() || items.len() > MAX_OUTPUT_COLUMNS {
        return Err(QueryReject::InvalidProjection);
    }
    let mut output = Vec::new();
    for item in items {
        match item {
            ast::SelectItem::UnnamedExpr(expr) => {
                output.push(projection_item(expr, None, refs, schema)?)
            }
            ast::SelectItem::ExprWithAlias { expr, alias } => {
                output.push(projection_item(expr, Some(&alias.value), refs, schema)?)
            }
            ast::SelectItem::Wildcard(options)
                if options.opt_ilike.is_none()
                    && options.opt_exclude.is_none()
                    && options.opt_except.is_none()
                    && options.opt_replace.is_none()
                    && options.opt_rename.is_none() =>
            {
                expand_wildcard(&mut output, refs);
            }
            ast::SelectItem::QualifiedWildcard(..) | ast::SelectItem::Wildcard(_) => {
                return Err(QueryReject::UnsupportedAstNode);
            }
        }
        if output.len() > MAX_OUTPUT_COLUMNS {
            return Err(QueryReject::InvalidProjection);
        }
    }
    Ok(output)
}

fn projection_item(
    expr: &ast::Expr,
    alias: Option<&str>,
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<ProjectionPlan, QueryReject> {
    let expression = compile_expr(expr, refs, schema)?;
    if contains_nested_aggregate(&expression) {
        return Err(QueryReject::UnsupportedAstNode);
    }
    let inferred = match &expression {
        ExprPlan::Parameter { .. } => ScalarType::Integer,
        ExprPlan::Column { .. }
        | ExprPlan::Literal(_)
        | ExprPlan::Unary { .. }
        | ExprPlan::Binary { .. }
        | ExprPlan::IsNull { .. }
        | ExprPlan::Function { .. } => infer_type(&expression, refs)?,
    };
    let name = alias.map_or_else(|| default_output_name(expr), str::to_owned);
    let nullable = match &expression {
        ExprPlan::Column { source, column } => refs
            .get(*source)
            .and_then(|(_, relation)| relation.columns.get(*column))
            .is_none_or(|item_column| item_column.nullable),
        ExprPlan::Function {
            function: AggregateKind::Count,
            ..
        } => false,
        ExprPlan::Literal(_)
        | ExprPlan::Parameter { .. }
        | ExprPlan::Unary { .. }
        | ExprPlan::Binary { .. }
        | ExprPlan::IsNull { .. }
        | ExprPlan::Function { .. } => true,
    };
    Ok(ProjectionPlan {
        expression,
        output: ColumnSchema::new(name, inferred, nullable),
    })
}

fn default_output_name(expr: &ast::Expr) -> String {
    match expr {
        ast::Expr::Identifier(identifier) => identifier.value.clone(),
        ast::Expr::CompoundIdentifier(parts) => parts
            .last()
            .map_or_else(|| "column".to_owned(), |part| part.value.clone()),
        ast::Expr::Function(function) => function
            .name
            .0
            .last()
            .and_then(ast::ObjectNamePart::as_ident)
            .map_or_else(|| "value".to_owned(), |part| part.value.clone()),
        _ => "value".to_owned(),
    }
}

fn compile_predicate(
    expr: &ast::Expr,
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<ExprPlan, QueryReject> {
    let expression = compile_expr(expr, refs, schema)?;
    if !matches!(
        expression,
        ExprPlan::Parameter { .. } | ExprPlan::Literal(Scalar::Null)
    ) && infer_type(&expression, refs)? != ScalarType::Boolean
    {
        return Err(QueryReject::UnsupportedAstNode);
    }
    Ok(expression)
}

fn order_target(
    expr: &ast::Expr,
    projection: &[ProjectionPlan],
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<ExprPlan, QueryReject> {
    match expr {
        ast::Expr::Value(ast::ValueWithSpan {
            value: ast::Value::Number(number, _),
            ..
        }) => order_position(number, projection),
        ast::Expr::Identifier(name) => order_identifier(name, expr, projection, refs, schema),
        _ => compile_expr(expr, refs, schema),
    }
}

fn order_position(number: &str, projection: &[ProjectionPlan]) -> Result<ExprPlan, QueryReject> {
    number
        .parse::<usize>()
        .ok()
        .and_then(|position| position.checked_sub(1))
        .and_then(|index| projection.get(index))
        .map(|item| item.expression.clone())
        .ok_or(QueryReject::InvalidProjection)
}

fn order_identifier(
    name: &ast::Ident,
    expr: &ast::Expr,
    projection: &[ProjectionPlan],
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<ExprPlan, QueryReject> {
    let mut named = projection
        .iter()
        .filter(|item| item.output.name.eq_ignore_ascii_case(&name.value));
    match named.next() {
        Some(first) if named.all(|item| item.expression == first.expression) => {
            Ok(first.expression.clone())
        }
        Some(_) => Err(QueryReject::UnknownIdentifier),
        None => compile_expr(expr, refs, schema),
    }
}

fn compile_order(
    order: Option<&ast::OrderBy>,
    projection: &[ProjectionPlan],
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<Vec<OrderPlan>, QueryReject> {
    let Some(present_order) = order else {
        return Ok(Vec::new());
    };
    if present_order.interpolate.is_some() {
        return Err(QueryReject::UnsupportedAstNode);
    }
    match &present_order.kind {
        ast::OrderByKind::Expressions(items) => items
            .iter()
            .map(|item| {
                if item.with_fill.is_some() {
                    return Err(QueryReject::UnsupportedAstNode);
                }
                let descending = item.options.asc == Some(false);
                Ok(OrderPlan {
                    expression: order_target(&item.expr, projection, refs, schema)?,
                    descending,
                    nulls_first: match item.options.nulls_first {
                        Some(nulls_first) => nulls_first,
                        None => !descending,
                    },
                })
            })
            .collect(),
        ast::OrderByKind::All(_) => Err(QueryReject::UnsupportedAstNode),
    }
}

fn compile_limit(limit: Option<&ast::LimitClause>) -> Result<(Option<usize>, usize), QueryReject> {
    let Some(present_limit) = limit else {
        return Ok((None, 0));
    };
    match present_limit {
        ast::LimitClause::LimitOffset {
            limit: Some(value),
            offset,
            limit_by,
        } if limit_by.is_empty() => {
            let resolved_limit = literal_usize(value)?;
            let inner_offset = match offset {
                Some(item_value) => literal_usize(&item_value.value)?,
                None => 0,
            };
            Ok((Some(resolved_limit), inner_offset))
        }
        ast::LimitClause::OffsetCommaLimit {
            offset,
            limit: matched_limit,
        } => Ok((Some(literal_usize(matched_limit)?), literal_usize(offset)?)),
        ast::LimitClause::LimitOffset { .. } => Err(QueryReject::UnsupportedAstNode),
    }
}

fn literal_usize(expr: &ast::Expr) -> Result<usize, QueryReject> {
    let ast::Expr::Value(ast::ValueWithSpan {
        value: ast::Value::Number(number, _),
        ..
    }) = expr
    else {
        return Err(QueryReject::UnsupportedAstNode);
    };
    number
        .parse::<usize>()
        .map_err(|_| QueryReject::UnsupportedAstNode)
}

fn compile_unary_operator(op: &ast::UnaryOperator) -> Result<UnaryKind, QueryReject> {
    Ok(match op {
        ast::UnaryOperator::Not => UnaryKind::Not,
        ast::UnaryOperator::Plus => UnaryKind::Plus,
        ast::UnaryOperator::Minus => UnaryKind::Minus,
        ast::UnaryOperator::AtDashAt
        | ast::UnaryOperator::BangNot
        | ast::UnaryOperator::BitwiseNot
        | ast::UnaryOperator::DoubleAt
        | ast::UnaryOperator::Hash
        | ast::UnaryOperator::PGAbs
        | ast::UnaryOperator::PGCubeRoot
        | ast::UnaryOperator::PGPostfixFactorial
        | ast::UnaryOperator::PGPrefixFactorial
        | ast::UnaryOperator::PGSquareRoot
        | ast::UnaryOperator::QuestionDash
        | ast::UnaryOperator::QuestionPipe => return Err(QueryReject::UnsupportedAstNode),
    })
}

fn compile_binary_operator(op: &ast::BinaryOperator) -> Result<BinaryKind, QueryReject> {
    [
        (ast::BinaryOperator::And, BinaryKind::And),
        (ast::BinaryOperator::Or, BinaryKind::Or),
        (ast::BinaryOperator::Eq, BinaryKind::Eq),
        (ast::BinaryOperator::NotEq, BinaryKind::NotEq),
        (ast::BinaryOperator::Lt, BinaryKind::Lt),
        (ast::BinaryOperator::LtEq, BinaryKind::LtEq),
        (ast::BinaryOperator::Gt, BinaryKind::Gt),
        (ast::BinaryOperator::GtEq, BinaryKind::GtEq),
        (ast::BinaryOperator::Plus, BinaryKind::Add),
        (ast::BinaryOperator::Minus, BinaryKind::Subtract),
        (ast::BinaryOperator::Multiply, BinaryKind::Multiply),
        (ast::BinaryOperator::Divide, BinaryKind::Divide),
    ]
    .into_iter()
    .find_map(|(candidate, kind)| (op == &candidate).then_some(kind))
    .ok_or(QueryReject::UnsupportedAstNode)
}

#[derive(Clone, Copy)]
enum CompileFrame<'a> {
    Visit(&'a ast::Expr),
    Unary(UnaryKind),
    Binary(BinaryKind),
    Null(bool),
    Aggregate(AggregateKind),
    AggregateArgument(AggregateKind),
}

fn compile_expr(
    expr: &ast::Expr,
    refs: &[(String, RelationSchema)],
    _schema: &SnapshotSchema,
) -> Result<ExprPlan, QueryReject> {
    let mut stack = crate::try_vec(1, QueryReject::Allocation)?;
    let mut values = crate::try_vec(1, QueryReject::Allocation)?;
    stack.push(CompileFrame::Visit(expr));
    for _ in 0..EXPR_TRAVERSAL_LIMIT {
        let Some(frame) = stack.pop() else {
            return values.pop().ok_or(QueryReject::UnsupportedAstNode);
        };
        compile_expr_frame(frame, refs, &mut stack, &mut values)?;
    }
    Err(QueryReject::NestingLimit)
}

fn compile_expr_frame<'a>(
    frame: CompileFrame<'a>,
    refs: &[(String, RelationSchema)],
    stack: &mut Vec<CompileFrame<'a>>,
    values: &mut Vec<ExprPlan>,
) -> Result<(), QueryReject> {
    match frame {
        CompileFrame::Visit(expr) => compile_expr_visit(expr, refs, stack, values),
        CompileFrame::Unary(operator) => {
            let expression = values.pop().ok_or(QueryReject::UnsupportedAstNode)?;
            values.push(ExprPlan::Unary {
                operator,
                expression: Box::new(expression),
            });
            Ok(())
        }
        CompileFrame::Binary(operator) => {
            let right = values.pop().ok_or(QueryReject::UnsupportedAstNode)?;
            let left = values.pop().ok_or(QueryReject::UnsupportedAstNode)?;
            values.push(ExprPlan::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            });
            Ok(())
        }
        CompileFrame::Null(negated) => {
            let expression = values.pop().ok_or(QueryReject::UnsupportedAstNode)?;
            values.push(ExprPlan::IsNull {
                expression: Box::new(expression),
                negated,
            });
            Ok(())
        }
        CompileFrame::Aggregate(function) => {
            values.push(ExprPlan::Function {
                function,
                argument: None,
            });
            Ok(())
        }
        CompileFrame::AggregateArgument(function) => {
            let argument = values.pop().ok_or(QueryReject::UnsupportedAstNode)?;
            values.push(ExprPlan::Function {
                function,
                argument: Some(Box::new(argument)),
            });
            Ok(())
        }
    }
}

fn push_compile_visit<'a>(stack: &mut Vec<CompileFrame<'a>>, expr: &'a ast::Expr) {
    stack.push(CompileFrame::Visit(expr));
}

fn compile_expr_visit<'a>(
    expr: &'a ast::Expr,
    refs: &[(String, RelationSchema)],
    stack: &mut Vec<CompileFrame<'a>>,
    values: &mut Vec<ExprPlan>,
) -> Result<(), QueryReject> {
    match expr {
        ast::Expr::Identifier(identifier) => {
            values.push(resolve_column(None, &identifier.value, refs)?);
        }
        ast::Expr::CompoundIdentifier(parts) if parts.len() == 2 => {
            let qualifier = parts.first().map(|part| part.value.as_str());
            let name = parts.get(1).map_or("", |part| part.value.as_str());
            values.push(resolve_column(qualifier, name, refs)?);
        }
        ast::Expr::Value(ast::ValueWithSpan {
            value: ast::Value::Placeholder(slot),
            ..
        }) => values.push(compile_parameter(slot)?),
        ast::Expr::Value(value) => values.push(compile_literal(&value.value)?),
        ast::Expr::Nested(inner) => push_compile_visit(stack, inner),
        ast::Expr::UnaryOp {
            op,
            expr: matched_expr,
        } => {
            let operator = compile_unary_operator(op)?;
            stack.push(CompileFrame::Unary(operator));
            push_compile_visit(stack, matched_expr);
        }
        ast::Expr::BinaryOp { left, op, right } => {
            let operator = compile_binary_operator(op)?;
            stack.push(CompileFrame::Binary(operator));
            push_compile_visit(stack, right);
            push_compile_visit(stack, left);
        }
        ast::Expr::IsNull(target) => {
            stack.push(CompileFrame::Null(false));
            push_compile_visit(stack, target);
        }
        ast::Expr::IsNotNull(target) => {
            stack.push(CompileFrame::Null(true));
            push_compile_visit(stack, target);
        }
        ast::Expr::Function(function) => {
            compile_aggregate(function, stack)?;
        }
        _ => return Err(QueryReject::UnsupportedAstNode),
    }
    Ok(())
}

fn resolve_column(
    qualifier: Option<&str>,
    name: &str,
    refs: &[(String, RelationSchema)],
) -> Result<ExprPlan, QueryReject> {
    let mut found = None;
    for (source, (alias, relation)) in refs.iter().enumerate() {
        if !column_source_matches(qualifier, alias, relation) {
            continue;
        }
        found = resolve_source_column(found, source, relation, name)?;
    }
    found.ok_or(QueryReject::UnknownIdentifier)
}

fn column_source_matches(qualifier: Option<&str>, alias: &str, relation: &RelationSchema) -> bool {
    qualifier.is_none_or(|item_qualifier| {
        alias.eq_ignore_ascii_case(item_qualifier)
            || relation.name.eq_ignore_ascii_case(item_qualifier)
    })
}

fn resolve_source_column(
    mut found: Option<ExprPlan>,
    source: usize,
    relation: &RelationSchema,
    name: &str,
) -> Result<Option<ExprPlan>, QueryReject> {
    for (column, descriptor) in relation.columns.iter().enumerate() {
        match (found.is_some(), descriptor.name.eq_ignore_ascii_case(name)) {
            (true, true) => return Err(QueryReject::UnknownIdentifier),
            (false, true) => found = Some(ExprPlan::Column { source, column }),
            _ => {}
        }
    }
    Ok(found)
}

#[cfg_attr(flux, flux::sig(fn(scalar_type: Option<ScalarType>) -> u8{code: code <= 4}))]
#[cfg_attr(flux, flux::verify)]
fn scalar_type_code(scalar_type: Option<ScalarType>) -> u8 {
    match scalar_type {
        None => 0,
        Some(ScalarType::Boolean) => 1,
        Some(ScalarType::Integer) => 2,
        Some(ScalarType::Text) => 3,
        Some(ScalarType::TimestampMillis) => 4,
    }
}

#[cfg_attr(flux, flux::sig(fn(scalar_type: ScalarType) -> u8{code: 1 <= code && code <= 4}))]
#[cfg_attr(flux, flux::verify)]
fn scalar_type_code_present(scalar_type: ScalarType) -> u8 {
    match scalar_type {
        ScalarType::Boolean => 1,
        ScalarType::Integer => 2,
        ScalarType::Text => 3,
        ScalarType::TimestampMillis => 4,
    }
}

fn compile_parameter(slot: &str) -> Result<ExprPlan, QueryReject> {
    let digits = slot.strip_prefix('$').ok_or(QueryReject::ParameterIndex)?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(QueryReject::ParameterIndex);
    }
    let one_based = digits
        .parse::<usize>()
        .map_err(|_| QueryReject::ParameterIndex)?;
    let index = one_based
        .checked_sub(1)
        .ok_or(QueryReject::ParameterIndex)?;
    Ok(ExprPlan::Parameter { index })
}

fn compile_literal(value: &ast::Value) -> Result<ExprPlan, QueryReject> {
    let scalar = match value {
        ast::Value::Null => return Err(QueryReject::UnsupportedAstNode),
        ast::Value::Boolean(boolean_value) => Scalar::Boolean(*boolean_value),
        ast::Value::Number(number_value, _) => Scalar::Integer(
            number_value
                .parse::<i64>()
                .map_err(|_| QueryReject::UnsupportedAstNode)?,
        ),
        ast::Value::SingleQuotedString(single_quoted_string_value) => {
            Scalar::Text(single_quoted_string_value.as_str().into())
        }
        ast::Value::DollarQuotedString(_)
        | ast::Value::TripleSingleQuotedString(_)
        | ast::Value::TripleDoubleQuotedString(_)
        | ast::Value::EscapedStringLiteral(_)
        | ast::Value::UnicodeStringLiteral(_)
        | ast::Value::SingleQuotedByteStringLiteral(_)
        | ast::Value::DoubleQuotedByteStringLiteral(_)
        | ast::Value::TripleSingleQuotedByteStringLiteral(_)
        | ast::Value::TripleDoubleQuotedByteStringLiteral(_)
        | ast::Value::SingleQuotedRawStringLiteral(_)
        | ast::Value::DoubleQuotedRawStringLiteral(_)
        | ast::Value::TripleSingleQuotedRawStringLiteral(_)
        | ast::Value::TripleDoubleQuotedRawStringLiteral(_)
        | ast::Value::NationalStringLiteral(_)
        | ast::Value::QuoteDelimitedStringLiteral(_)
        | ast::Value::NationalQuoteDelimitedStringLiteral(_)
        | ast::Value::HexStringLiteral(_)
        | ast::Value::DoubleQuotedString(_)
        | ast::Value::Placeholder(_) => return Err(QueryReject::UnsupportedAstNode),
    };
    Ok(ExprPlan::Literal(scalar))
}

fn compile_aggregate<'a>(
    function: &'a ast::Function,
    stack: &mut Vec<CompileFrame<'a>>,
) -> Result<(), QueryReject> {
    let kind = aggregate_kind(function)?;
    match aggregate_argument(function, kind)? {
        AggregateArgument::None => stack.push(CompileFrame::Aggregate(kind)),
        AggregateArgument::Expression(expr) => {
            stack.push(CompileFrame::AggregateArgument(kind));
            push_compile_visit(stack, expr);
        }
    }
    Ok(())
}

enum AggregateArgument<'a> {
    None,
    Expression(&'a ast::Expr),
}

fn aggregate_kind(function: &ast::Function) -> Result<AggregateKind, QueryReject> {
    if function.name.0.len() != 1
        || function.over.is_some()
        || function.filter.is_some()
        || !function.within_group.is_empty()
        || function.uses_odbc_syntax
        || !matches!(function.parameters, ast::FunctionArguments::None)
        || function.null_treatment.is_some()
    {
        return Err(QueryReject::UnsupportedAstNode);
    }
    let name = function
        .name
        .0
        .first()
        .and_then(ast::ObjectNamePart::as_ident)
        .ok_or(QueryReject::UnsupportedAstNode)?
        .value
        .to_ascii_lowercase();
    super::decision::authorize_aggregate_function(&name).ok_or(QueryReject::UnsupportedAstNode)
}

fn aggregate_argument(
    function: &ast::Function,
    kind: AggregateKind,
) -> Result<AggregateArgument<'_>, QueryReject> {
    match &function.args {
        ast::FunctionArguments::List(args)
            if args.clauses.is_empty()
                && args.duplicate_treatment.is_none()
                && args.args.len() == 1 =>
        {
            match args.args.first() {
                Some(ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Wildcard))
                    if kind == AggregateKind::Count =>
                {
                    Ok(AggregateArgument::None)
                }
                Some(ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Expr(expr))) => {
                    Ok(AggregateArgument::Expression(expr))
                }
                _ => Err(QueryReject::UnsupportedAstNode),
            }
        }
        ast::FunctionArguments::None
        | ast::FunctionArguments::Subquery(_)
        | ast::FunctionArguments::List(_) => Err(QueryReject::UnsupportedAstNode),
    }
}

fn collect_parameter_indices(expr: &ExprPlan) -> BTreeSet<usize> {
    let mut indices = BTreeSet::new();
    walk_expr(expr, &mut |inner| {
        if let ExprPlan::Parameter { index } = inner {
            indices.insert(*index);
        }
    });
    indices
}

fn infer_parameter_types(
    plan: &CompiledReadPlan,
    limit: usize,
) -> Result<Vec<ScalarType>, QueryReject> {
    let mut indices = BTreeSet::new();
    visit_plan_exprs(plan, &mut |expr| {
        indices.extend(collect_parameter_indices(expr))
    });
    let Some(maximum) = indices.last().copied() else {
        return Ok(Vec::new());
    };
    if maximum >= limit {
        return Err(QueryReject::ParameterIndex);
    }
    let expected_count = maximum.checked_add(1).ok_or(QueryReject::ParameterIndex)?;
    if indices.len() != expected_count || (0..expected_count).any(|index| !indices.contains(&index))
    {
        return Err(QueryReject::ParameterGap);
    }
    let mut types = vec![None; expected_count];
    let mut conflicts = vec![false; expected_count];
    visit_plan_exprs(plan, &mut |expr| {
        constrain_parameters(expr, plan, &mut types, &mut conflicts)
    });
    visit_plan_exprs(plan, &mut |expr| {
        collect_typed_projection_parameters(expr, plan, &mut types, &mut conflicts)
    });
    if conflicts.iter().any(|conflict| *conflict) {
        return Err(QueryReject::ParameterTypeConflict);
    }
    types
        .into_iter()
        .map(|scalar_type| scalar_type.ok_or(QueryReject::UnconstrainedParameter))
        .collect()
}

fn infer_parameter_from_expression(index: usize, plan: &CompiledReadPlan) -> Option<ScalarType> {
    let mut inferred = None;
    let mut conflict = false;
    visit_plan_exprs(plan, &mut |expr| {
        let ExprPlan::Binary {
            operator,
            left,
            right,
        } = expr
        else {
            return;
        };
        if !operator.is_comparison() {
            return;
        }
        let candidate = match (&**left, &**right) {
            (ExprPlan::Parameter { index: slot }, other) if *slot == index => {
                known_type(other, plan)
            }
            (other, ExprPlan::Parameter { index: slot }) if *slot == index => {
                known_type(other, plan)
            }
            _ => None,
        };
        if let Some(present_candidate) = candidate {
            if inferred.is_some() && inferred != Some(present_candidate) {
                conflict = true;
            }
            inferred = Some(present_candidate);
        }
    });
    if conflict { None } else { inferred }
}

fn collect_typed_projection_parameters(
    expr: &ExprPlan,
    plan: &CompiledReadPlan,
    types: &mut [Option<ScalarType>],
    conflicts: &mut [bool],
) {
    for index in collect_parameter_indices(expr) {
        update_typed_projection_parameter(index, plan, types, conflicts);
    }
}

fn update_typed_projection_parameter(
    index: usize,
    plan: &CompiledReadPlan,
    types: &mut [Option<ScalarType>],
    conflicts: &mut [bool],
) {
    if !plan.projection.iter().any(|projection| {
        matches!(&projection.expression, ExprPlan::Parameter { index: candidate } if *candidate == index)
    }) {
        return;
    }
    let inferred = infer_parameter_from_expression(index, plan);
    let Some(slot) = types.get_mut(index) else {
        return;
    };
    update_inferred_parameter(slot, inferred, conflicts.get_mut(index));
}

fn update_inferred_parameter(
    slot: &mut Option<ScalarType>,
    inferred: Option<ScalarType>,
    conflict: Option<&mut bool>,
) {
    match (slot, inferred, conflict) {
        (slot, inferred, _) if slot.is_none() => *slot = inferred,
        (slot, Some(inferred), Some(conflict)) if *slot != Some(inferred) => *conflict = true,
        _ => {}
    }
}

fn constrain_parameters(
    expr: &ExprPlan,
    plan: &CompiledReadPlan,
    types: &mut [Option<ScalarType>],
    conflicts: &mut [bool],
) {
    match expr {
        ExprPlan::Unary { .. } | ExprPlan::IsNull { .. } | ExprPlan::Binary { .. } => {
            constrain_expression(expr, None, plan, types, conflicts);
        }
        ExprPlan::Function {
            function: AggregateKind::Sum,
            argument: Some(argument),
        } => constrain_expression(argument, Some(ScalarType::Integer), plan, types, conflicts),
        ExprPlan::Column { .. }
        | ExprPlan::Literal(_)
        | ExprPlan::Parameter { .. }
        | ExprPlan::Function { .. } => {}
    }
}

fn infer_plan_type(
    expr: &ExprPlan,
    plan: &CompiledReadPlan,
    parameters: &[ScalarType],
) -> Result<ScalarType, QueryReject> {
    let mut current = expr;
    for _ in 0..EXPR_TRAVERSAL_LIMIT {
        match current {
            ExprPlan::Column { source, column } => {
                return plan_column_type(plan, *source, *column);
            }
            ExprPlan::Literal(value) => {
                return value.scalar_type().ok_or(QueryReject::UnsupportedAstNode);
            }
            ExprPlan::Parameter { index } => {
                return parameters
                    .get(*index)
                    .copied()
                    .ok_or(QueryReject::ParameterIndex);
            }
            ExprPlan::Unary {
                operator: UnaryKind::Not,
                ..
            }
            | ExprPlan::IsNull { .. } => return Ok(ScalarType::Boolean),
            ExprPlan::Unary { expression, .. } => current = expression,
            ExprPlan::Binary { operator, .. } => return Ok(operator.result_type()),
            ExprPlan::Function {
                function: AggregateKind::Count | AggregateKind::Sum,
                ..
            } => return Ok(ScalarType::Integer),
            ExprPlan::Function {
                argument: Some(argument),
                ..
            } => current = argument,
            ExprPlan::Function { argument: None, .. } => {
                return Err(QueryReject::UnsupportedAstNode);
            }
        }
    }
    Err(QueryReject::NestingLimit)
}

fn plan_column_type(
    plan: &CompiledReadPlan,
    source: usize,
    column: usize,
) -> Result<ScalarType, QueryReject> {
    plan.sources
        .get(source)
        .and_then(|item_source| {
            plan.source_schema
                .iter()
                .find(|relation| relation.name.eq_ignore_ascii_case(&item_source.relation))
        })
        .and_then(|relation| relation.columns.get(column))
        .map(|item_column| item_column.scalar_type)
        .ok_or(QueryReject::UnknownIdentifier)
}

fn binary_constraint(
    operator: BinaryKind,
    left: &ExprPlan,
    right: &ExprPlan,
    plan: &CompiledReadPlan,
) -> Option<ScalarType> {
    let left_type = known_type(left, plan);
    let right_type = known_type(right, plan);
    if operator.is_comparison()
        && left_type.is_some()
        && right_type.is_some()
        && left_type != right_type
    {
        return None;
    }
    operator.operand_type().or(right_type).or(left_type)
}

fn constrain_expression(
    expr: &ExprPlan,
    expected: Option<ScalarType>,
    plan: &CompiledReadPlan,
    types: &mut [Option<ScalarType>],
    conflicts: &mut [bool],
) {
    let mut stack = vec![(expr, expected)];
    for _ in 0..EXPR_TRAVERSAL_LIMIT {
        let Some((current, current_expected)) = stack.pop() else {
            break;
        };
        match current {
            ExprPlan::Parameter { index } => {
                constrain_parameter(*index, current_expected, types, conflicts);
            }
            ExprPlan::Unary {
                operator,
                expression,
            } => stack.push((expression, Some(operator.operand_type()))),
            ExprPlan::Binary {
                operator,
                left,
                right,
            } => {
                let binary_expected = binary_constraint(*operator, left, right, plan);
                stack.push((right, binary_expected));
                stack.push((left, binary_expected));
            }
            ExprPlan::IsNull { expression, .. } => stack.push((expression, None)),
            ExprPlan::Function {
                argument: Some(argument),
                ..
            } => stack.push((argument, current_expected)),
            ExprPlan::Column { .. } | ExprPlan::Literal(_) | ExprPlan::Function { .. } => {}
        }
    }
}

fn constrain_parameter(
    index: usize,
    expected: Option<ScalarType>,
    types: &mut [Option<ScalarType>],
    conflicts: &mut [bool],
) {
    match (types.get_mut(index), conflicts.get_mut(index), expected) {
        (Some(slot), _, Some(present_expected)) if slot.is_none() => {
            *slot = Some(present_expected);
        }
        (Some(slot), Some(conflict), Some(present_expected)) if *slot != Some(present_expected) => {
            *conflict = true;
        }
        _ => {}
    }
}

fn known_type(expr: &ExprPlan, plan: &CompiledReadPlan) -> Option<ScalarType> {
    infer_plan_type(expr, plan, &[]).ok()
}

fn visit_plan_exprs(plan: &CompiledReadPlan, visit: &mut impl FnMut(&ExprPlan)) {
    for join in &plan.joins {
        if let Some(expr) = &join.on {
            visit(expr);
        }
    }
    if let Some(expr) = &plan.selection {
        visit(expr);
    }
    for expr in &plan.group_by {
        visit(expr);
    }
    for projection in &plan.projection {
        visit(&projection.expression);
    }
    for order in &plan.order_by {
        visit(&order.expression);
    }
}

fn template_fingerprint(
    types: &[ScalarType],
    dependencies: &[PlanDependency],
    plan: &CompiledReadPlan,
) -> [u8; 32] {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    hash.update(plan.fingerprint);
    for source in &plan.sources {
        hash.update(source.relation.len().to_le_bytes());
        hash.update(source.relation.as_bytes());
        hash.update(source.alias.len().to_le_bytes());
        hash.update(source.alias.as_bytes());
    }
    hash.update(types.len().to_le_bytes());
    for scalar_type in types {
        let tag = match scalar_type {
            ScalarType::Boolean => 1,
            ScalarType::Integer => 2,
            ScalarType::Text => 3,
            ScalarType::TimestampMillis => 4,
        };
        hash.update([tag]);
    }
    hash.update(dependencies.len().to_le_bytes());
    for dependency in dependencies {
        hash.update(dependency.relation.len().to_le_bytes());
        hash.update(dependency.relation.as_bytes());
        hash.update(dependency.columns.len().to_le_bytes());
        for column in &dependency.columns {
            hash_dependency_column(&mut hash, plan, dependency, column);
        }
    }
    hash.update(plan.output_schema.len().to_le_bytes());
    for column in &plan.output_schema {
        hash.update(column.name.len().to_le_bytes());
        hash.update(column.name.as_bytes());
        hash.update([
            scalar_type_code(Some(column.scalar_type)),
            u8::from(column.nullable),
        ]);
    }
    hash.finalize().into()
}

fn hash_dependency_column(
    hash: &mut sha2::Sha256,
    plan: &CompiledReadPlan,
    dependency: &PlanDependency,
    column: &str,
) {
    hash.update(column.len().to_le_bytes());
    hash.update(column.as_bytes());
    if let Some(descriptor) = plan
        .source_schema
        .iter()
        .find(|relation| relation.name.eq_ignore_ascii_case(&dependency.relation))
        .and_then(|relation| {
            relation
                .columns
                .iter()
                .find(|value| value.name.eq_ignore_ascii_case(column))
        })
    {
        hash.update([
            scalar_type_code(Some(descriptor.scalar_type)),
            u8::from(descriptor.nullable),
        ]);
    }
}

fn bound_fingerprint(template: &[u8; 32], values: &[Scalar]) -> [u8; 32] {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    hash.update(template);
    for value in values {
        match value {
            Scalar::Null => hash.update([0]),
            Scalar::Boolean(boolean_value) => hash.update([1, u8::from(*boolean_value)]),
            Scalar::Integer(integer_value) => {
                hash.update([2]);
                hash.update(integer_value.to_le_bytes());
            }
            Scalar::TimestampMillis(timestamp_millis_value) => {
                hash.update([3]);
                hash.update(timestamp_millis_value.to_le_bytes());
            }
            Scalar::Text(text_value) => {
                hash.update([4]);
                hash.update(text_value.len().to_le_bytes());
                hash.update(text_value.as_bytes());
            }
        }
    }
    hash.finalize().into()
}

fn plan_dependencies(
    plan: &CompiledReadPlan,
    schema: &SnapshotSchema,
) -> Result<Vec<PlanDependency>, QueryReject> {
    let mut columns = BTreeSet::new();
    visit_plan_exprs(plan, &mut |expr| {
        walk_expr(expr, &mut |inner| {
            if let ExprPlan::Column { source, column } = inner
                && let Some(present_source) = plan.sources.get(*source)
            {
                columns.insert((present_source.relation.clone(), *column));
            }
        })
    });
    let mut dependencies = Vec::new();
    for source in &plan.sources {
        let relation = schema
            .relation(&source.relation)
            .ok_or(QueryReject::UnknownIdentifier)?;
        let mut used = columns
            .iter()
            .filter(|(relation_name, _)| relation_name.eq_ignore_ascii_case(&source.relation))
            .map(|(_, column)| {
                relation
                    .columns
                    .get(*column)
                    .map(|descriptor| descriptor.name.clone())
                    .ok_or(QueryReject::UnknownIdentifier)
            })
            .collect::<Result<Vec<_>, _>>()?;
        used.sort();
        used.dedup();
        dependencies.push(PlanDependency {
            relation: source.relation.clone(),
            columns: used,
        });
    }
    Ok(dependencies)
}

fn infer_type(
    expr: &ExprPlan,
    refs: &[(String, RelationSchema)],
) -> Result<ScalarType, QueryReject> {
    let mut current = expr;
    for _ in 0..EXPR_TRAVERSAL_LIMIT {
        match current {
            ExprPlan::Column { source, column } => {
                return refs
                    .get(*source)
                    .and_then(|(_, relation)| relation.columns.get(*column))
                    .map(|item_column| item_column.scalar_type)
                    .ok_or(QueryReject::UnknownIdentifier);
            }
            ExprPlan::Literal(value) => {
                return value.scalar_type().ok_or(QueryReject::UnsupportedAstNode);
            }
            ExprPlan::Parameter { .. } => return Err(QueryReject::UnconstrainedParameter),
            ExprPlan::Unary {
                operator: UnaryKind::Not,
                ..
            }
            | ExprPlan::IsNull { .. } => return Ok(ScalarType::Boolean),
            ExprPlan::Unary { expression, .. } => current = expression,
            ExprPlan::Binary { operator, .. } => return Ok(operator.result_type()),
            ExprPlan::Function {
                function: AggregateKind::Count,
                ..
            } => return Ok(ScalarType::Integer),
            ExprPlan::Function {
                argument: Some(argument),
                ..
            } => current = argument,
            ExprPlan::Function { argument: None, .. } => {
                return Err(QueryReject::UnsupportedAstNode);
            }
        }
    }
    Err(QueryReject::NestingLimit)
}
