export type AlertRelayMode = 'webhook' | 'telegram';

export type AlertRelayConfig = {
  readonly enabled: boolean;
  readonly mode: AlertRelayMode;
  readonly webhookUrl: string;
  readonly telegramBotToken?: string;
  readonly telegramChatId?: string;
  readonly includePreview?: boolean;
};

export type AlertRelayEvent = {
  readonly id: string;
  readonly kind: string;
  readonly title: string;
  readonly targetName: string;
  readonly body?: string;
  readonly occurredAtIso: string;
};

export type AlertRelayUrlValidationResult =
  | {
      readonly ok: true;
      readonly url: string;
      readonly redactedEndpoint: string;
    }
  | {
      readonly ok: false;
      readonly reason: string;
    };

export type AlertRelayConfigValidationResult =
  | {
      readonly ok: true;
      readonly targetUrl?: string;
      readonly redactedEndpoint?: string;
    }
  | {
      readonly ok: false;
      readonly field: 'webhookUrl' | 'telegramBotToken' | 'telegramChatId';
      readonly reason: string;
    };

export type AlertRelayDispatchResult =
  | {
      readonly status: 'skipped';
      readonly reason: 'disabled';
    }
  | {
      readonly status: 'rejected';
      readonly reason: string;
    }
  | {
      readonly status: 'sent';
      readonly statusCode: number;
      readonly endpoint: string;
    }
  | {
      readonly status: 'failed';
      readonly statusCode?: number;
      readonly endpoint: string;
      readonly error: string;
    };

export const DEFAULT_ALERT_RELAY_CONFIG: AlertRelayConfig = {
  enabled: false,
  mode: 'webhook',
  webhookUrl: '',
  includePreview: false,
};

const BLOCKED_HOSTNAMES = new Set([
  'localhost',
  'metadata.google.internal',
  'metadata.goog',
  'instance-data',
]);

const BLOCKED_HOST_SUFFIXES = [
  '.localhost',
  '.local',
  '.internal',
  '.home.arpa',
  '.metadata.google.internal',
  '.metadata.goog',
];

const TELEGRAM_BOT_TOKEN_PATTERN = /^\d+:[A-Za-z0-9_-]{20,}$/;
const TELEGRAM_CHAT_ID_PATTERN = /^(?:-?\d+|@[A-Za-z0-9_]{5,})$/;
const TELEGRAM_REDACTED_ENDPOINT =
  'https://api.telegram.org/bot[REDACTED]/sendMessage';

// biome-ignore lint/suspicious/noControlCharactersInRegex: reject control characters in URLs and tokens.
const CONTROL_CHAR_PATTERN = /[\u0000-\u001F\u007F]/;

function isBlockedIpv4(
  octets: readonly [number, number, number, number]
): boolean {
  const [a, b, c] = octets;
  if (a === 0) return true; // 0.0.0.0/8 unspecified
  if (a === 10) return true; // 10.0.0.0/8 RFC1918
  if (a === 100 && b >= 64 && b <= 127) return true; // 100.64.0.0/10 CGNAT
  if (a === 127) return true; // 127.0.0.0/8 loopback
  if (a === 169 && b === 254) return true; // 169.254.0.0/16 link-local & metadata
  if (a === 172 && b >= 16 && b <= 31) return true; // 172.16.0.0/12 RFC1918
  if (a === 192 && b === 0 && c === 0) return true; // 192.0.0.0/24 protocol
  if (a === 192 && b === 168) return true; // 192.168.0.0/16 RFC1918
  if (a === 198 && (b === 18 || b === 19)) return true; // 198.18.0.0/15 benchmark
  if (a >= 224) return true; // multicast and reserved
  return false;
}

function parseIpv4Literal(
  host: string
): [number, number, number, number] | null {
  const parts = host.split('.');
  if (parts.length !== 4) return null;
  const octets: number[] = [];
  for (const part of parts) {
    if (!/^\d{1,3}$/.test(part)) return null;
    const value = Number(part);
    if (value < 0 || value > 255) return null;
    octets.push(value);
  }
  return [octets[0]!, octets[1]!, octets[2]!, octets[3]!];
}

function parseIpv6Groups(rawHost: string): number[] | null {
  let host = rawHost;
  const lastColon = host.lastIndexOf(':');
  if (lastColon >= 0 && host.includes('.')) {
    const ipv4 = parseIpv4Literal(host.slice(lastColon + 1));
    if (!ipv4) return null;
    const high = ((ipv4[0] << 8) | ipv4[1]).toString(16);
    const low = ((ipv4[2] << 8) | ipv4[3]).toString(16);
    host = `${host.slice(0, lastColon + 1)}${high}:${low}`;
  }

  const halves = host.split('::');
  if (halves.length > 2) return null;
  const left = halves[0] ? halves[0].split(':') : [];
  const right = halves.length === 2 && halves[1] ? halves[1].split(':') : [];
  const missing = 8 - (left.length + right.length);
  if (halves.length === 1 && missing !== 0) return null;
  if (halves.length === 2 && missing < 1) return null;

  const full = [
    ...left,
    ...Array.from({ length: Math.max(0, missing) }, () => '0'),
    ...right,
  ];
  if (full.length !== 8) return null;

  const groups: number[] = [];
  for (const group of full) {
    if (!/^[0-9a-f]{1,4}$/.test(group)) return null;
    groups.push(Number.parseInt(group, 16));
  }
  return groups;
}

