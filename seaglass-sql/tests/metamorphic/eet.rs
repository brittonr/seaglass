/// Equivalent Expression Transformation (EET; Jiang and Su, OSDI 2024,
/// Section 3.2 and Table 2). Every expression of a generated query is
/// rewritten into a semantically equivalent but structurally different form;
/// the transformed query must return the original result multiset.
///
/// Rule numbers follow Table 2 of the paper:
/// 1. `p` -> `false_expr(p') OR p`
/// 2. `p` -> `true_expr(p') AND p`
/// 3. `e` -> `CASE WHEN false_expr(p) THEN e' ELSE e END`
/// 4. `e` -> `CASE WHEN true_expr(p) THEN e ELSE e' END`
/// 5. `e` -> `CASE WHEN p THEN copy(e) ELSE e END`
/// 6. `e` -> `CASE WHEN p THEN e ELSE copy(e) END`
/// 7. CASE-inapplicable expressions (the FROM relation, ORDER BY terms) stay
///    unchanged.
///
/// where `true_expr(p) = p OR (NOT p) OR (p IS NULL)` (always TRUE),
/// `false_expr(p) = p AND (NOT p) AND (p IS NOT NULL)` (always FALSE), their
/// operands are shuffled (Eq. 6), `p` and `p'` are random booleans, and `e'`
/// is a random expression of `e`'s type.

/// Depth cap for random `p`, `p'`, and `e'`; the same value as the
/// self-oracle predicate-depth cap.
const MAX_EET_EXPRESSION_DEPTH: usize = 3usize;
/// Cap on transformed expression nodes per rewritten query.
const MAX_EET_REWRITES: usize = 6usize;
/// Independently seeded EET rewrites per plan.
const EET_VARIANTS_PER_PLAN: u64 = 4u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EetBounds {
    pub max_expression_depth: usize,
    pub max_rewrites: usize,
}

impl Default for EetBounds {
    fn default() -> Self {
        Self {
            max_expression_depth: MAX_EET_EXPRESSION_DEPTH,
            max_rewrites: MAX_EET_REWRITES,
        }
    }
}

