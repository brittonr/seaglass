let T = import "transforms.ncl" in
{
  version = "0.1.0",
  pipeline = [
    {
      id = "bad-stdlib-helper",
      name = "Bad stdlib helper",
      transformations = T.indexed "not-an-array",
    },
  ],
}
