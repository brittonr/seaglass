# Seaglass finance domain validation helpers.
#
# Import this in your pipeline .ncl files:
#   let F = import "validations_finance.ncl" in ...
#
# Use alongside base validations:
#   let V = import "validations.ncl" in
#   let F = import "validations_finance.ncl" in
#   validations = V.with_indices [
#     V.not_null "account" "Account required",
#     F.valid_gl_account "account",
#     F.positive_amount "debit",
#   ],

let V = import "validations.ncl" in

# Share finance-specific report metadata across custom numeric checks.
let finance_rule = fun rule_name expr msg desc fld labels =>
  V.rule rule_name expr msg {
    mode = "collect",
    description = desc,
    severity = "error",
    column = fld,
    enabled = true,
    active = true,
    tags = labels,
    index = 0,
  }
in

{
  # GL account code must match NNNN-NNNN format.
  valid_gl_account = fun col =>
    V.matches col "^[0-9]{4}-[0-9]{4}$" "Invalid GL account format in %{col}"
    & { name | force = "gl_account_%{col}", tags | force = ["finance", "gl-account"] },

  # Amount must be strictly positive (> 0).
  positive_amount = fun col =>
    finance_rule "positive_%{col}" "%{V.sql_field col} > 0"
      "Amount in %{col} must be positive"
      "Require a positive amount in %{col}" col ["finance", "amount"],

  # Amount must be non-negative (>= 0).
  non_negative = fun col =>
    finance_rule "non_negative_%{col}" "%{V.sql_field col} >= 0"
      "Value in %{col} must be non-negative"
      "Require a non-negative amount in %{col}" col ["finance", "amount"],

  # Two columns must balance: ABS(debit - credit) < 0.01.
  balanced = fun debit_col credit_col =>
    finance_rule "balanced_%{debit_col}_%{credit_col}"
      "ABS(%{V.sql_field debit_col} - %{V.sql_field credit_col}) < 0.01"
      "Debits (%{debit_col}) and credits (%{credit_col}) must balance"
      "Check the balance between %{debit_col} and %{credit_col}"
      debit_col ["finance", "balance"],

  # Currency code must be a 3-letter uppercase ISO 4217 code.
  valid_currency = fun col =>
    V.matches col "^[A-Z]{3}$" "Invalid currency code in %{col}"
    & { name | force = "currency_%{col}", tags | force = ["finance", "currency"] },
}
