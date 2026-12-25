use super::{
    types::{RelationSchema, valid_identifier},
    *,
};
use sha2::Digest;
use sqlparser::{
    ast::{self, Visit, Visitor},
    dialect::PostgreSqlDialect,
    parser::{Parser, ParserError},
    tokenizer::{Token, Tokenizer},
};
use std::{collections::BTreeSet, ops::ControlFlow};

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

#[derive(Clone, Debug)]
pub struct ReadAst<'a> {
    sql: &'a str,
    statements: Vec<ast::Statement>,
    node_count: usize,
    bind_limit: usize,
}

impl ReadAst<'_> {
    pub fn sql(&self) -> &str {
        self.sql
    }
    pub fn node_count(&self) -> usize {
        self.node_count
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadPlanTemplate {
    plan: CompiledReadPlan,
    parameter_types: Vec<ScalarType>,
    dependencies: Vec<PlanDependency>,
    fingerprint: [u8; 32],
}

impl ReadPlanTemplate {
    pub fn parameter_types(&self) -> &[ScalarType] {
        &self.parameter_types
    }
    pub fn dependencies(&self) -> &[PlanDependency] {
        &self.dependencies
    }
    pub fn fingerprint(&self) -> [u8; 32] {
        self.fingerprint
    }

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
        plan.fingerprint = bound_fingerprint(self.fingerprint, values);
        Ok(plan)
    }
}

