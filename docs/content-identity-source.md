# Content identity source

Seaglass uses `content-identity-core` only for product-neutral tagged framing and full-width BLAKE3 finalization.

## Reviewed source

- Radicle RID: `rad:zA14jhTdwST4PxPBdsryc4zS7Kpq`
- Read-only adapter: `https://seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq.git`
- Reviewed object: `f4712fb23acfc8333d205f43c9086e8b9d5f2601`
- License: MIT
- Source archive BLAKE3: `83c99a65d2c2200c2763b035cb36411bd8314191d260f586778f802193522546`

Cargo and Nix use this exact object. They do not use GitHub, a sibling path, a branch, or a runtime fallback.

## Seaglass authority

`seaglass-content-identity` keeps these product decisions:

- identity domains and canonical projections;
- structured metadata and accepted canonicalization labels;
- persisted and wire roles;
- cache policy and migration policy;
- legacy `u64` compatibility hints;
- keyed redaction and redaction-key handling;
- authorization, trust, and evidence meaning.

The shared package does not own password hashing, KDFs, credentials, signatures, vault streams, or keyed redaction.

## Approved digest migration

The framing change intentionally changes public Seaglass content digests. For the fixed full-test-harness policy fixture, the legacy digest is:

`99299b672f4a71bfcde91b9dcab411a8f5ee989febf9470d0b6308228a367033`

The reviewed shared-framing digest is:

`05daebbf1300c1c73e011749c4657b055216f4fdbfa486ab84117def833e68cb`

The migration keeps Seaglass domain labels and metadata roles. It moves unkeyed canonicalization labels from `v1` to `v2`. It moves the full-width runtime cache-key prefix from `v2` to `v3`, which prevents old and new cache entries from colliding. Keyed redaction remains local and retains its fixed vector.

## Rollback

Rollback requires a reviewed Seaglass change. Revert the Cargo and Nix source pins together, restore the previous internal framing, rerun compatibility vectors, and apply the product-owned cache or persistence migration policy. Do not add an unpinned source or fallback.