function isBlockedIpv6(groups: readonly number[]): boolean {
  const allZeroPrefix =
    groups[0] === 0 &&
    groups[1] === 0 &&
    groups[2] === 0 &&
    groups[3] === 0 &&
    groups[4] === 0;
  if (allZeroPrefix && groups[5] === 0 && groups[6] === 0 && groups[7]! <= 1) {
    return true;
  }
  if (allZeroPrefix && (groups[5] === 0xffff || groups[5] === 0)) {
    const embedded: [number, number, number, number] = [
      (groups[6]! >> 8) & 0xff,
      groups[6]! & 0xff,
      (groups[7]! >> 8) & 0xff,
      groups[7]! & 0xff,
    ];
    if (isBlockedIpv4(embedded)) return true;
  }
  if (
    groups[0] === 0x0064 &&
    groups[1] === 0xff9b &&
    groups[2] === 0 &&
    groups[3] === 0 &&
    groups[4] === 0 &&
    groups[5] === 0
  ) {
    const embedded: [number, number, number, number] = [
      (groups[6]! >> 8) & 0xff,
      groups[6]! & 0xff,
      (groups[7]! >> 8) & 0xff,
      groups[7]! & 0xff,
    ];
    if (isBlockedIpv4(embedded)) return true;
  }
  const first = groups[0]!;
  if ((first & 0xfe00) === 0xfc00) return true; // ULA fc00::/7
  if ((first & 0xffc0) === 0xfe80) return true; // link-local fe80::/10
  if ((first & 0xffc0) === 0xfec0) return true; // deprecated site-local fec0::/10
  if ((first & 0xff00) === 0xff00) return true; // multicast ff00::/8
  return false;
}

/** Validate an HTTPS alert relay webhook URL against SSRF targets. */
export function validateAlertRelayUrl(
  rawUrl: string
): AlertRelayUrlValidationResult {
  const trimmed = rawUrl.trim();
  if (!trimmed || CONTROL_CHAR_PATTERN.test(trimmed)) {
    return { ok: false, reason: 'Enter a valid HTTPS webhook URL.' };
  }
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    return { ok: false, reason: 'Enter a valid HTTPS webhook URL.' };
  }
  if (parsed.protocol !== 'https:') {
    return { ok: false, reason: 'Only HTTPS URLs are allowed.' };
  }
  if (parsed.username || parsed.password) {
    return { ok: false, reason: 'URLs must not include embedded credentials.' };
  }

  const rawHost = parsed.hostname.toLowerCase();
  if (!rawHost || rawHost.includes('%')) {
    return { ok: false, reason: 'Enter a valid public hostname.' };
  }
  const strippedHost = rawHost.replace(/\.+$/, '');
  const unbracketed =
    strippedHost.startsWith('[') && strippedHost.endsWith(']')
      ? strippedHost.slice(1, -1)
      : strippedHost;

  if (
    !unbracketed ||
    BLOCKED_HOSTNAMES.has(unbracketed) ||
    BLOCKED_HOST_SUFFIXES.some((suffix) => unbracketed.endsWith(suffix))
  ) {
    return {
      ok: false,
      reason: 'Local, internal, and metadata hosts are not allowed.',
    };
  }

  const ipv4 = parseIpv4Literal(unbracketed);
  if (ipv4 && isBlockedIpv4(ipv4)) {
    return {
      ok: false,
      reason:
        'Loopback, private, and link-local IPv4 addresses are not allowed.',
    };
  }

  if (unbracketed.includes(':')) {
    const ipv6 = parseIpv6Groups(unbracketed);
    if (!ipv6 || isBlockedIpv6(ipv6)) {
      return {
        ok: false,
        reason:
          'Loopback, private, ULA, and link-local IPv6 addresses are not allowed.',
      };
    }
  }

  const portPart = parsed.port ? `:${parsed.port}` : '';
  return {
    ok: true,
    url: parsed.toString(),
    redactedEndpoint: `https://${rawHost}${portPart}${parsed.pathname}`,
  };
}

