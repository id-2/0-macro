import type { BadgeVariant } from '@ui';
import type { StateValue, Tone } from '../view';

/** Belt-and-suspenders URL check matching `dynamic_ui::is_safe_https_url`. */
export function isSafeHttpsUrl(raw: string): boolean {
  if (!raw || raw.length > 2048) return false;
  if (/[\s<>"'\\`]/.test(raw)) return false;
  for (let i = 0; i < raw.length; i += 1) {
    const code = raw.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) return false;
  }
  if (!/^https:\/\//i.test(raw)) return false;
  const authority = raw.slice(8).split(/[/?#]/, 1)[0] ?? '';
  return authority.length > 0 && !authority.includes('@');
}

export function formatStateValue(
  value: StateValue | undefined
): string | undefined {
  if (value === undefined || value === null) return undefined;
  if (Array.isArray(value)) return value.join(', ');
  return String(value);
}

export function finiteNumber(
  value: number | null | undefined,
  fallback: number
): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
}

export function toneTextClass(tone?: Tone): string {
  switch (tone) {
    case 'good':
      return 'text-success-ink';
    case 'warn':
      return 'text-warning-ink';
    case 'bad':
      return 'text-failure-ink';
    case 'info':
      return 'text-accent';
    default:
      return 'text-ink-muted';
  }
}

export function toneSurfaceClass(tone?: Tone): string {
  switch (tone) {
    case 'good':
      return 'border-success/35 bg-success-bg';
    case 'warn':
      return 'border-warning/35 bg-warning-bg';
    case 'bad':
      return 'border-failure/35 bg-failure-bg';
    case 'info':
      return 'border-accent/35 bg-accent-bg';
    default:
      return 'border-edge-muted bg-control';
  }
}

export function toneBarClass(tone?: Tone): string {
  switch (tone) {
    case 'good':
      return 'bg-success';
    case 'warn':
      return 'bg-warning';
    case 'bad':
      return 'bg-failure';
    case 'info':
      return 'bg-accent';
    default:
      return 'bg-ink-muted';
  }
}

export function toneStrokeClass(tone?: Tone): string {
  switch (tone) {
    case 'good':
      return 'stroke-success';
    case 'warn':
      return 'stroke-warning';
    case 'bad':
      return 'stroke-failure';
    case 'info':
      return 'stroke-accent';
    default:
      return 'stroke-ink-muted';
  }
}

export function toneBadgeVariant(tone?: Tone): BadgeVariant {
  switch (tone) {
    case 'good':
      return 'success';
    case 'info':
      return 'accent';
    case 'warn':
    case 'bad':
      return 'outline';
    default:
      return 'secondary';
  }
}

export type DiffLine = {
  kind: 'meta' | 'hunk' | 'add' | 'del' | 'ctx';
  text: string;
};

export function parseUnifiedDiff(patch: string): DiffLine[] {
  if (!patch) return [];
  return patch.split(/\r?\n/).map((line) => {
    if (line.startsWith('@@')) return { kind: 'hunk', text: line };
    if (
      line.startsWith('diff --git') ||
      line.startsWith('index ') ||
      line.startsWith('--- ') ||
      line.startsWith('+++ ')
    ) {
      return { kind: 'meta', text: line };
    }
    if (line.startsWith('+')) return { kind: 'add', text: line };
    if (line.startsWith('-')) return { kind: 'del', text: line };
    return { kind: 'ctx', text: line };
  });
}
