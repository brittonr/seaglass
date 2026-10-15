let BoundaryClass =
  [| 'owner_owned, 'shell_owned, 'compatibility_only, 'test_only, 'unallowlisted |]
in

let DependencyFamily =
  [|
    'owner_crate,
    'viewmodel_port,
    'runtime_facade,
    'platform_provider,
    'shell_framework,
    'backend_internal,
    'broad_facade,
  |]
in

let DependencyException = {
  dependent | String,
  target | String,
  family | DependencyFamily,
  class | BoundaryClass,
  owner_boundary | String,
  reason | String,
  cleanup_path | String,
}
in

{
  audited_crates | Array String = [
    "seaglass-web",
    "seaglass-viewmodel",
    "seaglass-pipeline",
    "seaglass-cli",
    "seaglass-mapping",
    "seaglass-validation",
    "seaglass-transformations",
    "seaglass-ui",
  ],

  families | Array DependencyFamily = [
    'owner_crate,
    'viewmodel_port,
    'runtime_facade,
    'platform_provider,
    'shell_framework,
    'backend_internal,
    'broad_facade,
  ],

  required_classes | Array BoundaryClass = [
    'owner_owned,
    'shell_owned,
    'compatibility_only,
    'test_only,
    'unallowlisted,
  ],

  temporary_exceptions | Array DependencyException = [
    {
      dependent = "seaglass-transformations",
      target = "seaglass-transform-polars",
      family = 'backend_internal,
      class = 'compatibility_only,
      owner_boundary = "transformation execution pack",
      reason = "legacy facade delegates concrete Polars transformations during staged split",
      cleanup_path = "move UI metadata callers to seaglass-registry-model before retiring facade imports",
    },
    {
      dependent = "seaglass-validation",
      target = "seaglass-validation-core",
      family = 'owner_crate,
      class = 'compatibility_only,
      owner_boundary = "validation split crates",
      reason = "compatibility facade re-exports split validation owner crates",
      cleanup_path = "keep new internal callers on split crates and retain facade for legacy imports only",
    },
  ],
}
