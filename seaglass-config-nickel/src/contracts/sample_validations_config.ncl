# Contract for sample_validations.ncl config structure.

{
  SampleValidation = {
    name | String,
    condition | String,
    error_message | String,
    description | String,
    mode | String,
    tags | Array String,
    color | String | optional,
    index | Number,
  },

  SampleValidationsConfig = {
    validations | Array SampleValidation,
  },
}