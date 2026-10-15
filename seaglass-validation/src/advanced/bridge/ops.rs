fn binary_op_str(op: &sqlparser::ast::BinaryOperator) -> &'static str {
    match op {
        sqlparser::ast::BinaryOperator::Eq => "=",
        sqlparser::ast::BinaryOperator::NotEq => "!=",
        sqlparser::ast::BinaryOperator::Lt => "<",
        sqlparser::ast::BinaryOperator::LtEq => "<=",
        sqlparser::ast::BinaryOperator::Gt => ">",
        sqlparser::ast::BinaryOperator::GtEq => ">=",
        sqlparser::ast::BinaryOperator::And => "AND",
        sqlparser::ast::BinaryOperator::Or => "OR",
        sqlparser::ast::BinaryOperator::Plus => "+",
        sqlparser::ast::BinaryOperator::Minus => "-",
        sqlparser::ast::BinaryOperator::Multiply => "*",
        sqlparser::ast::BinaryOperator::Divide => "/",
        sqlparser::ast::BinaryOperator::Modulo => "%",
        sqlparser::ast::BinaryOperator::StringConcat => "||",
        sqlparser::ast::BinaryOperator::PGRegexMatch => "MATCHES",
        sqlparser::ast::BinaryOperator::PGRegexNotMatch => "NOT MATCHES",
        _ => "UNKNOWN",
    }
}

fn unary_op_str(op: &sqlparser::ast::UnaryOperator) -> &'static str {
    match op {
        sqlparser::ast::UnaryOperator::Not => "NOT",
        sqlparser::ast::UnaryOperator::Minus => "-",
        sqlparser::ast::UnaryOperator::Plus => "+",
        _ => "UNKNOWN",
    }
}