impl CompiledReadPlan {
    pub fn output_schema(&self) -> &[ColumnSchema] {
        &self.output_schema
    }
    pub fn bound_params(&self) -> &[Scalar] {
        &self.parameters
    }
    pub fn sources(&self) -> impl Iterator<Item = (&str, &str)> {
        self.sources
            .iter()
            .map(|source| (source.relation.as_str(), source.alias.as_str()))
    }
    pub fn source_schema(&self) -> &[RelationSchema] {
        &self.source_schema
    }
    pub fn dependencies(&self) -> &[PlanDependency] {
        &self.dependencies
    }
    pub fn projection(&self) -> impl Iterator<Item = (&ExprPlan, &ColumnSchema)> {
        self.projection
            .iter()
            .map(|item| (&item.expression, &item.output))
    }
    pub fn selection(&self) -> Option<&ExprPlan> {
        self.selection.as_ref()
    }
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
    pub fn limit_offset(&self) -> (Option<usize>, usize) {
        (self.limit, self.offset)
    }
    pub fn has_aggregates(&self) -> bool {
        self.projection
            .iter()
            .any(|item| contains_aggregate(&item.expression))
    }
    pub fn parameters(&self) -> &[Scalar] {
        &self.parameters
    }
    pub fn parameter_types(&self) -> &[ScalarType] {
        &self.parameter_types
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

fn contains_aggregate(expression: &ExprPlan) -> bool {
    match expression {
        ExprPlan::Function { .. } => true,
        ExprPlan::Unary { expression, .. } | ExprPlan::IsNull { expression, .. } => {
            contains_aggregate(expression)
        }
        ExprPlan::Binary { left, right, .. } => {
            contains_aggregate(left) || contains_aggregate(right)
        }
        _ => false,
    }
}

pub fn parse_read_ast(sql: &str, limits: AstLimits) -> Result<ReadAst<'_>, QueryReject> {
    let limits = validate_ast_limits(limits)?;
    if sql.len() > limits.sql_bytes {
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
    if significant > limits.ast_nodes {
        return Err(QueryReject::AstNodeLimit);
    }
    let mut parser = Parser::new(&dialect)
        .with_recursion_limit(limits.nesting)
        .with_tokens_with_locations(std::mem::take(&mut tokens));
    let statements = parser
        .parse_statements()
        .map_err(|error| map_parse_error(error, limits.nesting))?;
    if statements.len() != 1 {
        return Err(QueryReject::Parse);
    }
    let mut counter = AstCounter {
        count: 0,
        limit: limits.ast_nodes,
        exceeded: false,
    };
    let visit_result = statements.visit(&mut counter);
    if counter.exceeded || visit_result.is_break() {
        return Err(QueryReject::AstNodeLimit);
    }
    let statement = statements.first().ok_or(QueryReject::Parse)?;
    let statement_class = match statement {
        ast::Statement::Query(_) => super::decision::StatementClass::ReadQuery,
        _ => super::decision::StatementClass::MutationOrOther,
    };
    if super::decision::authorize_statement(statement_class).is_err() {
        return Err(QueryReject::ForbiddenStatement);
    }
    let query = match statement {
        ast::Statement::Query(query) => query,
        _ => return Err(QueryReject::ForbiddenStatement),
    };
    validate_query_shape(query, limits)?;
    Ok(ReadAst {
        sql,
        statements,
        node_count: counter.count,
        bind_limit: limits.bind_values,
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
fn validate_ast_limits(limits: AstLimits) -> Result<AstLimits, QueryReject> {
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
        _ => QueryReject::Parse,
    }
}

fn validate_query_shape(query: &ast::Query, limits: AstLimits) -> Result<(), QueryReject> {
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
    let query = match statement {
        sqlparser::ast::Statement::Query(query) => query,
        _ => return Err(QueryReject::ForbiddenStatement),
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
    let fingerprint =
        template_fingerprint(plan.fingerprint, &parameter_types, &dependencies, &plan);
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
    let Some(with) = with else {
        return Ok(Vec::new());
    };
    if with.recursive || with.cte_tables.len() > MAX_CTES {
        return Err(QueryReject::UnsupportedAstNode);
    }
    let mut bindings = Vec::new();
    bindings
        .try_reserve(with.cte_tables.len())
        .map_err(|_| QueryReject::Allocation)?;
    for cte in &with.cte_tables {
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
        validate_query_shape(query, AstLimits::default())?;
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
        let from = select.from.first().ok_or(QueryReject::UnsupportedAstNode)?;
        let source = source_from_factor(&from.relation, schema, &bindings)?;
        bindings.push((name.clone(), source.relation));
    }
    Ok(bindings)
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

fn compile_select(
    query: &ast::Query,
    select: &ast::Select,
    schema: &SnapshotSchema,
    ctes: &[(String, String)],
) -> Result<CompiledReadPlan, QueryReject> {
    let table = select.from.first().ok_or(QueryReject::UnsupportedAstNode)?;
    let mut sources = vec![source_from_factor(&table.relation, schema, ctes)?];
    let mut joins_ast = Vec::new();
    for join in &table.joins {
        let source = source_from_factor(&join.relation, schema, ctes)?;
        let (kind, on) = join_info(&join.join_operator)?;
        joins_ast.push((source, kind, on));
    }
    sources.extend(joins_ast.iter().map(|(source, _, _)| source.clone()));
    let refs = resolve_relations(&sources, schema)?;
    let mut joins = Vec::new();
    for (index, (source, kind, on)) in joins_ast.iter().enumerate() {
        let source_index = index.checked_add(1).ok_or(QueryReject::AstBudget)?;
        // An ON clause sees only the sources up to and including its own right operand.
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
        if source.alias.is_empty() {
            return Err(QueryReject::UnknownIdentifier);
        }
        joins.push(JoinPlan {
            source_index,
            kind: *kind,
            on: expression,
        });
    }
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

fn validate_aggregate_context(
    selection: Option<&ExprPlan>,
    joins: &[JoinPlan],
    group_by: &[ExprPlan],
    projection: &[ProjectionPlan],
    order_by: &[OrderPlan],
) -> Result<(), QueryReject> {
    if selection.is_some_and(contains_aggregate)
        || joins
            .iter()
            .filter_map(|join| join.on.as_ref())
            .any(contains_aggregate)
        || group_by.iter().any(contains_aggregate)
    {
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
        match &item.expression {
            ExprPlan::Function { .. } => {
                if contains_nested_aggregate(&item.expression) {
                    return Err(QueryReject::InvalidProjection);
                }
            }
            expression if group_by.contains(expression) => {}
            _ => return Err(QueryReject::InvalidProjection),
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

fn contains_nested_aggregate(expression: &ExprPlan) -> bool {
    match expression {
        ExprPlan::Function {
            argument: Some(argument),
            ..
        } => contains_aggregate(argument),
        ExprPlan::Function { argument: None, .. } => false,
        ExprPlan::Unary { expression, .. } | ExprPlan::IsNull { expression, .. } => {
            contains_nested_aggregate(expression)
        }
        ExprPlan::Binary { left, right, .. } => {
            contains_nested_aggregate(left) || contains_nested_aggregate(right)
        }
        _ => false,
    }
}

fn source_from_factor(
    factor: &ast::TableFactor,
    schema: &SnapshotSchema,
    ctes: &[(String, String)],
) -> Result<SourcePlan, QueryReject> {
    let kind = match factor {
        ast::TableFactor::Table { .. } => super::decision::SourceFactorKind::SnapshotTable,
        ast::TableFactor::Function { .. } => super::decision::SourceFactorKind::ExternalFunction,
        _ => super::decision::SourceFactorKind::Other,
    };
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
            // Column renames are not applied, so refuse them instead of dropping them.
            && alias.as_ref().is_none_or(|alias| alias.columns.is_empty()) =>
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
                .find(|(name, _)| name.eq_ignore_ascii_case(source_name))
                .map(|(_, relation)| relation.as_str())
                .unwrap_or(source_name);
            let relation_name = schema
                .relation(resolved)
                .map(|relation| relation.name.clone())
                .ok_or(QueryReject::UnknownIdentifier)?;
            let alias = alias
                .as_ref()
                .map_or_else(|| source_name.clone(), |value| value.name.value.clone());
            Ok(SourcePlan {
                relation: relation_name,
                alias,
            })
        }
        _ => Err(QueryReject::UnsupportedAstNode),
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
        _ => Err(QueryReject::UnsupportedAstNode),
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
                for (source_index, (_, relation)) in refs.iter().enumerate() {
                    for (column_index, column) in relation.columns.iter().enumerate() {
                        output.push(ProjectionPlan {
                            expression: ExprPlan::Column {
                                source: source_index,
                                column: column_index,
                            },
                            output: column.clone(),
                        });
                    }
                }
            }
            _ => return Err(QueryReject::UnsupportedAstNode),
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
        _ => infer_type(&expression, refs)?,
    };
    let name = alias
        .map(str::to_owned)
        .unwrap_or_else(|| default_output_name(expr));
    let nullable = match &expression {
        ExprPlan::Column { source, column } => refs
            .get(*source)
            .and_then(|(_, relation)| relation.columns.get(*column))
            .is_none_or(|column| column.nullable),
        ExprPlan::Function {
            function: AggregateKind::Count,
            ..
        } => false,
        _ => true,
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

/// A WHERE or ON clause: anything typed other than boolean is rejected before
/// evaluation, so it cannot pass for an empty result on an empty relation.
fn compile_predicate(
    expr: &ast::Expr,
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<ExprPlan, QueryReject> {
    let expression = compile_expr(expr, refs, schema)?;
    // NULL literals and unbound parameters have no static type; evaluation checks them.
    if !matches!(
        expression,
        ExprPlan::Parameter { .. } | ExprPlan::Literal(Scalar::Null)
    ) && infer_type(&expression, refs)? != ScalarType::Boolean
    {
        return Err(QueryReject::UnsupportedAstNode);
    }
    Ok(expression)
}

/// Resolve one ORDER BY key: a position or a bare output name refers to the
/// projection, anything else to the input relations.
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
        }) => number
            .parse::<usize>()
            .ok()
            .and_then(|position| position.checked_sub(1))
            .and_then(|index| projection.get(index))
            .map(|item| item.expression.clone())
            .ok_or(QueryReject::InvalidProjection),
        ast::Expr::Identifier(name) => {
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
        _ => compile_expr(expr, refs, schema),
    }
}

fn compile_order(
    order: Option<&ast::OrderBy>,
    projection: &[ProjectionPlan],
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<Vec<OrderPlan>, QueryReject> {
    let Some(order) = order else {
        return Ok(Vec::new());
    };
    if order.interpolate.is_some() {
        return Err(QueryReject::UnsupportedAstNode);
    }
    match &order.kind {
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
                    // By default NULL sorts as the lowest value.
                    nulls_first: item.options.nulls_first.unwrap_or(!descending),
                })
            })
            .collect(),
        ast::OrderByKind::All(_) => Err(QueryReject::UnsupportedAstNode),
    }
}

fn compile_limit(limit: Option<&ast::LimitClause>) -> Result<(Option<usize>, usize), QueryReject> {
    let Some(limit) = limit else {
        return Ok((None, 0));
    };
    match limit {
        ast::LimitClause::LimitOffset {
            limit: Some(value),
            offset,
            limit_by,
        } if limit_by.is_empty() => {
            let limit = literal_usize(value)?;
            let offset = offset
                .as_ref()
                .map(|value| literal_usize(&value.value))
                .transpose()?
                .unwrap_or(0);
            Ok((Some(limit), offset))
        }
        ast::LimitClause::OffsetCommaLimit { offset, limit } => {
            Ok((Some(literal_usize(limit)?), literal_usize(offset)?))
        }
        _ => Err(QueryReject::UnsupportedAstNode),
    }
}

fn literal_usize(expr: &ast::Expr) -> Result<usize, QueryReject> {
    match expr {
        ast::Expr::Value(value) => match &value.value {
            ast::Value::Number(number, _) => number
                .parse::<usize>()
                .map_err(|_| QueryReject::UnsupportedAstNode),
            _ => Err(QueryReject::UnsupportedAstNode),
        },
        _ => Err(QueryReject::UnsupportedAstNode),
    }
}

fn compile_expr(
    expr: &ast::Expr,
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<ExprPlan, QueryReject> {
    match expr {
        ast::Expr::Identifier(identifier) => resolve_column(None, &identifier.value, refs),
        ast::Expr::CompoundIdentifier(parts) if parts.len() == 2 => resolve_column(
            parts.first().map(|part| part.value.as_str()),
            parts.get(1).map_or("", |part| part.value.as_str()),
            refs,
        ),
        ast::Expr::Value(ast::ValueWithSpan {
            value: ast::Value::Placeholder(slot),
            ..
        }) => compile_parameter(slot),
        ast::Expr::Value(value) => compile_literal(&value.value),
        ast::Expr::Nested(inner) => compile_expr(inner, refs, schema),
        ast::Expr::UnaryOp { op, expr } => {
            let operator = match op {
                ast::UnaryOperator::Not => UnaryKind::Not,
                ast::UnaryOperator::Plus => UnaryKind::Plus,
                ast::UnaryOperator::Minus => UnaryKind::Minus,
                _ => return Err(QueryReject::UnsupportedAstNode),
            };
            Ok(ExprPlan::Unary {
                operator,
                expression: Box::new(compile_expr(expr, refs, schema)?),
            })
        }
        ast::Expr::BinaryOp { left, op, right } => {
            let operator = match op {
                ast::BinaryOperator::And => BinaryKind::And,
                ast::BinaryOperator::Or => BinaryKind::Or,
                ast::BinaryOperator::Eq => BinaryKind::Eq,
                ast::BinaryOperator::NotEq => BinaryKind::NotEq,
                ast::BinaryOperator::Lt => BinaryKind::Lt,
                ast::BinaryOperator::LtEq => BinaryKind::LtEq,
                ast::BinaryOperator::Gt => BinaryKind::Gt,
                ast::BinaryOperator::GtEq => BinaryKind::GtEq,
                ast::BinaryOperator::Plus => BinaryKind::Add,
                ast::BinaryOperator::Minus => BinaryKind::Subtract,
                ast::BinaryOperator::Multiply => BinaryKind::Multiply,
                ast::BinaryOperator::Divide => BinaryKind::Divide,
                _ => return Err(QueryReject::UnsupportedAstNode),
            };
            Ok(ExprPlan::Binary {
                operator,
                left: Box::new(compile_expr(left, refs, schema)?),
                right: Box::new(compile_expr(right, refs, schema)?),
            })
        }
        ast::Expr::IsNull(target) => Ok(ExprPlan::IsNull {
            expression: Box::new(compile_expr(target, refs, schema)?),
            negated: false,
        }),
        ast::Expr::IsNotNull(target) => Ok(ExprPlan::IsNull {
            expression: Box::new(compile_expr(target, refs, schema)?),
            negated: true,
        }),
        ast::Expr::Function(function) => compile_aggregate(function, refs, schema),
        _ => Err(QueryReject::UnsupportedAstNode),
    }
}

fn resolve_column(
    qualifier: Option<&str>,
    name: &str,
    refs: &[(String, RelationSchema)],
) -> Result<ExprPlan, QueryReject> {
    let mut found = None;
    for (source, (alias, relation)) in refs.iter().enumerate() {
        if qualifier.is_some_and(|qualifier| {
            !alias.eq_ignore_ascii_case(qualifier) && !relation.name.eq_ignore_ascii_case(qualifier)
        }) {
            continue;
        }
        for (column, descriptor) in relation.columns.iter().enumerate() {
            if descriptor.name.eq_ignore_ascii_case(name) {
                if found.is_some() {
                    return Err(QueryReject::UnknownIdentifier);
                }
                found = Some(ExprPlan::Column { source, column });
            }
        }
    }
    found.ok_or(QueryReject::UnknownIdentifier)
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
        ast::Value::Boolean(value) => Scalar::Boolean(*value),
        ast::Value::Number(value, _) => Scalar::Integer(
            value
                .parse::<i64>()
                .map_err(|_| QueryReject::UnsupportedAstNode)?,
        ),
        ast::Value::SingleQuotedString(value) => Scalar::Text(value.as_str().into()),
        _ => return Err(QueryReject::UnsupportedAstNode),
    };
    Ok(ExprPlan::Literal(scalar))
}

fn compile_aggregate(
    function: &ast::Function,
    refs: &[(String, RelationSchema)],
    schema: &SnapshotSchema,
) -> Result<ExprPlan, QueryReject> {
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
    let Some(kind) = super::decision::authorize_aggregate_function(&name) else {
        return Err(QueryReject::UnsupportedAstNode);
    };
    let argument = match &function.args {
        ast::FunctionArguments::List(args)
            if args.clauses.is_empty()
                && args.duplicate_treatment.is_none()
                && args.args.len() == 1 =>
        {
            match args.args.first() {
                Some(ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Wildcard))
                    if kind == AggregateKind::Count =>
                {
                    None
                }
                Some(ast::FunctionArg::Unnamed(ast::FunctionArgExpr::Expr(expr))) => {
                    Some(Box::new(compile_expr(expr, refs, schema)?))
                }
                _ => return Err(QueryReject::UnsupportedAstNode),
            }
        }
        _ => return Err(QueryReject::UnsupportedAstNode),
    };
    Ok(ExprPlan::Function {
        function: kind,
        argument,
    })
}

fn infer_parameter_types(
    plan: &CompiledReadPlan,
    limit: usize,
) -> Result<Vec<ScalarType>, QueryReject> {
    let mut indices = BTreeSet::new();
    visit_plan_exprs(plan, &mut |expr| {
        collect_parameter_indices(expr, &mut indices)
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
        if let ExprPlan::Binary {
            operator,
            left,
            right,
        } = expr
        {
            let is_comparison = matches!(
                operator,
                BinaryKind::Eq
                    | BinaryKind::NotEq
                    | BinaryKind::Lt
                    | BinaryKind::LtEq
                    | BinaryKind::Gt
                    | BinaryKind::GtEq
            );
            if !is_comparison {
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
            if let Some(candidate) = candidate {
                if inferred.is_some() && inferred != Some(candidate) {
                    conflict = true;
                }
                inferred = Some(candidate);
            }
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
    let mut indices = BTreeSet::new();
    collect_parameter_indices(expr, &mut indices);
    for index in indices {
        if !plan.projection.iter().any(|projection| matches!(&projection.expression, ExprPlan::Parameter { index: candidate } if *candidate == index)) { continue; }
        let inferred = infer_parameter_from_expression(index, plan);
        if let Some(slot) = types.get_mut(index) {
            if slot.is_none() {
                *slot = inferred;
            } else if inferred.is_some()
                && *slot != inferred
                && let Some(conflict) = conflicts.get_mut(index)
            {
                *conflict = true;
            }
        }
    }
}

fn collect_parameter_indices(expr: &ExprPlan, indices: &mut BTreeSet<usize>) {
    match expr {
        ExprPlan::Parameter { index } => {
            indices.insert(*index);
        }
        ExprPlan::Unary { expression, .. } | ExprPlan::IsNull { expression, .. } => {
            collect_parameter_indices(expression, indices)
        }
        ExprPlan::Binary { left, right, .. } => {
            collect_parameter_indices(left, indices);
            collect_parameter_indices(right, indices);
        }
        ExprPlan::Function {
            argument: Some(argument),
            ..
        } => collect_parameter_indices(argument, indices),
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
        ExprPlan::Unary {
            operator,
            expression,
        } => constrain_expression(
            expression,
            match operator {
                UnaryKind::Not => Some(ScalarType::Boolean),
                _ => Some(ScalarType::Integer),
            },
            plan,
            types,
            conflicts,
        ),
        ExprPlan::IsNull { expression, .. } => {
            constrain_expression(expression, None, plan, types, conflicts)
        }
        ExprPlan::Binary {
            operator,
            left,
            right,
        } => {
            let is_comparison = matches!(
                operator,
                BinaryKind::Eq
                    | BinaryKind::NotEq
                    | BinaryKind::Lt
                    | BinaryKind::LtEq
                    | BinaryKind::Gt
                    | BinaryKind::GtEq
            );
            let boolean_context = matches!(operator, BinaryKind::And | BinaryKind::Or);
            let integer_context = matches!(
                operator,
                BinaryKind::Add | BinaryKind::Subtract | BinaryKind::Multiply | BinaryKind::Divide
            );
            let left_type = known_type(left, plan);
            let right_type = known_type(right, plan);
            if is_comparison
                && left_type.is_some()
                && right_type.is_some()
                && left_type != right_type
            {
                constrain_expression(left, None, plan, types, conflicts);
                constrain_expression(right, None, plan, types, conflicts);
                return;
            }
            let expected = if boolean_context {
                Some(ScalarType::Boolean)
            } else if integer_context {
                Some(ScalarType::Integer)
            } else {
                right_type.or(left_type)
            };
            constrain_expression(left, expected, plan, types, conflicts);
            constrain_expression(right, expected, plan, types, conflicts);
        }
        ExprPlan::Function {
            function: AggregateKind::Sum,
            argument: Some(argument),
        } => constrain_expression(argument, Some(ScalarType::Integer), plan, types, conflicts),
        _ => {}
    }
}

fn infer_plan_type(
    expr: &ExprPlan,
    plan: &CompiledReadPlan,
    parameters: &[ScalarType],
) -> Result<ScalarType, QueryReject> {
    match expr {
        ExprPlan::Column { source, column } => plan
            .sources
            .get(*source)
            .and_then(|source| {
                plan.source_schema
                    .iter()
                    .find(|relation| relation.name.eq_ignore_ascii_case(&source.relation))
            })
            .and_then(|relation| relation.columns.get(*column))
            .map(|column| column.scalar_type)
            .ok_or(QueryReject::UnknownIdentifier),
        ExprPlan::Literal(value) => value.scalar_type().ok_or(QueryReject::UnsupportedAstNode),
        ExprPlan::Parameter { index } => parameters
            .get(*index)
            .copied()
            .ok_or(QueryReject::ParameterIndex),
        ExprPlan::Unary {
            operator: UnaryKind::Not,
            ..
        }
        | ExprPlan::IsNull { .. } => Ok(ScalarType::Boolean),
        ExprPlan::Unary { expression, .. } => infer_plan_type(expression, plan, parameters),
        ExprPlan::Binary {
            operator:
                BinaryKind::And
                | BinaryKind::Or
                | BinaryKind::Eq
                | BinaryKind::NotEq
                | BinaryKind::Lt
                | BinaryKind::LtEq
                | BinaryKind::Gt
                | BinaryKind::GtEq,
            ..
        } => Ok(ScalarType::Boolean),
        ExprPlan::Binary {
            operator:
                BinaryKind::Add | BinaryKind::Subtract | BinaryKind::Multiply | BinaryKind::Divide,
            ..
        } => Ok(ScalarType::Integer),
        ExprPlan::Function {
            function: AggregateKind::Count | AggregateKind::Sum,
            ..
        } => Ok(ScalarType::Integer),
        ExprPlan::Function {
            argument: Some(argument),
            ..
        } => infer_plan_type(argument, plan, parameters),
        ExprPlan::Function { argument: None, .. } => Err(QueryReject::UnsupportedAstNode),
    }
}

fn constrain_expression(
    expr: &ExprPlan,
    expected: Option<ScalarType>,
    plan: &CompiledReadPlan,
    types: &mut [Option<ScalarType>],
    conflicts: &mut [bool],
) {
    match expr {
        ExprPlan::Parameter { index } => {
            if let (Some(slot), Some(conflict), Some(expected)) =
                (types.get_mut(*index), conflicts.get_mut(*index), expected)
            {
                if slot.is_none() {
                    *slot = Some(expected);
                } else if *slot != Some(expected) {
                    *conflict = true;
                }
            }
        }
        ExprPlan::Unary {
            operator,
            expression,
        } => constrain_expression(
            expression,
            Some(match operator {
                UnaryKind::Not => ScalarType::Boolean,
                _ => ScalarType::Integer,
            }),
            plan,
            types,
            conflicts,
        ),
        ExprPlan::Binary {
            operator,
            left,
            right,
        } => {
            let boolean_context = matches!(operator, BinaryKind::And | BinaryKind::Or);
            let integer_context = matches!(
                operator,
                BinaryKind::Add | BinaryKind::Subtract | BinaryKind::Multiply | BinaryKind::Divide
            );
            let left_type = known_type(left, plan);
            let right_type = known_type(right, plan);
            let is_comparison = matches!(
                operator,
                BinaryKind::Eq
                    | BinaryKind::NotEq
                    | BinaryKind::Lt
                    | BinaryKind::LtEq
                    | BinaryKind::Gt
                    | BinaryKind::GtEq
            );
            if is_comparison
                && left_type.is_some()
                && right_type.is_some()
                && left_type != right_type
            {
                constrain_expression(left, None, plan, types, conflicts);
                constrain_expression(right, None, plan, types, conflicts);
                return;
            }
            let expected = if boolean_context {
                Some(ScalarType::Boolean)
            } else if integer_context {
                Some(ScalarType::Integer)
            } else {
                right_type.or(left_type)
            };
            constrain_expression(left, expected, plan, types, conflicts);
            constrain_expression(right, expected, plan, types, conflicts);
        }
        ExprPlan::IsNull { expression, .. } => {
            constrain_expression(expression, None, plan, types, conflicts)
        }
        ExprPlan::Function {
            argument: Some(argument),
            ..
        } => constrain_expression(argument, expected, plan, types, conflicts),
        _ => {}
    }
}

fn known_type(expr: &ExprPlan, plan: &CompiledReadPlan) -> Option<ScalarType> {
    match expr {
        ExprPlan::Column { source, column } => plan
            .sources
            .get(*source)
            .and_then(|source| {
                plan.source_schema
                    .iter()
                    .find(|relation| relation.name.eq_ignore_ascii_case(&source.relation))
            })
            .and_then(|relation| relation.columns.get(*column))
            .map(|column| column.scalar_type),
        ExprPlan::Literal(value) => value.scalar_type(),
        ExprPlan::Unary {
            operator: UnaryKind::Not,
            ..
        }
        | ExprPlan::Binary {
            operator:
                BinaryKind::And
                | BinaryKind::Or
                | BinaryKind::Eq
                | BinaryKind::NotEq
                | BinaryKind::Lt
                | BinaryKind::LtEq
                | BinaryKind::Gt
                | BinaryKind::GtEq,
            ..
        }
        | ExprPlan::IsNull { .. } => Some(ScalarType::Boolean),
        ExprPlan::Unary { expression, .. } => known_type(expression, plan),
        ExprPlan::Binary {
            operator:
                BinaryKind::Add | BinaryKind::Subtract | BinaryKind::Multiply | BinaryKind::Divide,
            ..
        } => Some(ScalarType::Integer),
        ExprPlan::Function {
            function: AggregateKind::Count | AggregateKind::Sum,
            ..
        } => Some(ScalarType::Integer),
        ExprPlan::Function {
            function: AggregateKind::Min | AggregateKind::Max,
            argument: Some(argument),
        } => known_type(argument, plan),
        _ => None,
    }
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
    plan_fingerprint: [u8; 32],
    types: &[ScalarType],
    dependencies: &[PlanDependency],
    plan: &CompiledReadPlan,
) -> [u8; 32] {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    hash.update(plan_fingerprint);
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

fn bound_fingerprint(template: [u8; 32], values: &[Scalar]) -> [u8; 32] {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    hash.update(template);
    for value in values {
        match value {
            Scalar::Null => hash.update([0]),
            Scalar::Boolean(value) => hash.update([1, u8::from(*value)]),
            Scalar::Integer(value) => {
                hash.update([2]);
                hash.update(value.to_le_bytes());
            }
            Scalar::TimestampMillis(value) => {
                hash.update([3]);
                hash.update(value.to_le_bytes());
            }
            Scalar::Text(value) => {
                hash.update([4]);
                hash.update(value.len().to_le_bytes());
                hash.update(value.as_bytes());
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
        collect_column_ids(expr, &plan.sources, &mut columns)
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

fn collect_column_ids(
    expr: &ExprPlan,
    sources: &[SourcePlan],
    columns: &mut BTreeSet<(String, usize)>,
) {
    match expr {
        ExprPlan::Column { source, column } => {
            if let Some(source) = sources.get(*source) {
                columns.insert((source.relation.clone(), *column));
            }
        }
        ExprPlan::Unary { expression, .. } | ExprPlan::IsNull { expression, .. } => {
            collect_column_ids(expression, sources, columns)
        }
        ExprPlan::Binary { left, right, .. } => {
            collect_column_ids(left, sources, columns);
            collect_column_ids(right, sources, columns);
        }
        ExprPlan::Function {
            argument: Some(argument),
            ..
        } => collect_column_ids(argument, sources, columns),
        _ => {}
    }
}

fn infer_type(
    expr: &ExprPlan,
    refs: &[(String, RelationSchema)],
) -> Result<ScalarType, QueryReject> {
    match expr {
        ExprPlan::Column { source, column } => refs
            .get(*source)
            .and_then(|(_, relation)| relation.columns.get(*column))
            .map(|column| column.scalar_type)
            .ok_or(QueryReject::UnknownIdentifier),
        ExprPlan::Literal(value) => value.scalar_type().ok_or(QueryReject::UnsupportedAstNode),
        ExprPlan::Parameter { .. } => Err(QueryReject::UnconstrainedParameter),
        ExprPlan::Unary {
            operator: UnaryKind::Not,
            ..
        }
        | ExprPlan::Binary {
            operator:
                BinaryKind::And
                | BinaryKind::Or
                | BinaryKind::Eq
                | BinaryKind::NotEq
                | BinaryKind::Lt
                | BinaryKind::LtEq
                | BinaryKind::Gt
                | BinaryKind::GtEq,
            ..
        }
        | ExprPlan::IsNull { .. } => Ok(ScalarType::Boolean),
        ExprPlan::Unary { expression, .. } => infer_type(expression, refs),
        ExprPlan::Binary {
            operator:
                BinaryKind::Add | BinaryKind::Subtract | BinaryKind::Multiply | BinaryKind::Divide,
            ..
        } => Ok(ScalarType::Integer),
        ExprPlan::Function {
            function: AggregateKind::Count,
            ..
        } => Ok(ScalarType::Integer),
        ExprPlan::Function {
            argument: Some(argument),
            ..
        } => infer_type(argument, refs),
        ExprPlan::Function { argument: None, .. } => Err(QueryReject::UnsupportedAstNode),
    }
}
