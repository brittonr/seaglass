# Regression: unsupported transform bug report

A minimized bug-report transcript should preserve the user-visible reproduction, the structured failure, and the recovery stanza that proves subsequent transcript state still executes deterministically.

```seaglass:error
pipeline.new bug-report-unsupported-transform
input.csv customers examples/audit-receipts/input.csv rows=2 schema=name:string
transform.add broken MissingTransform source=customers
assert.error unsupported-transformation
assert.contains transform.kind
```

```seaglass
pipeline.new bug-report-recovery
input.csv customers examples/audit-receipts/input.csv rows=2 schema=name:string
transform.add normalize Passthrough source=customers
run
assert.rows normalize 2
assert.provenance schema.fingerprint blake3:schema:fixture
```
