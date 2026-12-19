let NonEmptyString = std.contract.from_predicate (fun value => std.is_string value && std.string.length value > 0) in
let PositiveNumber = std.contract.from_predicate (fun value => std.is_number value && value > 0) in
let NonNegativeNumber = std.contract.from_predicate (fun value => std.is_number value && value >= 0) in
let Boolean = std.contract.from_predicate (fun value => std.is_bool value) in
let StringList = Array NonEmptyString in
let TigerStyleBacklogScore = 70 in
let CairnHygieneScore = 60 in
let DefaultCandidateLimit = 6 in
let DefaultPacketFindingLimit = 6 in
let DefaultIterationLimit = 1 in
let VibeThinkerTokenHint = 16384 in
let AssistedOutputDir = "target/advisory-review/assisted" in
let AssistedSlugPrefix = "advisory-review" in
let RuleWeight = {
  id | NonEmptyString,
  score | NonNegativeNumber,
  severity | NonEmptyString,
  rationale | NonEmptyString,
  packet_focus | NonEmptyString,
} in
let CandidateSource = {
  id | NonEmptyString,
  title | NonEmptyString,
  path | NonEmptyString,
  rule_id | NonEmptyString,
  trigger_markers | StringList,
  context_markers | StringList,
  focus | NonEmptyString,
} in
let StopCondition = {
  id | NonEmptyString,
  severity | NonEmptyString,
  rationale | NonEmptyString,
} in
let LoopPolicy = {
  default_mode | NonEmptyString,
  default_max_iterations | PositiveNumber,
  max_iterations_limit | PositiveNumber,
  receipt_dir | NonEmptyString,
  assisted_output_dir | NonEmptyString,
  assisted_slug_prefix | NonEmptyString,
  no_push_default | Boolean,
  stop_conditions | Array StopCondition,
} in
let VibeThinkerPolicy = {
  max_tokens | PositiveNumber,
  base_task | NonEmptyString,
  output_contract | StringList,
} in
let Policy = {
  version | NonEmptyString,
  generated_artifact | NonEmptyString,
  default_report | NonEmptyString,
  default_packet_dir | NonEmptyString,
  max_candidates | PositiveNumber,
  max_packet_findings | PositiveNumber,
  vibethinker | VibeThinkerPolicy,
  loop | LoopPolicy,
  rules | Array RuleWeight,
  candidate_sources | Array CandidateSource,
} in
{
  version = "1",
  generated_artifact = "advisory-review/generated/policy.json",
  default_report = "target/advisory-review/candidates.md",
  default_packet_dir = "target/advisory-review/packets",
  max_candidates = DefaultCandidateLimit,
  max_packet_findings = DefaultPacketFindingLimit,
  vibethinker = {
    max_tokens = VibeThinkerTokenHint,
    base_task = "Critique this Seaglass review target. Return concrete validation gaps, negative tests, safety risks, or smaller next checks only. Do not treat model output as evidence.",
    output_contract = [
      "Actionable test, validation, or implementation gaps only.",
      "Positive and negative test ideas where runtime behavior is involved.",
      "Minimal next check to confirm or reject the advice.",
      "Do not suggest weakening assertions, skipping rails, or hiding failures.",
      "If no issue remains, say `no focused concerns`.",
    ],
  },
  loop = {
    default_mode = "dry-run",
    default_max_iterations = DefaultIterationLimit,
    max_iterations_limit = DefaultIterationLimit,
    receipt_dir = "target/advisory-review/receipts",
    assisted_output_dir = AssistedOutputDir,
    assisted_slug_prefix = AssistedSlugPrefix,
    no_push_default = true,
    stop_conditions = [
      {
        id = "dirty-tree",
        severity = "blocker",
        rationale = "The loop must not mix unrelated local edits into advisory packets or receipts.",
      },
      {
        id = "active-cairn-change",
        severity = "blocker",
        rationale = "The loop must not create or drive another lifecycle package while active Cairn work exists.",
      },
      {
        id = "unsupported-mode",
        severity = "blocker",
        rationale = "The loop only supports explicitly implemented dry-run and assisted modes.",
      },
      {
        id = "no-candidate",
        severity = "review",
        rationale = "The scanner must not fabricate advisory work when configured evidence is absent.",
      },
    ],
  },
  rules = [
    {
      id = "tigerstyle-backlog",
      score = TigerStyleBacklogScore,
      severity = "review",
      rationale = "Tiger Style rollout debt needs bounded cleanup suggestions that preserve functional-core boundaries.",
      packet_focus = "Ask for one file-level cleanup plan with positive and negative tests and no broad all-targets claim.",
    },
    {
      id = "cairn-hygiene",
      score = CairnHygieneScore,
      severity = "review",
      rationale = "Cairn evidence and archive hygiene should be reviewed before lifecycle completion claims.",
      packet_focus = "Ask for missing evidence, stale references, or unsupported completion claims.",
    },
  ],
  candidate_sources = [],
} | Policy
