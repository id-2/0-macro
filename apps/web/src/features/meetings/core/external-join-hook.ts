export type ExternalJoinEventType =
  | 'meeting.join.requested'
  | 'meeting.join.cancelled';

export type ExternalJoinHookConfig = {
  readonly enabled: boolean;
  readonly webhookUrl: string;
  readonly secret?: string;
  readonly botDisplayName?: string;
  readonly events?: readonly ExternalJoinEventType[];
};

export type ExternalJoinRequest = {
  readonly meetingId: string;
  readonly meetingUrl: string;
  readonly title?: string;
  readonly passcode?: string;
  readonly requestedBy?: string;
  readonly scheduledStartIso?: string;
  readonly event?: ExternalJoinEventType;
};

export type ExternalJoinPayload = {
  readonly schemaVersion: 1;
  readonly event: ExternalJoinEventType;
  readonly meetingId: string;
  readonly meetingUrl: string;
  readonly title?: string;
  readonly hasPasscode: boolean;
  readonly passcode?: string;
  readonly botDisplayName?: string;
  readonly requestedBy?: string;
  readonly scheduledStartIso?: string;
  readonly emittedAtIso: string;
};

export type ExternalUrlValidationResult =
  | {
      readonly ok: true;
      readonly url: string;
      readonly redactedEndpoint: string;
    }
  | {
      readonly ok: false;
      readonly reason: string;
    };

export type ExternalJoinConfigValidationResult =
  | {
      readonly ok: true;
      readonly redactedEndpoint?: string;
    }
  | {
      readonly ok: false;
      readonly field: 'webhookUrl' | 'secret';
      readonly reason: string;
    };

