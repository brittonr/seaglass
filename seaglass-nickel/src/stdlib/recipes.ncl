# Seaglass transform composition recipes.
#
# Multi-step transform sequences as single function calls.
# Each recipe returns an indexed array of transforms.
#
# Import this in your pipeline .ncl files:
#   let R = import "recipes.ncl" in ...
#
# Recipes return arrays, so they concatenate with @:
#   R.normalize_phone "phone" @ R.clean_email "email"

let T = import "transforms.ncl" in

{
  # Normalize a phone number: trim whitespace, strip non-digit characters.
  normalize_phone = fun col => T.indexed [
    T.trim col,
    T.replace col "[^0-9]" "",
  ],

  # Clean an address field: trim, normalize whitespace, uppercase.
  clean_address = fun col => T.indexed [
    T.trim col,
    T.normalize_ws col,
    T.upper col,
  ],

  # Standardize a name field: trim and capitalize.
  standardize_name = fun col => T.indexed [
    T.trim col,
    T.capitalize col,
  ],

  # Clean an email field: trim and lowercase.
  clean_email = fun col => T.indexed [
    T.trim col,
    T.lower col,
  ],
}