/// Fail closed on bounds outside the declared caps, naming the dimension.
pub fn validate_eet_bounds(bounds: &EetBounds) -> Result<(), String> {
    if bounds.max_expression_depth == 0usize
        || bounds.max_expression_depth > MAX_EET_EXPRESSION_DEPTH
    {
        return Err(format!(
            "EET expression depth cap {} must be within 1..={MAX_EET_EXPRESSION_DEPTH}",
            bounds.max_expression_depth
        ));
    }
    if bounds.max_rewrites == 0usize || bounds.max_rewrites > MAX_EET_REWRITES {
        return Err(format!(
            "EET rewrite count cap {} must be within 1..={MAX_EET_REWRITES}",
            bounds.max_rewrites
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqlType {
    Int,
    Text,
    Bool,
}

const EMP_COLUMNS: [(&str, SqlType); 4] = [
    ("id", SqlType::Int),
    ("dept", SqlType::Text),
    ("salary", SqlType::Int),
    ("active", SqlType::Bool),
];
const DEPT_COLUMNS: [(&str, SqlType); 3] = [
    ("id", SqlType::Int),
    ("name", SqlType::Text),
    ("budget", SqlType::Int),
];
const TEXT_LITERALS: [&str; 4] = ["eng", "ops", "sales", "x"];
const MAX_INT_LITERAL: u64 = 210u64;

fn table_columns(table: &str) -> Option<&'static [(&'static str, SqlType)]> {
    match table {
        FIXTURE_EMP => Some(&EMP_COLUMNS),
        FIXTURE_DEPT => Some(&DEPT_COLUMNS),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareOp {
    Eq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
}

impl CompareOp {
    const ALL: [CompareOp; 6] = [
        CompareOp::Eq,
        CompareOp::NotEq,
        CompareOp::Lt,
        CompareOp::LtEq,
        CompareOp::Gt,
        CompareOp::GtEq,
    ];

    fn sql(self) -> &'static str {
        match self {
            CompareOp::Eq => "=",
            CompareOp::NotEq => "<>",
            CompareOp::Lt => "<",
            CompareOp::LtEq => "<=",
            CompareOp::Gt => ">",
            CompareOp::GtEq => ">=",
        }
    }

    fn parse(token: &str) -> Option<CompareOp> {
        CompareOp::ALL.into_iter().find(|op| op.sql() == token)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithOp {
    Add,
    Sub,
}

/// Typed expression tree for EET. Rendering parenthesizes every compound
/// node so the rewritten text never depends on operator precedence.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Column(String, SqlType),
    Int(i64),
    Text(String),
    Bool(bool),
    Compare(CompareOp, Box<Expr>, Box<Expr>),
    Arith(ArithOp, Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    IsNull(Box<Expr>),
    IsNotNull(Box<Expr>),
    Case {
        condition: Box<Expr>,
        then: Box<Expr>,
        otherwise: Box<Expr>,
    },
}

impl Expr {
    pub fn sql_type(&self) -> SqlType {
        match self {
            Expr::Column(_, sql_type) => *sql_type,
            Expr::Int(_) | Expr::Arith(..) => SqlType::Int,
            Expr::Text(_) => SqlType::Text,
            Expr::Bool(_)
            | Expr::Compare(..)
            | Expr::And(..)
            | Expr::Or(..)
            | Expr::Not(_)
            | Expr::IsNull(_)
            | Expr::IsNotNull(_) => SqlType::Bool,
            Expr::Case { then, .. } => then.sql_type(),
        }
    }

    pub fn depth(&self) -> usize {
        let child_depth = match self {
            Expr::Column(..) | Expr::Int(_) | Expr::Text(_) | Expr::Bool(_) => 0usize,
            Expr::Compare(_, left, right)
            | Expr::Arith(_, left, right)
            | Expr::And(left, right)
            | Expr::Or(left, right) => left.depth().max(right.depth()),
            Expr::Not(inner) | Expr::IsNull(inner) | Expr::IsNotNull(inner) => inner.depth(),
            Expr::Case {
                condition,
                then,
                otherwise,
            } => condition.depth().max(then.depth()).max(otherwise.depth()),
        };
        child_depth.saturating_add(1usize)
    }

    pub fn render(&self, mutation: EetMutation) -> String {
        self.render_in(mutation, false)
    }

    /// `in_case_condition` is true inside a CASE WHEN condition, where the
    /// seeded mutation mistranslates IS NULL.
    fn render_in(&self, mutation: EetMutation, in_case_condition: bool) -> String {
        let render = |expr: &Expr| expr.render_in(mutation, in_case_condition);
        match self {
            Expr::Column(name, _) => name.clone(),
            Expr::Int(value) => value.to_string(),
            Expr::Text(value) => format!("'{value}'"),
            Expr::Bool(value) => if *value { "TRUE" } else { "FALSE" }.to_string(),
            Expr::Compare(op, left, right) => {
                format!("({} {} {})", render(left), op.sql(), render(right))
            }
            Expr::Arith(op, left, right) => {
                let symbol = match op {
                    ArithOp::Add => "+",
                    ArithOp::Sub => "-",
                };
                format!("({} {symbol} {})", render(left), render(right))
            }
            Expr::And(left, right) => format!("({} AND {})", render(left), render(right)),
            Expr::Or(left, right) => format!("({} OR {})", render(left), render(right)),
            Expr::Not(inner) => format!("(NOT {})", render(inner)),
            Expr::IsNull(inner) => {
                if in_case_condition && mutation == EetMutation::CaseConditionIsNullFlipped {
                    format!("({} IS NOT NULL)", render(inner))
                } else {
                    format!("({} IS NULL)", render(inner))
                }
            }
            Expr::IsNotNull(inner) => format!("({} IS NOT NULL)", render(inner)),
            Expr::Case {
                condition,
                then,
                otherwise,
            } => format!(
                "CASE WHEN {} THEN {} ELSE {} END",
                condition.render_in(mutation, true),
                render(then),
                render(otherwise)
            ),
        }
    }
}

/// Seeded mistranslation applied when rendering the transformed query, in
/// the style of the TLP and NoREC seeded mutations: the production
/// translator is untouched; the hook renders what a translator with the bug
/// would evaluate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EetMutation {
    None,
    /// `x IS NULL` inside a CASE WHEN condition evaluates as
    /// `x IS NOT NULL`.
    CaseConditionIsNullFlipped,
}

/// SplitMix64: a tiny deterministic generator so one proptest-chosen seed
/// drives every random choice of an EET rewrite.
pub struct EetRng(u64);

impl EetRng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// Uniform index below `bound` (which must be non-zero).
    pub fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).unwrap_or(u64::MAX).max(1u64);
        usize::try_from(self.next_u64() % bound).unwrap_or(0usize)
    }

    pub fn coin(&mut self) -> bool {
        self.next_u64() & 1u64 == 1u64
    }
}

/// Random expression generator over one table's typed columns.
pub struct ExprGenerator<'a> {
    columns: &'a [(&'static str, SqlType)],
    max_depth: usize,
}