export type ExternalJoinDispatchResult =
  | {
      readonly status: 'skipped';
      readonly reason: 'disabled' | 'event_not_subscribed';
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

const SENSITIVE_QUERY_KEYS = new Set([
  'pwd',
  'passcode',
  'password',
  'pass',
  'token',
  'secret',
  'sig',
  'signature',
  'auth',
  'apikey',
  'api_key',
  'access_token',
]);

// biome-ignore lint/suspicious/noControlCharactersInRegex: reject control characters in URLs and secrets.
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
  // Unspecified :: and loopback ::1
  if (allZeroPrefix && groups[5] === 0 && groups[6] === 0 && groups[7]! <= 1) {
    return true;
  }
  // IPv4-mapped ::ffff:0:0/96 or IPv4-compatible ::/96
  if (allZeroPrefix && (groups[5] === 0xffff || groups[5] === 0)) {
    const embedded: [number, number, number, number] = [
      (groups[6]! >> 8) & 0xff,
      groups[6]! & 0xff,
      (groups[7]! >> 8) & 0xff,
      groups[7]! & 0xff,
    ];
    if (isBlockedIpv4(embedded)) return true;
  }
  // NAT64 well-known prefix 64:ff9b::/96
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

/** Validate an external HTTPS URL and block userinfo, loopback, private, link-local, metadata, and ULA hosts. */
export function validateExternalJoinUrl(
  rawUrl: string
): ExternalUrlValidationResult {
  const trimmed = rawUrl.trim();
  if (!trimmed || CONTROL_CHAR_PATTERN.test(trimmed)) {
    return { ok: false, reason: 'Enter a valid HTTPS URL.' };
  }
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    return { ok: false, reason: 'Enter a valid HTTPS URL.' };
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

/** Validate external join-bot webhook registration settings. */
export function validateExternalJoinHookConfig(
  config: ExternalJoinHookConfig
): ExternalJoinConfigValidationResult {
  if (config.secret !== undefined && CONTROL_CHAR_PATTERN.test(config.secret)) {
    return {
      ok: false,
      field: 'secret',
      reason: 'Webhook secret contains invalid control characters.',
    };
  }
  if (!config.enabled && !config.webhookUrl.trim()) {
    return { ok: true };
  }
  const urlCheck = validateExternalJoinUrl(config.webhookUrl);
  if (!urlCheck.ok) {
    return { ok: false, field: 'webhookUrl', reason: urlCheck.reason };
  }
  return { ok: true, redactedEndpoint: urlCheck.redactedEndpoint };
}

/** Redact sensitive query parameters and inline passcode labels from URLs or text. */
export function redactMeetingPasscode(input: string): string {
  const withoutUrlParams = input.replace(
    /https?:\/\/[^\s"'<>]+/gi,
    (candidate) => {
      try {
        const parsed = new URL(candidate);
        let changed = false;
        if (parsed.username || parsed.password) {
          parsed.username = '';
          parsed.password = '';
          changed = true;
        }
        for (const key of [...parsed.searchParams.keys()]) {
          if (SENSITIVE_QUERY_KEYS.has(key.toLowerCase())) {
            parsed.searchParams.set(key, '[REDACTED]');
            changed = true;
          }
        }
        return changed ? parsed.toString() : candidate;
      } catch {
        return candidate;
      }
    }
  );
  return withoutUrlParams.replace(
    /\b(passcode|password|pwd|secret|token)\s*([:=])\s*([^\s&,;]+)/gi,
    '$1$2[REDACTED]'
  );
}

/** Build the versioned webhook payload; passcodes are omitted unless explicitly opted in. */
export function buildExternalJoinPayload(
  request: ExternalJoinRequest,
  options: {
    readonly botDisplayName?: string;
    readonly includePasscode?: boolean;
    readonly nowIso?: string;
  } = {}
): ExternalJoinPayload {
  const hasPasscode = Boolean(request.passcode?.trim());
  const event = request.event ?? 'meeting.join.requested';
  return {
    schemaVersion: 1,
    event,
    meetingId: request.meetingId,
    meetingUrl: options.includePasscode
      ? request.meetingUrl
      : redactMeetingPasscode(request.meetingUrl),
    ...(request.title !== undefined ? { title: request.title } : {}),
    hasPasscode,
    ...(options.includePasscode && hasPasscode
      ? { passcode: request.passcode }
      : {}),
    ...(options.botDisplayName
      ? { botDisplayName: options.botDisplayName }
      : {}),
    ...(request.requestedBy ? { requestedBy: request.requestedBy } : {}),
    ...(request.scheduledStartIso
      ? { scheduledStartIso: request.scheduledStartIso }
      : {}),
    emittedAtIso: options.nowIso ?? new Date().toISOString(),
  };
}

/** Format a log-safe summary guaranteed to exclude webhook secrets, query strings, and passcodes. */
export function formatExternalJoinLog(
  config: ExternalJoinHookConfig,
  request: ExternalJoinRequest,
  outcome: ExternalJoinDispatchResult
): string {
  const event = request.event ?? 'meeting.join.requested';
  const urlCheck = validateExternalJoinUrl(config.webhookUrl);
  const endpoint = urlCheck.ok
    ? urlCheck.redactedEndpoint
    : '[invalid-endpoint]';
  const redactedMeetingUrl = redactMeetingPasscode(request.meetingUrl);
  return `external-join-hook event=${event} meetingId=${request.meetingId} status=${outcome.status} endpoint=${endpoint} meetingUrl=${redactedMeetingUrl}`;
}

/** Send an opt-in join-bot event over HTTPS with SSRF and redirect protection. */
export async function dispatchExternalJoinHook(
  config: ExternalJoinHookConfig,
  request: ExternalJoinRequest,
  options: {
    readonly fetchImpl?: typeof fetch;
    readonly includePasscode?: boolean;
    readonly nowIso?: string;
  } = {}
): Promise<ExternalJoinDispatchResult> {
  if (!config.enabled) {
    return { status: 'skipped', reason: 'disabled' };
  }
  const event = request.event ?? 'meeting.join.requested';
  if (config.events && !config.events.includes(event)) {
    return { status: 'skipped', reason: 'event_not_subscribed' };
  }
  const webhookCheck = validateExternalJoinUrl(config.webhookUrl);
  if (!webhookCheck.ok) {
    return { status: 'rejected', reason: webhookCheck.reason };
  }
  const meetingCheck = validateExternalJoinUrl(request.meetingUrl);
  if (!meetingCheck.ok) {
    return {
      status: 'rejected',
      reason: `Invalid meeting URL: ${meetingCheck.reason}`,
    };
  }
  if (config.secret !== undefined && CONTROL_CHAR_PATTERN.test(config.secret)) {
    return {
      status: 'rejected',
      reason: 'Webhook secret contains invalid control characters.',
    };
  }

  const payload = buildExternalJoinPayload(
    { ...request, meetingUrl: meetingCheck.url, event },
    {
      botDisplayName: config.botDisplayName,
      includePasscode: options.includePasscode,
      nowIso: options.nowIso,
    }
  );
  const fetchFn = options.fetchImpl ?? fetch;
  try {
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
      'X-Rox-Join-Hook-Event': event,
    };
    if (config.secret) {
      headers['X-Rox-Join-Hook-Secret'] = config.secret;
    }
    const response = await fetchFn(webhookCheck.url, {
      method: 'POST',
      headers,
      redirect: 'error',
      body: JSON.stringify(payload),
    });
    if (!response.ok) {
      return {
        status: 'failed',
        statusCode: response.status,
        endpoint: webhookCheck.redactedEndpoint,
        error: `Webhook returned HTTP ${response.status}.`,
      };
    }
    return {
      status: 'sent',
      statusCode: response.status,
      endpoint: webhookCheck.redactedEndpoint,
    };
  } catch {
    return {
      status: 'failed',
      endpoint: webhookCheck.redactedEndpoint,
      error: 'Webhook request failed.',
    };
  }
}
