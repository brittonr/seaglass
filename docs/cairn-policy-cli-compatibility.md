# Cairn policy CLI compatibility

The generated policy bundle is at `cairn-policy/generated/cairn-policy.json`. This public checkout does not distribute private lifecycle packages. The `.cairn/` native layout described by the compatibility wrapper applies only when an operator supplies a separate lifecycle workspace; it is not a prerequisite for ordinary product use.

The repository flake pins the compatible Cairn source. Do not use an ambient host `cairn` binary for lifecycle work.

## Supported validation entrypoints

Run direct validation through the pinned package:

```sh
nix run .#cairn -- validate --root .
```

Run the repository compatibility wrapper inside the pinned development shell:

```sh
nix develop -c cargo run --quiet \
  -p seaglass-script-tools \
  --bin check-cairn-policy-cli-compatibility \
  -- validate --root .
```

The wrapper uses `cairn` on `PATH`. The Nix shell supplies the flake-pinned binary. Set `CAIRN_BIN` only to an executable that matches the checked-in policy schema and native layout.

## Evidence fields

The wrapper emits one JSON evidence line with these fields:

- `policy_path`: The checked-in policy path.
- `policy_schema_class`: The detected policy schema class.
- `cairn_binary`: The selected executable.
- `binary_source_class`: The selected executable source class.
- `compatibility_status`: The preflight or validation result.
- `diagnostic`: The bounded result or next action.

## Fail-closed behavior

If the selected CLI cannot decode the policy or native layout, the wrapper reports a compatibility or validation failure. Do not classify that result as an active-change defect.

## Policy refresh

Use Nix to update the `cairn` input. Never edit `flake.lock` manually. Export the base policy from that exact Cairn revision, then render the typed Seaglass Nickel overlay.