impl ExprGenerator<'_> {
    fn columns_of(&self, sql_type: SqlType) -> Vec<&'static str> {
        self.columns
            .iter()
            .filter(|(_, column_type)| *column_type == sql_type)
            .map(|(name, _)| *name)
            .collect()
    }

    fn int_literal(rng: &mut EetRng) -> Expr {
        let value = rng.next_u64() % (MAX_INT_LITERAL + 1u64);
        Expr::Int(i64::try_from(value).unwrap_or(0i64))
    }

    fn leaf(&self, rng: &mut EetRng, sql_type: SqlType) -> Expr {
        let columns = self.columns_of(sql_type);
        if !columns.is_empty() && rng.coin() {
            let name = columns[rng.below(columns.len())];
            return Expr::Column(name.to_string(), sql_type);
        }
        match sql_type {
            SqlType::Int => Self::int_literal(rng),
            SqlType::Text => Expr::Text(TEXT_LITERALS[rng.below(TEXT_LITERALS.len())].to_string()),
            SqlType::Bool => Expr::Bool(rng.coin()),
        }
    }

    /// Comparison of depth `depth` (at least 2): a generated operand of
    /// depth `depth - 1` against a literal.
    fn comparison(&self, rng: &mut EetRng, depth: usize) -> Expr {
        let child_depth = depth.saturating_sub(1usize).max(1usize);
        if rng.coin() {
            let op = CompareOp::ALL[rng.below(CompareOp::ALL.len())];
            let left = self.generate(rng, SqlType::Int, child_depth);
            Expr::Compare(op, Box::new(left), Box::new(Self::int_literal(rng)))
        } else {
            let op = if rng.coin() {
                CompareOp::Eq
            } else {
                CompareOp::NotEq
            };
            let left = self.generate(rng, SqlType::Text, child_depth);
            let right = Expr::Text(TEXT_LITERALS[rng.below(TEXT_LITERALS.len())].to_string());
            Expr::Compare(op, Box::new(left), Box::new(right))
        }
    }

    /// Random expression of `sql_type` with depth at most `depth`.
    pub fn generate(&self, rng: &mut EetRng, sql_type: SqlType, depth: usize) -> Expr {
        let depth = depth.min(self.max_depth);
        if depth <= 1usize {
            return self.leaf(rng, sql_type);
        }
        let child = depth - 1usize;
        match sql_type {
            SqlType::Int => match rng.below(4usize) {
                0 => self.leaf(rng, sql_type),
                1 | 2 => {
                    let op = if rng.coin() {
                        ArithOp::Add
                    } else {
                        ArithOp::Sub
                    };
                    Expr::Arith(
                        op,
                        Box::new(self.generate(rng, SqlType::Int, child)),
                        Box::new(self.generate(rng, SqlType::Int, child)),
                    )
                }
                _ => self.random_case(rng, sql_type, child),
            },
            SqlType::Text => {
                if rng.coin() {
                    self.leaf(rng, sql_type)
                } else {
                    self.random_case(rng, sql_type, child)
                }
            }
            SqlType::Bool => match rng.below(8usize) {
                0 => self.leaf(rng, sql_type),
                1 | 7 => self.comparison(rng, depth),
                2 => Expr::And(
                    Box::new(self.generate(rng, SqlType::Bool, child)),
                    Box::new(self.generate(rng, SqlType::Bool, child)),
                ),
                3 => Expr::Or(
                    Box::new(self.generate(rng, SqlType::Bool, child)),
                    Box::new(self.generate(rng, SqlType::Bool, child)),
                ),
                4 => Expr::Not(Box::new(self.generate(rng, SqlType::Bool, child))),
                5 => {
                    let operand_type =
                        [SqlType::Int, SqlType::Text, SqlType::Bool][rng.below(3usize)];
                    let operand = self.generate(rng, operand_type, child);
                    if rng.coin() {
                        Expr::IsNull(Box::new(operand))
                    } else {
                        Expr::IsNotNull(Box::new(operand))
                    }
                }
                _ => self.random_case(rng, sql_type, child),
            },
        }
    }

    fn random_case(&self, rng: &mut EetRng, sql_type: SqlType, child: usize) -> Expr {
        Expr::Case {
            condition: Box::new(self.generate(rng, SqlType::Bool, child)),
            then: Box::new(self.generate(rng, sql_type, child)),
            otherwise: Box::new(self.generate(rng, sql_type, child)),
        }
    }
}

