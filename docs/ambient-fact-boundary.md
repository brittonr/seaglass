# Ambient fact boundary

`docs/ambient-fact-boundary-allowlist.ncl` is the typed manifest for ambient facts that remain outside proof-grade deterministic execution. The checker fails any new match unless it is classified in that manifest.

Run:

```sh
scripts/check-ambient-fact-boundary.rs --self-test
scripts/check-ambient-fact-boundary.rs
```

Classifications mean:

- `allowed-shell`: a shell captures time, IDs, randomness, or defaults before passing explicit facts into a deterministic core.
- `observational`: timing is used only for measurement/logging and must not enter outputs, receipts, hashes, cache keys, or replay decisions.
- `compatibility`: legacy wrappers retain ambient defaults but are not proof-grade evidence.
- `test-support`, `docs-example`, and `third-party-patch`: non-production proof surfaces that must not be cited as replay proof without a proof-grade path.

The checker intentionally treats `Utc::now`, `SystemTime::now`, `Instant::now`, `Uuid::new_v4`, `rand` entry points, default SQL engine factories, and `ExecutionOptions::default()` as proof-boundary facts. A passing checker is not itself replay proof; it is evidence that ambient fact use is explicitly classified and reviewable.
