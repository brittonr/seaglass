/// Closed, typed rewrite catalog. Each entry is a pure text-to-text function
/// with a preservation argument and a non-preserving counterpart used by the
/// negative controls.

/// Rewrite families in the closed catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    ConjunctReorder,
    TautologyIntroduction,
    JoinOperandSwap,
    SortInvariance,
    ProjectionCommutation,
    /// EET expression rewrites (Jiang and Su, OSDI 2024); see `eet.rs`.
    ExpressionEquivalence,
}

impl Family {
    pub const ALL: [Family; 6] = [
        Family::ConjunctReorder,
        Family::TautologyIntroduction,
        Family::JoinOperandSwap,
        Family::SortInvariance,
        Family::ProjectionCommutation,
        Family::ExpressionEquivalence,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::ConjunctReorder => "conjunct-reorder",
            Family::TautologyIntroduction => "tautology-introduction",
            Family::JoinOperandSwap => "join-operand-swap",
            Family::SortInvariance => "sort-invariance",
            Family::ProjectionCommutation => "projection-commutation",
            Family::ExpressionEquivalence => "expression-equivalence",
        }
    }

    /// Why applying this rewrite cannot change the result multiset.
    pub fn preservation_argument(self) -> &'static str {
        match self {
            Family::ConjunctReorder => {
                "logical AND is commutative, so the filtered row set is unchanged"
            }
            Family::TautologyIntroduction => {
                "1 = 1 evaluates true for every row, so conjoining it filters nothing"
            }
            Family::JoinOperandSwap => {
                "an inner join with a constant-true equality condition is a full cross product, which is symmetric in its operands"
            }
            Family::SortInvariance => {
                "ORDER BY changes row order only; multiset comparison ignores order"
            }
            Family::ExpressionEquivalence => {
                "true_expr(p) is TRUE and false_expr(p) is FALSE under three-valued logic, so conjoining or disjoining them, or using them as a CASE WHEN condition, selects the original expression; a CASE WHEN whose branches are copies of one expression equals that expression for any condition"
            }
            Family::ProjectionCommutation => {
                "swapping projected columns permutes each row's cells; the comparator un-permutes before comparing"
            }
        }
    }
}

/// One catalog entry: the preserving rewrite plus a deliberately broken
/// counterpart that must diverge (negative control).
#[derive(Clone, Copy)]
pub struct RewriteEntry {
    pub family: Family,
}

impl RewriteEntry {
    /// Apply the result-preserving rewrite. Returns None when the shape is
    /// outside the entry's supported surface.
    pub fn apply(&self, sql: &str) -> Option<String> {
        match self.family {
            Family::ConjunctReorder => conjunct_reorder(sql),
            Family::TautologyIntroduction => tautology_introduce(sql),
            Family::JoinOperandSwap => join_operand_swap(sql),
            Family::SortInvariance => remove_order_by(sql),
            Family::ProjectionCommutation => swap_first_two_projections(sql),
            // EET rewrites typed expression trees, so the driver composes
            // it from the structured plan, like the join operand swap.
            Family::ExpressionEquivalence => None,
        }
    }

    /// Apply the intentionally non-preserving counterpart. Must produce a
    /// detectable divergence on the same shapes where `apply` succeeds.
    pub fn non_equivalent(&self, sql: &str) -> Option<String> {
        match self.family {
            Family::ConjunctReorder => replace_first_and_with_or(sql),
            Family::TautologyIntroduction => contradiction_introduce(sql),
            Family::JoinOperandSwap => left_join_operand_swap(sql),
            Family::SortInvariance => append_limit_one(sql),
            Family::ProjectionCommutation => drop_second_projection(sql),
            Family::ExpressionEquivalence => None,
        }
    }

    /// Column permutation to undo after execution, if any.
    pub fn column_permutation(&self) -> Option<(usize, usize)> {
        match self.family {
            Family::ProjectionCommutation => Some((0, 1)),
            _ => None,
        }
    }
}

pub fn catalog() -> [RewriteEntry; Family::ALL.len()] {
    Family::ALL.map(RewriteEntry::new)
}

impl RewriteEntry {
    fn new(family: Family) -> Self {
        Self { family }
    }
}

const WHERE_KEYWORD: &str = " WHERE ";
const ORDER_BY_KEYWORD: &str = " ORDER BY ";
const AND_SEPARATOR: &str = " AND ";
const ON_KEYWORD: &str = " ON ";

fn split_where_tail(sql: &str) -> Option<(&str, &str, Option<&str>)> {
    let where_pos = sql.find(WHERE_KEYWORD)?;
    let head = &sql[..where_pos];
    let tail = &sql[where_pos + WHERE_KEYWORD.len()..];
    match tail.find(ORDER_BY_KEYWORD) {
        Some(order_pos) => Some((
            head,
            &tail[..order_pos],
            Some(&tail[order_pos + ORDER_BY_KEYWORD.len()..]),
        )),
        None => Some((head, tail, None)),
    }
}

fn reassemble(head: &str, predicate: &str, order_by: Option<&str>) -> String {
    let mut out = format!("{head} WHERE {predicate}");
    if let Some(order) = order_by {
        out.push_str(ORDER_BY_KEYWORD);
        out.push_str(order);
    }
    out
}