/// Table 2 rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EetRule {
    FalseExprOr,
    TrueExprAnd,
    CaseFalseExprElse,
    CaseTrueExprThen,
    CaseRandomCopyThen,
    CaseRandomCopyElse,
    Unchanged,
}

impl EetRule {
    pub const ALL: [EetRule; 7] = [
        EetRule::FalseExprOr,
        EetRule::TrueExprAnd,
        EetRule::CaseFalseExprElse,
        EetRule::CaseTrueExprThen,
        EetRule::CaseRandomCopyThen,
        EetRule::CaseRandomCopyElse,
        EetRule::Unchanged,
    ];

    pub fn name(self) -> &'static str {
        match self {
            EetRule::FalseExprOr => "rule-1-false-expr-or",
            EetRule::TrueExprAnd => "rule-2-true-expr-and",
            EetRule::CaseFalseExprElse => "rule-3-case-false-expr",
            EetRule::CaseTrueExprThen => "rule-4-case-true-expr",
            EetRule::CaseRandomCopyThen => "rule-5-case-copy-then",
            EetRule::CaseRandomCopyElse => "rule-6-case-copy-else",
            EetRule::Unchanged => "rule-7-unchanged",
        }
    }
}

/// Fold three operands into a left-nested binary chain after shuffling
/// them (Eq. 6: AND/OR operands commute).
fn shuffled_chain(
    rng: &mut EetRng,
    mut operands: Vec<Expr>,
    join: fn(Box<Expr>, Box<Expr>) -> Expr,
) -> Expr {
    for index in (1usize..operands.len()).rev() {
        let other = rng.below(index + 1usize);
        operands.swap(index, other);
    }
    let mut iter = operands.into_iter();
    let first = iter.next().unwrap_or(Expr::Bool(true));
    iter.fold(first, |acc, next| join(Box::new(acc), Box::new(next)))
}

/// `p OR (NOT p) OR (p IS NULL)`: TRUE for every row (Eq. 9).
pub fn true_expr(rng: &mut EetRng, p: &Expr) -> Expr {
    shuffled_chain(
        rng,
        vec![
            p.clone(),
            Expr::Not(Box::new(p.clone())),
            Expr::IsNull(Box::new(p.clone())),
        ],
        Expr::Or,
    )
}

