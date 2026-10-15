# Seaglass Cairn policy

`default.ncl` is the typed Seaglass overlay. It adds the repository's explicit traceability profile to `generated/cairn-policy.base.json`; `generated/cairn-policy.json` is the runtime bundle consumed by Cairn.

The base JSON is a provenance-preserved export from the Cairn revision locked by `flake.lock`. It is generated interoperability input rather than a human-authored configuration surface. Do not hand-edit either generated JSON file.

Refresh in this order:

1. Refresh the locked Cairn input with Nix when intentionally upgrading Cairn.
2. Export that locked input's policy to `cairn-policy/generated/cairn-policy.base.json`.
3. Export the typed overlay through the flake-pinned Cairn package from a clean directory. The clean copy avoids admitting unrelated checkout symlinks into Nickel's bounded import walk:

   ```sh
   (
     set -eu
     repo="$PWD"
     scratch="$(mktemp -d)"
     trap 'rm -rf "$scratch"' EXIT
     cp -R cairn-policy "$scratch/"
     chmod -R u+w "$scratch/cairn-policy"
     (
       cd "$scratch"
       nix run "$repo#cairn" -- policy export \
         --source cairn-policy/default.ncl \
         --output cairn-policy/generated/cairn-policy.json
     )
     cp "$scratch/cairn-policy/generated/cairn-policy.json" \
       cairn-policy/generated/cairn-policy.json
   )
   ```

4. Run the repository-owned sandbox check:

   ```sh
   nix build .#checks.x86_64-linux.cairn-traceability --no-link -L
   ```

The check re-renders and compares the policy. It validates every supported workflow profile and rejects missing, malformed, unsafe, and unsupported workflow settings.

The check also compares profile roots with Cargo workspace membership and runs pinned Cairn validation and coverage. Cairn's full policy decoder is exercised without ambient sibling state.

The Seaglass profile lists every non-vendored Cargo workspace member plus bounded repository tool and test roots. It deliberately excludes `.cairn/archive`, generated artifacts, `vendor`, build outputs, dependency trees, and broad repository-root scanning. The flake compares this root set with `Cargo.toml` and fails if workspace membership drifts.

Traceability coverage proves declared source linkage only. It does not prove requirement satisfaction, implementation correctness, test completeness, proof soundness, lifecycle readiness, or release eligibility.
