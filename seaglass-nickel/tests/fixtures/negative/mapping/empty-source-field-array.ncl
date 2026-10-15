{
  metadata = {
    name = "Bad mapping fixture",
    version = "0.1.0",
  },
  source = { format = "csv" },
  target = { format = "json" },
  mappings = [
    {
      source_field = [],
      target_field = "customer_id",
      transformation_type = "copy",
    },
  ],
}
