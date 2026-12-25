// Deterministic prompt analyzer and rewrite helpers for `rox.promptsmith`.

export type PromptTone = 'concise' | 'technical' | 'structured' | 'strict';

export interface PromptLintHint {
  readonly code:
    | 'vague_verb'
    | 'missing_acceptance'
    | 'ambiguous_scope'
    | 'ungrounded_pronoun'
    | 'missing_output_format';
  readonly severity: 'info' | 'warn';
  readonly messageKey: string;
  readonly excerpt: string;
}

export interface PromptRefinement {
  readonly original: string;
  readonly refined: string;
  readonly tone: PromptTone;
  readonly hints: readonly PromptLintHint[];
  readonly patch: string;
  readonly additions: number;
  readonly deletions: number;
}

export const PROMPT_TONE_OPTIONS: readonly {
  readonly value: PromptTone;
  readonly labelKey: string;
}[] = [
  { value: 'concise', labelKey: 'tone_concise' },
  { value: 'technical', labelKey: 'tone_technical' },
  { value: 'structured', labelKey: 'tone_structured' },
  { value: 'strict', labelKey: 'tone_strict' },
];

const VAGUE_PATTERN =
  /\b(better|good|nice|improve|stuff|things|somehow|maybe|kind of|sort of|fix it|make it work)\b/i;
const ACCEPTANCE_PATTERN =
  /\b(accept|criteria|verify|verified|test|pass|expected|must|done when|exit 0|assert)\b/i;
const SCOPE_PATTERN =
  /\b(file|path|module|package|crate|component|function|endpoint|line|src\/|apps\/|crates\/)\b/i;
const PRONOUN_PATTERN = /\b(this|that|it|them|those)\b/i;
const OUTPUT_PATTERN =
  /\b(output|return|respond|format|json|markdown|diff|summary|list|table)\b/i;

export function analyzePrompt(input: string): PromptLintHint[] {
  const text = input.trim();
  if (!text) return [];
  const hints: PromptLintHint[] = [];

  const vagueMatch = text.match(VAGUE_PATTERN);
  if (vagueMatch?.[0]) {
    hints.push({
      code: 'vague_verb',
      severity: 'warn',
      messageKey: 'hint_vague_verb',
      excerpt: vagueMatch[0],
    });
  }
  if (!ACCEPTANCE_PATTERN.test(text)) {
    hints.push({
      code: 'missing_acceptance',
      severity: 'warn',
      messageKey: 'hint_missing_acceptance',
      excerpt: text.slice(0, 48),
    });
  }
  if (!SCOPE_PATTERN.test(text)) {
    hints.push({
      code: 'ambiguous_scope',
      severity: 'warn',
      messageKey: 'hint_ambiguous_scope',
      excerpt: text.slice(0, 48),
    });
  }
  const pronounMatch = text.match(PRONOUN_PATTERN);
  if (pronounMatch?.[0] && !SCOPE_PATTERN.test(text)) {
    hints.push({
      code: 'ungrounded_pronoun',
      severity: 'info',
      messageKey: 'hint_ungrounded_pronoun',
      excerpt: pronounMatch[0],
    });
  }
  if (!OUTPUT_PATTERN.test(text)) {
    hints.push({
      code: 'missing_output_format',
      severity: 'info',
      messageKey: 'hint_missing_output_format',
      excerpt: text.slice(0, 48),
    });
  }

  return hints;
}

function tightenLine(text: string): string {
  return text
    .replace(/\b(please|just|actually|basically|really|very)\s+/gi, '')
    .replace(/\bkind of\b/gi, '')
    .replace(/\bsort of\b/gi, '')
    .replace(/\bfix it\b/gi, 'fix the root cause in the target module')
    .replace(/\bmake it work\b/gi, 'restore expected behavior')
    .replace(/\s+/g, ' ')
    .trim();
}

export function buildUnifiedDiff(
  original: string,
  refined: string
): { patch: string; additions: number; deletions: number } {
  const oldLines = original.length === 0 ? [] : original.split('\n');
  const newLines = refined.length === 0 ? [] : refined.split('\n');
  const header = [
    'diff --git a/prompt.md b/prompt.md',
    '--- a/prompt.md',
    '+++ b/prompt.md',
    `@@ -1,${oldLines.length} +1,${newLines.length} @@`,
  ];
  const body = [
    ...oldLines.map((line) => `-${line}`),
    ...newLines.map((line) => `+${line}`),
  ];
  return {
    patch: [...header, ...body].join('\n'),
    additions: newLines.length,
    deletions: oldLines.length,
  };
}

export function refinePrompt(
  rawInput: string,
  tone: PromptTone
): PromptRefinement {
  const original = rawInput.trim();
  const hints = analyzePrompt(original);
  if (!original) {
    return {
      original: '',
      refined: '',
      tone,
      hints: [],
      patch: '',
      additions: 0,
      deletions: 0,
    };
  }

  const tightened = tightenLine(original);
  const missingScope = hints.some((hint) => hint.code === 'ambiguous_scope');
  const missingAcceptance = hints.some(
    (hint) => hint.code === 'missing_acceptance'
  );
  const missingOutput = hints.some(
    (hint) => hint.code === 'missing_output_format'
  );

  let refined = tightened;
  if (tone === 'concise') {
    const clauses = [tightened];
    if (missingAcceptance) {
      clauses.push('Verify with targeted checks before finishing.');
    }
    refined = clauses.join(' ');
  } else if (tone === 'technical') {
    const lines = [`Goal: ${tightened}`];
    if (missingScope) {
      lines.push('Scope: specify target files and symbols before editing.');
    }
    if (missingAcceptance) {
      lines.push('Verification: run scoped tests and report exit codes.');
    }
    refined = lines.join('\n');
  } else if (tone === 'structured') {
    const lines = [
      '## Objective',
      tightened,
      '## Scope',
      missingScope
        ? 'List exact files or modules to modify; leave unrelated code untouched.'
        : 'Keep edits inside the named target files.',
      '## Acceptance criteria',
      missingAcceptance
        ? 'Verify expected behavior and report concrete command evidence.'
        : 'Confirm every stated criterion passes.',
    ];
    if (missingOutput) {
      lines.push('## Output', 'Return a concise summary with changed paths.');
    }
    refined = lines.join('\n');
  } else {
    const lines = [
      `Task: ${tightened}`,
      missingScope
        ? 'Constraint: confirm exact target paths before making changes.'
        : 'Constraint: restrict edits strictly to the named paths.',
      missingAcceptance
        ? 'Gate: run targeted checks and report exact pass or fail results.'
        : 'Gate: satisfy every explicit acceptance criterion.',
      missingOutput
        ? 'Report: output changed paths, commands, and remaining risks only.'
        : 'Report: follow the requested output format strictly.',
    ];
    refined = lines.join('\n');
  }

  const diff = buildUnifiedDiff(original, refined);
  return {
    original,
    refined,
    tone,
    hints,
    patch: diff.patch,
    additions: diff.additions,
    deletions: diff.deletions,
  };
}
