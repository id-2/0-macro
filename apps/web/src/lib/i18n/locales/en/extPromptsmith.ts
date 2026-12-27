// English messages for `rox.promptsmith` (namespace `extPromptsmith`).
export default {
  card_name: 'Promptsmith',
  card_summary:
    'Rewrite draft prompts with lint hints and a before/after diff preview.',
  card_description:
    'Tighten draft prompts directly from the composer accessory slot. Detect vague verbs, missing acceptance criteria, and ambiguous scope, then inspect a unified diff before applying.',
  help_overview:
    'Choose a tone preset to tighten a draft prompt and verify lint hints before applying the rewrite.',
  slot_accessory_title: 'Promptsmith',
  tool_refine_title: 'Refine prompt draft',
  perm_messages_read_reason:
    'Analyze the draft prompt inside the composer accessory slot.',
  action_open: 'Refine prompt',
  action_close: 'Hide refiner',
  action_apply: 'Apply rewrite',
  tone_concise: 'Concise',
  tone_technical: 'Technical',
  tone_structured: 'Structured',
  tone_strict: 'Strict',
  severity_warn: 'Warn',
  severity_info: 'Info',
  badge_hints_count: '{{count}} hints',
  hint_vague_verb:
    'Replace vague wording ("{{excerpt}}") with a concrete action.',
  hint_missing_acceptance:
    'Add explicit acceptance criteria or checks to verify.',
  hint_ambiguous_scope:
    'Name target files, modules, or symbols to narrow scope.',
  hint_ungrounded_pronoun: 'Clarify ungrounded reference ("{{excerpt}}").',
  hint_missing_output_format: 'Specify the expected output format.',
  placeholder_draft: 'Paste or type a draft prompt to analyze',
  aria_draft_input: 'Draft prompt text',
  aria_tone_select: 'Rewrite tone',
  empty_title: 'Enter a draft prompt',
  empty_body: 'Lint hints and a before/after diff appear once text is entered.',
  status_applied: 'Rewrite applied',
  error_permission_denied:
    'Permission messages.read is required to refine prompts.',
} as const;
