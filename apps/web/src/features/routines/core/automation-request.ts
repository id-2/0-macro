import { stripAgentContext } from '@rox-one/lexical-core/utils/parsers';
import { clampDescription } from './routine-draft';

/**
 * What a chat request asks for, as the description the routine composer
 * drafts from: its text parts without the context the app attached, clamped
 * to the composer's limit. Undefined when nothing is left to automate.
 */
export function automationRequest(
  parts: readonly { kind: string; text?: string }[]
): string | undefined {
  const text = parts
    .flatMap((part) =>
      part.kind === 'text' && part.text ? [stripAgentContext(part.text)] : []
    )
    .join('\n');
  return clampDescription(text) || undefined;
}
