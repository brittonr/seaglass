# Common pipeline patterns for Seaglass.
#
# Import this in your pipeline .ncl files:
#   let P = import "patterns.ncl" in ...

let T = import "transforms.ncl" in

{
  # A minimal pipeline skeleton. Merge with your nodes:
  #   P.pipeline "0.1.0" "My pipeline" [node1, node2]
  pipeline = fun ver desc nodes => {
    version = ver,
    metadata = { description = desc },
    pipeline = nodes,
  },

  # A node with auto-indexed transformations.
  node = fun id_val name_val transforms => {
    id = id_val,
    name = name_val,
    transformations = T.indexed transforms,
  },

  # A node that reads from another node.
  node_from = fun id_val name_val source transforms => {
    id = id_val,
    name = name_val,
    input_source = source,
    transformations = T.indexed transforms,
  },

  # CSV I/O config.
  csv_io = fun input output => {
    io = {
      input_files = [input],
      output_file = output,
      input_format = "csv",
      output_format = "csv",
      delimiter = ",",
      has_header = true,
    },
  },
}