/// `p AND (NOT p) AND (p IS NOT NULL)`: FALSE for every row (Eq. 10).
pub fn false_expr(rng: &mut EetRng, p: &Expr) -> Expr {
    shuffled_chain(
        rng,
        vec![
            p.clone(),
            Expr::Not(Box::new(p.clone())),
            Expr::IsNotNull(Box::new(p.clone())),
        ],
        Expr::And,
    )
}

/// Applies Table 2 rules to the expressions of one query under a rewrite
/// budget, recording which rules fired.
pub struct EetRewriter<'a> {
    rng: EetRng,
    generator: ExprGenerator<'a>,
    rewrites_left: usize,
    pub applied: std::collections::BTreeMap<EetRule, usize>,
}

impl<'a> EetRewriter<'a> {
    pub fn new(seed: u64, columns: &'a [(&'static str, SqlType)], bounds: &EetBounds) -> Self {
        Self {
            rng: EetRng::new(seed),
            generator: ExprGenerator {
                columns,
                max_depth: bounds.max_expression_depth,
            },
            rewrites_left: bounds.max_rewrites,
            applied: std::collections::BTreeMap::new(),
        }
    }

    pub fn rewrites_used(&self) -> usize {
        self.applied
            .iter()
            .filter(|(rule, _)| **rule != EetRule::Unchanged)
            .map(|(_, count)| *count)
            .sum()
    }

    fn record(&mut self, rule: EetRule) {
        let count = self.applied.entry(rule).or_insert(0usize);
        *count = count.saturating_add(1usize);
    }

    /// Record rule 7 for a CASE-inapplicable expression.
    pub fn keep_inapplicable(&mut self) {
        self.record(EetRule::Unchanged);
    }

    fn random(&mut self, sql_type: SqlType) -> Expr {
        let depth = 1usize + self.rng.below(self.generator.max_depth);
        self.generator.generate(&mut self.rng, sql_type, depth)
    }

    /// Apply `rule` to `expr` (whose children are already transformed).
    pub fn apply_rule(&mut self, rule: EetRule, expr: Expr) -> Expr {
        let sql_type = expr.sql_type();
        match rule {
            EetRule::FalseExprOr => {
                let p = self.random(SqlType::Bool);
                Expr::Or(Box::new(false_expr(&mut self.rng, &p)), Box::new(expr))
            }
            EetRule::TrueExprAnd => {
                let p = self.random(SqlType::Bool);
                Expr::And(Box::new(true_expr(&mut self.rng, &p)), Box::new(expr))
            }
            EetRule::CaseFalseExprElse => {
                let p = self.random(SqlType::Bool);
                let other = self.random(sql_type);
                Expr::Case {
                    condition: Box::new(false_expr(&mut self.rng, &p)),
                    then: Box::new(other),
                    otherwise: Box::new(expr),
                }
            }
            EetRule::CaseTrueExprThen => {
                let p = self.random(SqlType::Bool);
                let other = self.random(sql_type);
                Expr::Case {
                    condition: Box::new(true_expr(&mut self.rng, &p)),
                    then: Box::new(expr),
                    otherwise: Box::new(other),
                }
            }
            // Rules 5 and 6 differ only in which branch holds the deep copy;
            // the copy and the original render identically.
            EetRule::CaseRandomCopyThen | EetRule::CaseRandomCopyElse => {
                let p = self.random(SqlType::Bool);
                Expr::Case {
                    condition: Box::new(p),
                    then: Box::new(expr.clone()),
                    otherwise: Box::new(expr),
                }
            }
            EetRule::Unchanged => expr,
        }
    }

    /// Transform `expr` bottom-up: children first, then this node with a
    /// random applicable rule while the rewrite budget lasts.
    pub fn transform(&mut self, expr: &Expr) -> Expr {
        let rebuilt = match expr {
            Expr::Column(..) | Expr::Int(_) | Expr::Text(_) | Expr::Bool(_) => expr.clone(),
            Expr::Compare(op, left, right) => Expr::Compare(
                *op,
                Box::new(self.transform(left)),
                Box::new(self.transform(right)),
            ),
            Expr::Arith(op, left, right) => Expr::Arith(
                *op,
                Box::new(self.transform(left)),
                Box::new(self.transform(right)),
            ),
            Expr::And(left, right) => Expr::And(
                Box::new(self.transform(left)),
                Box::new(self.transform(right)),
            ),
            Expr::Or(left, right) => Expr::Or(
                Box::new(self.transform(left)),
                Box::new(self.transform(right)),
            ),
            Expr::Not(inner) => Expr::Not(Box::new(self.transform(inner))),
            Expr::IsNull(inner) => Expr::IsNull(Box::new(self.transform(inner))),
            Expr::IsNotNull(inner) => Expr::IsNotNull(Box::new(self.transform(inner))),
            Expr::Case {
                condition,
                then,
                otherwise,
            } => Expr::Case {
                condition: Box::new(self.transform(condition)),
                then: Box::new(self.transform(then)),
                otherwise: Box::new(self.transform(otherwise)),
            },
        };
        // Skip some nodes so the budget spreads over the whole query rather
        // than the first leaves of a post-order walk.
        if self.rewrites_left == 0usize || !self.rng.coin() {
            return rebuilt;
        }
        // Rules 1-6 apply to booleans; rules 3-6 to every other type.
        let first_rule = if rebuilt.sql_type() == SqlType::Bool {
            0usize
        } else {
            2usize
        };
        let rule = EetRule::ALL[first_rule + self.rng.below(6usize - first_rule)];
        self.rewrites_left -= 1usize;
        self.record(rule);
        self.apply_rule(rule, rebuilt)
    }
}

