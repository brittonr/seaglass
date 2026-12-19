# Customer cleanup transcript

This user-facing fixture demonstrates a deterministic cleanup workflow with one CSV input, one passthrough transform, and provenance assertions.

```seaglass
pipeline.new customer-cleanup
input.csv customers examples/audit-receipts/input.csv rows=3 schema=name:string
transform.add normalize Passthrough source=customers
run
assert.output-schema normalize name:string
assert.rows normalize 3
assert.provenance pipeline.fingerprint blake3:pipeline:customer-cleanup
assert.provenance node.fingerprint blake3:node:normalize:Passthrough
assert.provenance schema.fingerprint blake3:schema:fixture
```
