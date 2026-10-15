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

{
  # GL account code must match NNNN-NNNN format.
  valid_gl_account = fun col =>
    V.matches col "^[0-9]{4}-[0-9]{4}$" "Invalid GL account format in %{col}"
    & { name | force = "gl_account_%{col}", tags | force = ["finance", "gl-account"] },

  # Amount must be strictly positive (> 0).
  positive_amount = fun col =>
    V.check col "%{col} > 0" "Amount in %{col} must be positive"
    & { name | force = "positive_%{col}", tags | force = ["finance", "amount"] },

  # Amount must be non-negative (>= 0).
  non_negative = fun col =>
    V.check col "%{col} >= 0" "Value in %{col} must be non-negative"
    & { name | force = "non_negative_%{col}", tags | force = ["finance", "amount"] },

  # Two columns must balance: ABS(debit - credit) < 0.01.
  balanced = fun debit_col credit_col =>
    V.check debit_col
      "ABS(%{debit_col} - %{credit_col}) < 0.01"
      "Debits (%{debit_col}) and credits (%{credit_col}) must balance"
    & { name | force = "balanced_%{debit_col}_%{credit_col}", tags | force = ["finance", "balance"] },

  # Currency code must be a 3-letter uppercase ISO 4217 code.
  valid_currency = fun col =>
    V.matches col "^[A-Z]{3}$" "Invalid currency code in %{col}"
    & { name | force = "currency_%{col}", tags | force = ["finance", "currency"] },
}