/** Validate an alert relay configuration without exposing tokens or secrets. */
export function validateAlertRelayConfig(
  config: AlertRelayConfig
): AlertRelayConfigValidationResult {
  if (!config.enabled) return { ok: true };

  if (config.mode === 'telegram') {
    const token = config.telegramBotToken?.trim() ?? '';
    if (!TELEGRAM_BOT_TOKEN_PATTERN.test(token)) {
      return {
        ok: false,
        field: 'telegramBotToken',
        reason: 'Enter a valid Telegram bot token.',
      };
    }
    const chatId = config.telegramChatId?.trim() ?? '';
    if (!TELEGRAM_CHAT_ID_PATTERN.test(chatId)) {
      return {
        ok: false,
        field: 'telegramChatId',
        reason: 'Enter a numeric chat ID or @channel handle.',
      };
    }
    return {
      ok: true,
      targetUrl: `https://api.telegram.org/bot${token}/sendMessage`,
      redactedEndpoint: TELEGRAM_REDACTED_ENDPOINT,
    };
  }

  const urlCheck = validateAlertRelayUrl(config.webhookUrl);
  if (!urlCheck.ok) {
    return { ok: false, field: 'webhookUrl', reason: urlCheck.reason };
  }
  return {
    ok: true,
    targetUrl: urlCheck.url,
    redactedEndpoint: urlCheck.redactedEndpoint,
  };
}

/** Strip common secret, passcode, and bot-token patterns before formatting outbound text. */
export function redactAlertSecrets(value: string): string {
  return value
    .replace(/bot\d+:[A-Za-z0-9_-]{10,}/g, 'bot[REDACTED]')
    .replace(/\b(Bearer)\s+[A-Za-z0-9._~+/=-]+/gi, '$1 [REDACTED]')
    .replace(
      /\b(passcode|password|pwd|secret|token|api_?key)\s*([:=])\s*([^\s&,;]+)/gi,
      '$1$2[REDACTED]'
    );
}

/** Format an outbound payload for either Telegram Bot API or an HTTPS webhook. */
export function formatAlertRelayPayload(
  config: AlertRelayConfig,
  event: AlertRelayEvent
):
  | {
      readonly chat_id: string;
      readonly text: string;
      readonly disable_web_page_preview: true;
    }
  | {
      readonly schemaVersion: 1;
      readonly id: string;
      readonly kind: string;
      readonly targetName: string;
      readonly title: string;
      readonly body?: string;
      readonly occurredAtIso: string;
    } {
  const safeTitle = redactAlertSecrets(event.title);
  const safeTarget = redactAlertSecrets(event.targetName);
  const safeBody =
    config.includePreview && event.body
      ? redactAlertSecrets(event.body)
      : undefined;

  if (config.mode === 'telegram') {
    const lines = [`[${event.kind}] ${safeTarget}`, safeTitle];
    if (safeBody) lines.push(safeBody);
    return {
      chat_id: config.telegramChatId?.trim() ?? '',
      text: lines.join('\n'),
      disable_web_page_preview: true,
    };
  }

  return {
    schemaVersion: 1,
    id: event.id,
    kind: event.kind,
    targetName: safeTarget,
    title: safeTitle,
    ...(safeBody !== undefined ? { body: safeBody } : {}),
    occurredAtIso: event.occurredAtIso,
  };
}

/** Format a log line guaranteed to omit bot tokens, query strings, and preview secrets. */
export function formatAlertRelayLog(
  config: AlertRelayConfig,
  event: AlertRelayEvent,
  outcome: AlertRelayDispatchResult
): string {
  const validation = validateAlertRelayConfig(config);
  const endpoint = validation.ok
    ? (validation.redactedEndpoint ?? '[disabled]')
    : '[invalid-endpoint]';
  return `alert-relay mode=${config.mode} eventId=${event.id} kind=${event.kind} status=${outcome.status} endpoint=${endpoint}`;
}

/** Dispatch an opt-in alert over HTTPS with SSRF and redirect protection. */
export async function sendAlertRelay(
  config: AlertRelayConfig,
  event: AlertRelayEvent,
  fetchImpl: typeof fetch = fetch
): Promise<AlertRelayDispatchResult> {
  if (!config.enabled) {
    return { status: 'skipped', reason: 'disabled' };
  }
  const validation = validateAlertRelayConfig(config);
  if (!validation.ok) {
    return { status: 'rejected', reason: validation.reason };
  }
  const targetUrl = validation.targetUrl!;
  const endpoint = validation.redactedEndpoint!;
  try {
    const response = await fetchImpl(targetUrl, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      redirect: 'error',
      body: JSON.stringify(formatAlertRelayPayload(config, event)),
    });
    if (!response.ok) {
      return {
        status: 'failed',
        statusCode: response.status,
        endpoint,
        error: `Relay returned HTTP ${response.status}.`,
      };
    }
    return {
      status: 'sent',
      statusCode: response.status,
      endpoint,
    };
  } catch {
    return {
      status: 'failed',
      endpoint,
      error: 'Relay request failed.',
    };
  }
}
