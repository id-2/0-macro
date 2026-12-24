// Data model and strict HTTPS image URL validation for `rox.references`.
import type { Host } from '@rox-one/extension-sdk';

export interface ReferenceItem {
  readonly id: string;
  readonly title: string;
  readonly imageUrl: string;
  readonly note: string;
  readonly tags: readonly string[];
  readonly pinned: boolean;
  readonly targetId?: string;
  readonly createdAt: string;
}

export const REFERENCES_STORAGE_KEY = 'references/list';
const MAX_URL_LENGTH = 2048;

function hasControlOrWhitespace(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code <= 0x20 || code === 0x7f) return true;
  }
  return false;
}

function parseIpv4Octet(part: string): number | null {
  if (part.length === 0) return null;
  if (/^0[xX][0-9a-fA-F]+$/.test(part)) {
    const val = Number.parseInt(part, 16);
    return Number.isFinite(val) && val >= 0 ? val : null;
  }
  if (/^0[0-7]+$/.test(part)) {
    const val = Number.parseInt(part, 8);
    return Number.isFinite(val) && val >= 0 ? val : null;
  }
  if (/^[0-9]+$/.test(part)) {
    const val = Number.parseInt(part, 10);
    return Number.isFinite(val) && val >= 0 ? val : null;
  }
  return null;
}

function parseIpv4Address(
  host: string
): [number, number, number, number] | null {
  const parts = host.split('.');
  if (parts.length === 1) {
    const single = parseIpv4Octet(parts[0]);
    if (single === null || single > 0xffffffff) return null;
    return [
      (single >>> 24) & 0xff,
      (single >>> 16) & 0xff,
      (single >>> 8) & 0xff,
      single & 0xff,
    ];
  }
  if (parts.length !== 4) return null;
  const octets: number[] = [];
  for (const part of parts) {
    const val = parseIpv4Octet(part);
    if (val === null || val > 255) return null;
    octets.push(val);
  }
  return [octets[0], octets[1], octets[2], octets[3]];
}

function isBlockedIpv4(octets: [number, number, number, number]): boolean {
  const [a, b] = octets;
  if (a === 0 || a === 10 || a === 127) return true;
  if (a === 100 && b >= 64 && b <= 127) return true;
  if (a === 169 && b === 254) return true;
  if (a === 172 && b >= 16 && b <= 31) return true;
  if (a === 192 && b === 168) return true;
  if (a === 192 && b === 0 && octets[2] === 0) return true;
  if (a === 192 && b === 0 && octets[2] === 2) return true;
  if (a === 198 && (b === 18 || b === 19)) return true;
  if (a >= 224) return true;
  return false;
}

function isBlockedIpv6(rawHost: string): boolean {
  const bare =
    rawHost.startsWith('[') && rawHost.endsWith(']')
      ? rawHost.slice(1, -1)
      : rawHost;
  const lower = bare.toLowerCase().split('%')[0];
  if (lower === '::1' || lower === '::') return true;
  if (
    lower.startsWith('fe8') ||
    lower.startsWith('fe9') ||
    lower.startsWith('fea') ||
    lower.startsWith('feb')
  ) {
    return true;
  }
  if (lower.startsWith('fc') || lower.startsWith('fd')) return true;
  if (lower.startsWith('ff')) return true;
  const mappedPrefix = '::ffff:';
  if (lower.startsWith(mappedPrefix)) {
    const tail = lower.slice(mappedPrefix.length);
    const v4 = parseIpv4Address(tail);
    if (v4) return isBlockedIpv4(v4);
    const hexGroups = tail.split(':');
    if (hexGroups.length === 2) {
      const hi = Number.parseInt(hexGroups[0], 16);
      const lo = Number.parseInt(hexGroups[1], 16);
      if (Number.isFinite(hi) && Number.isFinite(lo)) {
        return isBlockedIpv4([
          (hi >>> 8) & 0xff,
          hi & 0xff,
          (lo >>> 8) & 0xff,
          lo & 0xff,
        ]);
      }
    }
    return true;
  }
  return false;
}

function isBlockedHostname(hostname: string): boolean {
  const lower = hostname.toLowerCase().replace(/\.+$/, '');
  if (lower.length === 0) return true;
  if (
    lower === 'localhost' ||
    lower.endsWith('.localhost') ||
    lower.endsWith('.local') ||
    lower.endsWith('.internal') ||
    lower === 'metadata.google.internal' ||
    lower === 'metadata' ||
    lower === 'instance-data'
  ) {
    return true;
  }
  if (lower.startsWith('[') || lower.includes(':')) {
    return isBlockedIpv6(lower);
  }
  const v4 = parseIpv4Address(lower);
  if (v4 !== null) {
    return isBlockedIpv4(v4);
  }
  if (/^[0-9]+$/.test(lower) || /^0[xX][0-9a-fA-F]+$/.test(lower)) {
    return true;
  }
  return false;
}

