# Datalog analysis evaluation (brittonr/seaglass#1)

`seaglass-datalog-analysis` is an internal, bounded prototype that evaluates a small
function-free Datalog fragment over explicitly supplied node snapshots. It answers one
question before any engine choice or public rule syntax: does recursive derivation with
bounded failure explanations earn integration with Seaglass validation?

It is not wired into validation, planning, or execution. It loads nothing, has no rule
syntax, and never changes a validation verdict. Every run returns an advisory
`AnalysisReport` bound to exact inputs.

## Fragment

- Typed relations with declared column types (`Int`, `Text`); a rule's head and body atoms
  must agree with those declarations.
- Positive recursion only. Negation, aggregation, comparison constraints, arithmetic, and
  function symbols are outside the fragment and are refused with a named
  `UnsupportedForm`.
- Rules are safe: every head variable is bound by a positive body atom, and no rule can
  invent domain values.
- Equality is value equality. NULL never matches NULL and never joins, mirroring SQL
  three-valued logic; NULLs in a column a rule reads make that rule's results
  unavailable rather than silently partial.
- Set semantics for derived relations; each input row keeps its occurrence identity, so a
  feedback relation can cite the distinct rows that derived a violation even when two rows
  carry identical payloads.

## Inputs and outcomes

Snapshots are supplied explicitly; the evaluator never loads a pipeline or calls a
connector. Each slot is one of complete, missing, unavailable (named reason), or partial,
and every snapshot carries a digest that must match the request. The report distinguishes:

- a completed fixpoint with no violations,
- a completed fixpoint with violations (counted exactly, listed up to a limit),
- unavailable inputs, stale inputs, unsupported inputs, and an unsupported program,
- evaluation that stopped because a resource budget ran out,
- an explanation that was cut because its step limit was reached, which is distinct from
  incomplete evaluation.

Missing, unfinished, or exhausted analysis never means "passed".

## Explanations

Each listed violation carries the rules that derived it and the record references that
supported each step, in deterministic order. Record values are withheld unless the caller
asks for them, so a default report can be logged. Explanations are bounded by a step limit,
and a truncated explanation is reported as truncated rather than complete.

## Measurements

Measured with the ignored harness (`cargo test -p seaglass-datalog-analysis --all-features
--test polars_comparison -- --ignored --nocapture`) on the shared 32-core workstation in a
debug build. "Polars joins" is the same closure computed by iterated Polars joins.

Generated forests (each row points to a random earlier row):

| Rows | Closure tuples | Rounds | Extract | Evaluate | Evaluate peak | Polars joins | Polars peak |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2,000 | 15,519 | 16 | 2.2 ms | 65 ms | 4.8 MiB | 196 ms | 12.2 MiB |
| 20,000 | 201,621 | 21 | 20 ms | 944 ms | 41 MiB | 1,580 ms | 46 MiB |
| 100,000 | 1,170,041 | 26 | 96 ms | 6.8 s | 307 MiB | 11.4 s | 286 MiB |

Generated chains (the worst case: one round per row):

| Rows | Closure tuples | Rounds | Evaluate | Evaluate peak | Polars joins | Polars peak |
| --- | --- | --- | --- | --- | --- | --- |
| 1,000 | 499,500 | 1,000 | 2.3 s | 109 MiB | 201 s | 141 MiB |
| 2,000 | 1,999,000 | 2,000 | 11.5 s | 436 MiB | 1,517 s | 558 MiB |

Explanation cost, same graphs:

| Case | Bounded report (100 listed, 64 steps) | All violations explained | JSON per violation |
| --- | --- | --- | --- |
| forest 2k | 4.4 ms, 98 KB | 161 ms, 52 MiB, 27 MB JSON | 1.7 KB |
| forest 20k | 115 ms, 98 KB | 2.8 s, 780 MiB, 438 MB JSON | 2.2 KB |
| forest 100k | 1.3 s, 98 KB | not measured | not measured |
| chain 1k | 950 ms, 197 KB | 70 s, 6.4 GiB, 5.4 GB JSON | 10.8 KB |

Row-local and one-hop overlap with existing validation:

| Rows | Prototype | Existing Polars row checks |
| --- | --- | --- |
| 20,000 | 67 ms, 4.0 MiB | 29 ms, 0.9 MiB |
| 100,000 | 411 ms, 30 MiB | 32 ms, 7.4 MiB |

Three conclusions:

1. Recursion is where the prototype earns its keep: it beats iterated Polars joins by 2-3x on
   forests and by roughly 90-130x on chains, with comparable memory. Its worst case degrades
   by rounds, not catastrophically.
2. For row-local predicates it is 2-14x slower and 4-13x hungrier than the existing Polars
   checks, so it must stay an addition for recursive shapes, never a replacement.
3. Explanation size is the integration constraint: a chain produces witnesses long enough to
   truncate 468,028 of 499,500 explanations at the 64-step bound, and explaining them all
   peaks near 6.4 GiB. Default reports list at most 100 violations for exactly this reason.

One caveat the comparison exposes: the prototype counts derived tuples while row validation
counts failed rows, so the two overlap counts differ (6,514 derived tuples versus 1,956
failed rows on the 20k graph). Any integration has to state which unit a report uses; the
counts are not interchangeable.

## Comparison with existing checks

Row-level and grouped validation already cover local predicates; recursive
reachability-and-cycle shapes are the only place the prototype clearly adds value, because
they cannot be expressed as a single-row Polars predicate or an ordinary group aggregate.
The differential test compares the evaluator against an independent adjacency-list fixpoint
that shares no code with it, over generated graphs covering chains, disjoint cycles, cycles
sharing an edge, and duplicate edges, and requires identical cycle membership. Duplicate
occurrences, NULL/schema boundaries, reordered records, edited/deleted inputs, stale
snapshots, and budget exhaustion are covered by focused tests.

## Recommendation

**Retain the prototype, do not integrate yet.** The evaluator is small, deterministic, and
already matches an independent reference, so keeping it costs little and gives future work a
tested fragment definition. Integration is blocked on three things, none of which this
prototype can settle:

1. a rule-authoring surface (Nickel helpers versus JSON) that a strict graph policy can
   check before a run;
2. report-size policy, because witnesses are the dominant cost and existing validation
   reports are far more compact;
3. a snapshot-materialization contract in planning, since recursive rules need whole
   relations rather than streamed chunks.

Excluded from consideration: incremental maintenance (fresh recomputation only), negation
and absence checks (which need a complete-input boundary first), and any production engine
choice.