/// Parse a generated predicate (`atom ((AND | OR) atom)*`, atoms
/// `col IS [NOT] NULL` or `col <op> literal`) into a typed tree. Returns None
/// outside that grammar.
pub fn parse_generated_predicate(
    predicate: &str,
    columns: &[(&'static str, SqlType)],
) -> Option<Expr> {
    let disjuncts = predicate
        .split(" OR ")
        .map(|disjunct| {
            disjunct
                .split(" AND ")
                .map(|atom| parse_atom(atom.trim(), columns))
                .collect::<Option<Vec<_>>>()
                .and_then(|atoms| {
                    atoms
                        .into_iter()
                        .reduce(|acc, next| Expr::And(Box::new(acc), Box::new(next)))
                })
        })
        .collect::<Option<Vec<_>>>()?;
    disjuncts
        .into_iter()
        .reduce(|acc, next| Expr::Or(Box::new(acc), Box::new(next)))
}

fn parse_column(name: &str, columns: &[(&'static str, SqlType)]) -> Option<Expr> {
    columns
        .iter()
        .find(|(column, _)| *column == name)
        .map(|(column, sql_type)| Expr::Column((*column).to_string(), *sql_type))
}

fn parse_atom(atom: &str, columns: &[(&'static str, SqlType)]) -> Option<Expr> {
    if let Some(column) = atom.strip_suffix(" IS NOT NULL") {
        return parse_column(column, columns).map(|expr| Expr::IsNotNull(Box::new(expr)));
    }
    if let Some(column) = atom.strip_suffix(" IS NULL") {
        return parse_column(column, columns).map(|expr| Expr::IsNull(Box::new(expr)));
    }
    let mut parts = atom.splitn(3usize, ' ');
    let column = parse_column(parts.next()?, columns)?;
    let op = CompareOp::parse(parts.next()?)?;
    let literal = parts.next()?;
    let value = match column.sql_type() {
        SqlType::Int => Expr::Int(literal.parse().ok()?),
        SqlType::Text => Expr::Text(literal.strip_prefix('\'')?.strip_suffix('\'')?.to_string()),
        SqlType::Bool => match literal {
            "true" | "TRUE" => Expr::Bool(true),
            "false" | "FALSE" => Expr::Bool(false),
            _ => return None,
        },
    };
    Some(Expr::Compare(op, Box::new(column), Box::new(value)))
}

/// An EET-transformed query and the rules that produced it.
#[derive(Clone, Debug)]
pub struct EetRewrite {
    pub sql: String,
    pub rules: std::collections::BTreeMap<EetRule, usize>,
}

/// Why EET did not produce a rewrite for a plan.
#[derive(Clone, Debug, PartialEq)]
pub enum EetInapplicable {
    /// Shape outside EET's single-table surface (join plans).
    Shape,
    /// The plan reached a construct EET cannot type; reported as skipped.
    Unsupported(String),
}

impl QueryPlan {
    /// EET-transformed SQL for this plan under `seed`, rendered through
    /// `mutation`.
    pub fn to_sql_expression_equivalent(
        &self,
        seed: u64,
        bounds: &EetBounds,
        mutation: EetMutation,
    ) -> Result<EetRewrite, EetInapplicable> {
        if self.has_join() {
            return Err(EetInapplicable::Shape);
        }
        let columns = table_columns(self.table).ok_or_else(|| {
            EetInapplicable::Unsupported(format!("no EET column types for table {}", self.table))
        })?;
        let mut rewriter = EetRewriter::new(seed, columns, bounds);
        let mut projections = Vec::with_capacity(self.projections.len());
        for name in &self.projections {
            let column = parse_column(name, columns).ok_or_else(|| {
                EetInapplicable::Unsupported(format!("projection {name} has no EET type"))
            })?;
            let transformed = rewriter.transform(&column);
            projections.push(if transformed == column {
                (*name).to_string()
            } else {
                format!("{} AS {name}", transformed.render(mutation))
            });
        }
        // Rule 7: the FROM relation is CASE-inapplicable.
        rewriter.keep_inapplicable();
        let mut sql = format!("SELECT {} FROM {}", projections.join(", "), self.table);
        if let Some(predicate) = &self.predicate {
            let parsed = parse_generated_predicate(predicate, columns).ok_or_else(|| {
                EetInapplicable::Unsupported(format!(
                    "predicate {predicate:?} is outside the EET predicate grammar"
                ))
            })?;
            sql.push_str(" WHERE ");
            sql.push_str(&rewriter.transform(&parsed).render(mutation));
        }
        if let Some(order_by) = self.order_by {
            // Rule 7: ORDER BY names an output column.
            rewriter.keep_inapplicable();
            sql.push_str(" ORDER BY ");
            sql.push_str(order_by);
        }
        Ok(EetRewrite {
            sql,
            rules: rewriter.applied,
        })
    }

    /// Deliberately non-equivalent counterpart: conjoin `false_expr(p')`, so
    /// the rewritten query returns no rows.
    pub fn to_sql_expression_non_equivalent(&self, seed: u64) -> Option<String> {
        if self.has_join() {
            return None;
        }
        let columns = table_columns(self.table)?;
        let mut rng = EetRng::new(seed);
        let generator = ExprGenerator {
            columns,
            max_depth: MAX_EET_EXPRESSION_DEPTH,
        };
        let p = generator.generate(&mut rng, SqlType::Bool, MAX_EET_EXPRESSION_DEPTH);
        let contradiction = false_expr(&mut rng, &p).render(EetMutation::None);
        let mut sql = format!("SELECT {} FROM {}", self.projections.join(", "), self.table);
        match &self.predicate {
            Some(predicate) => sql.push_str(&format!(" WHERE {contradiction} AND ({predicate})")),
            None => sql.push_str(&format!(" WHERE {contradiction}")),
        }
        if let Some(order_by) = self.order_by {
            sql.push_str(" ORDER BY ");
            sql.push_str(order_by);
        }
        Some(sql)
    }
}

/// Seeds of the independent EET variants run for one plan.
pub fn eet_variant_seeds(plan_seed: u64) -> impl Iterator<Item = u64> {
    (0u64..EET_VARIANTS_PER_PLAN).map(move |offset| plan_seed.wrapping_add(offset))
}
