// Client-side speech reducer & single-response playback controller for `rox.read-aloud` (D22).
import type { Host } from '@macro-inc/extension-sdk';

export type MessagePart =
  | { readonly kind: 'visible-text'; readonly text: string }
  | {
      readonly kind: 'tool-call';
      readonly name: string;
      readonly payload: string;
    }
  | { readonly kind: 'reasoning'; readonly text: string }
  | {
      readonly kind: 'hidden-metadata';
      readonly key: string;
      readonly value: string;
    };

export interface ScopedMessage {
  readonly id: string;
  readonly role: string;
  readonly parts: readonly MessagePart[];
}

export type PlaybackState = 'idle' | 'loading' | 'playing';

export interface SpeechSynthesizer {
  speak(text: string, signal: AbortSignal): Promise<void>;
  cancel(): void;
}

/** Strips fenced code, tables, math blocks, images, HTML tags, footnotes, and inline code. */
export function reduceMarkdownToSpeech(markdown: string): string {
  const out: string[] = [];
  let inFence = false;
  let inMath = false;

  for (const rawLine of markdown.split(/\r?\n/)) {
    const trimmed = rawLine.trim();
    if (trimmed.startsWith('```') || trimmed.startsWith('~~~')) {
      inFence = !inFence;
      continue;
    }
    if (inFence) continue;
    if (trimmed.startsWith('$$')) {
      if (trimmed.length === 2 || !trimmed.endsWith('$$')) inMath = !inMath;
      continue;
    }
    if (inMath) continue;
    if (trimmed.startsWith('|') && trimmed.endsWith('|')) continue;
    if (/^\[\^[^\]]+\]:/.test(trimmed)) continue;

    const cleaned = trimmed
      .replace(/`[^`]*`/g, '')
      .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
      .replace(/<[^>]+>/g, '')
      .replace(/\[\^[^\]]+\]/g, '')
      .replace(/[#*_]/g, '')
      .replace(/\s+/g, ' ')
      .trim();
    if (cleaned.length > 0) out.push(cleaned);
  }
  return out.join(' ');
}

/** Extracts ONLY visible speech text from one single message; ignores all hidden/tool/reasoning parts. */
export function extractSingleMessageSpeech(message: ScopedMessage): string {
  return message.parts
    .filter(
      (p): p is { readonly kind: 'visible-text'; readonly text: string } =>
        p.kind === 'visible-text'
    )
    .map((p) => reduceMarkdownToSpeech(p.text))
    .filter((s) => s.length > 0)
    .join(' ');
}

export class ReadAloudController {
  state: PlaybackState = 'idle';
  activeMessageId: string | null = null;
  private abortController: AbortController | null = null;
  private activeSynth: SpeechSynthesizer | null = null;

  async start(
    host: Host,
    message: ScopedMessage,
    synth: SpeechSynthesizer
  ): Promise<{ ok: true } | { ok: false; code: string }> {
    if (!host.permissions.has('messages.read')) {
      return { ok: false, code: 'error_permission' };
    }
    this.stop();
    const speechText = extractSingleMessageSpeech(message);
    if (speechText.length === 0) {
      return { ok: false, code: 'error_unavailable' };
    }
    this.state = 'loading';
    this.activeMessageId = message.id;
    this.activeSynth = synth;
    this.abortController = new AbortController();
    const signal = this.abortController.signal;

    try {
      this.state = 'playing';
      await synth.speak(speechText, signal);
      return { ok: true };
    } finally {
      if (this.activeMessageId === message.id) {
        this.state = 'idle';
        this.activeMessageId = null;
        this.abortController = null;
        this.activeSynth = null;
      }
    }
  }

  stop(): void {
    this.abortController?.abort();
    this.activeSynth?.cancel();
    this.abortController = null;
    this.activeSynth = null;
    this.activeMessageId = null;
    this.state = 'idle';
  }
}

export async function deleteReadAloudData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'read-aloud/' });
  for (const key of keys) await host.storage.delete(key);
  return keys.length;
}