export function validateHttpsImageUrl(
  raw: string
): { ok: true; url: string } | { ok: false; reason: string } {
  const trimmed = raw.trim();
  if (trimmed.length === 0 || trimmed.length > MAX_URL_LENGTH) {
    return { ok: false, reason: 'invalid_length' };
  }
  if (hasControlOrWhitespace(trimmed)) {
    return { ok: false, reason: 'whitespace_or_control' };
  }
  if (!trimmed.toLowerCase().startsWith('https://')) {
    return { ok: false, reason: 'https_required' };
  }
  const afterScheme = trimmed.slice('https://'.length);
  const authorityEnd = afterScheme.search(/[/?#]/);
  const authority =
    authorityEnd === -1 ? afterScheme : afterScheme.slice(0, authorityEnd);
  if (authority.length === 0 || authority.includes('@')) {
    return { ok: false, reason: 'invalid_authority' };
  }
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    return { ok: false, reason: 'invalid_url' };
  }
  if (parsed.protocol !== 'https:') {
    return { ok: false, reason: 'https_required' };
  }
  if (parsed.username !== '' || parsed.password !== '') {
    return { ok: false, reason: 'userinfo_blocked' };
  }
  if (isBlockedHostname(parsed.hostname)) {
    return { ok: false, reason: 'private_or_metadata_host' };
  }
  return { ok: true, url: parsed.toString() };
}

export function isAllowedReferenceUrl(raw: string): boolean {
  return validateHttpsImageUrl(raw).ok;
}

export function normalizeReferenceTags(
  raw: string | readonly string[]
): string[] {
  const parts = typeof raw === 'string' ? raw.split(',') : raw;
  const out: string[] = [];
  const seen = new Set<string>();
  for (const part of parts) {
    const tag = String(part).trim().toLowerCase();
    if (tag.length === 0 || tag.length > 48 || seen.has(tag)) continue;
    seen.add(tag);
    out.push(tag);
    if (out.length >= 12) break;
  }
  return out;
}

export function collectReferenceTags(
  items: readonly ReferenceItem[]
): string[] {
  const seen = new Set<string>();
  for (const item of items) {
    for (const tag of item.tags) seen.add(tag);
  }
  return Array.from(seen).sort();
}

export function filterReferences(
  items: readonly ReferenceItem[],
  options: {
    scope: 'all' | 'pinned';
    tag: string | 'all';
    pinnedFirst?: boolean;
    targetId?: string;
  }
): ReferenceItem[] {
  const filtered = items.filter((item) => {
    if (options.scope === 'pinned' && !item.pinned) return false;
    if (options.tag !== 'all' && !item.tags.includes(options.tag)) return false;
    if (
      options.targetId &&
      item.targetId &&
      item.targetId !== options.targetId
    ) {
      return false;
    }
    return true;
  });
  if (!options.pinnedFirst) return filtered;
  return [...filtered].sort((a, b) => Number(b.pinned) - Number(a.pinned));
}

export function createReferenceRecord(input: {
  id?: string;
  title: string;
  imageUrl: string;
  note?: string;
  tags: string | readonly string[];
  pinned?: boolean;
  targetId?: string;
  now?: string;
}):
  | { ok: true; item: ReferenceItem }
  | { ok: false; errorKey: 'ui_error_empty_title' | 'ui_error_invalid_url' } {
  const title = input.title.trim();
  if (title.length === 0) {
    return { ok: false, errorKey: 'ui_error_empty_title' };
  }
  const checked = validateHttpsImageUrl(input.imageUrl);
  if (!checked.ok) {
    return { ok: false, errorKey: 'ui_error_invalid_url' };
  }
  return {
    ok: true,
    item: {
      id: input.id ?? `ref-${Date.now().toString(36)}`,
      title: title.slice(0, 120),
      imageUrl: checked.url,
      note: (input.note ?? '').trim().slice(0, 1000),
      tags: normalizeReferenceTags(input.tags),
      pinned: Boolean(input.pinned),
      targetId: input.targetId,
      createdAt: input.now ?? new Date().toISOString(),
    },
  };
}

export async function loadReferences(host: Host): Promise<ReferenceItem[]> {
  const stored = await host.storage.get<ReferenceItem[]>(
    REFERENCES_STORAGE_KEY
  );
  return Array.isArray(stored?.value) ? stored.value : [];
}

export async function saveReferences(
  host: Host,
  items: readonly ReferenceItem[]
): Promise<void> {
  await host.storage.set(REFERENCES_STORAGE_KEY, items);
}