fn conjunct_reorder(sql: &str) -> Option<String> {
    let (head, predicate, order_by) = split_where_tail(sql)?;
    if !predicate.contains(AND_SEPARATOR) || predicate.contains(" OR ") {
        return None;
    }
    let mut parts: Vec<&str> = predicate.split(AND_SEPARATOR).collect();
    parts.reverse();
    Some(reassemble(head, &parts.join(AND_SEPARATOR), order_by))
}

fn tautology_introduce(sql: &str) -> Option<String> {
    const TAUTOLOGY: &str = "1 = 1";
    if let Some((head, predicate, order_by)) = split_where_tail(sql) {
        return Some(reassemble(
            head,
            &format!("{predicate}{AND_SEPARATOR}{TAUTOLOGY}"),
            order_by,
        ));
    }
    // No WHERE clause: introduce one.
    sql.find(ORDER_BY_KEYWORD)
        .map(|order_pos| {
            format!(
                "{}{WHERE_KEYWORD}{TAUTOLOGY}{ORDER_BY_KEYWORD}{}",
                &sql[..order_pos],
                &sql[order_pos + ORDER_BY_KEYWORD.len()..]
            )
        })
        .or_else(|| Some(format!("{sql}{WHERE_KEYWORD}{TAUTOLOGY}")))
}

fn join_operand_swap(sql: &str) -> Option<String> {
    swap_join_operands(sql, " JOIN ")
}

fn remove_order_by(sql: &str) -> Option<String> {
    let order_pos = sql.find(ORDER_BY_KEYWORD)?;
    Some(sql[..order_pos].to_string())
}

fn swap_first_two_projections(sql: &str) -> Option<String> {
    const SELECT_KEYWORD: &str = "SELECT ";
    const FROM_KEYWORD: &str = " FROM ";
    let select_start = sql.find(SELECT_KEYWORD)? + SELECT_KEYWORD.len();
    let from_pos = sql.find(FROM_KEYWORD)?;
    let projection = &sql[select_start..from_pos];
    let mut columns: Vec<&str> = projection.split(", ").collect();
    if columns.len() < 2usize {
        return None;
    }
    columns.swap(0, 1);
    Some(format!(
        "{}{}{}",
        &sql[..select_start],
        columns.join(", "),
        &sql[from_pos..]
    ))
}

fn replace_first_and_with_or(sql: &str) -> Option<String> {
    let (head, predicate, order_by) = split_where_tail(sql)?;
    let and_pos = predicate.find(AND_SEPARATOR)?;
    let broken = format!(
        "{}OR{}",
        &predicate[..and_pos],
        &predicate[and_pos + AND_SEPARATOR.len()..]
    );
    Some(reassemble(head, &broken, order_by))
}

fn contradiction_introduce(sql: &str) -> Option<String> {
    tautology_introduce(sql).map(|rewritten| rewritten.replace("1 = 1", "1 = 0"))
}

fn left_join_operand_swap(sql: &str) -> Option<String> {
    // Convert the swapped inner join into a LEFT JOIN: operand order matters
    // for outer joins, so this is a genuine non-equivalent counterpart.
    swap_join_operands(sql, " JOIN ").map(|swapped| swapped.replacen(" JOIN ", " LEFT JOIN ", 1))
}

/// Swap the two operands of a single join, preserving each operand's full
/// text including any alias.
fn swap_join_operands(sql: &str, join_keyword: &str) -> Option<String> {
    const FROM_KEYWORD: &str = " FROM ";
    let from_pos = sql.find(FROM_KEYWORD)? + FROM_KEYWORD.len();
    let join_pos = sql.find(join_keyword)?;
    if join_pos < from_pos {
        return None;
    }
    let on_pos = sql[join_pos..].find(ON_KEYWORD)? + join_pos;
    let left = sql[from_pos..join_pos].trim();
    let right = sql[join_pos + join_keyword.len()..on_pos].trim();
    if left.is_empty() || right.is_empty() || left.contains(',') || right.contains(',') {
        return None;
    }
    Some(format!(
        "{}{} {} {}{}",
        &sql[..from_pos],
        right,
        join_keyword.trim(),
        left,
        &sql[on_pos..]
    ))
}

fn append_limit_one(sql: &str) -> Option<String> {
    Some(format!("{sql} LIMIT 1"))
}

fn drop_second_projection(sql: &str) -> Option<String> {
    const SELECT_KEYWORD: &str = "SELECT ";
    const FROM_KEYWORD: &str = " FROM ";
    let select_start = sql.find(SELECT_KEYWORD)? + SELECT_KEYWORD.len();
    let from_pos = sql.find(FROM_KEYWORD)?;
    let projection = &sql[select_start..from_pos];
    let mut columns: Vec<&str> = projection.split(", ").collect();
    if columns.len() < 2usize {
        return None;
    }
    columns.remove(1);
    Some(format!(
        "{}{}{}",
        &sql[..select_start],
        columns.join(", "),
        &sql[from_pos..]
    ))
}
