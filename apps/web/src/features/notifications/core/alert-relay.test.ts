import { describe, expect, it, vi } from 'vitest';
import {
  formatAlertRelayLog,
  formatAlertRelayPayload,
  redactAlertSecrets,
  sendAlertRelay,
  validateAlertRelayConfig,
  validateAlertRelayUrl,
} from './alert-relay';

const SAMPLE_TOKEN = '123456789:ABCDEFghijklmnopQRSTuvwx12345';

const SAMPLE_EVENT = {
  id: 'evt-1',
  kind: 'channel_mention',
  targetName: '#eng',
  title: 'Mentioned in thread',
  body: 'Please rotate token=supersecret123 and Bearer abc.def.ghi',
  occurredAtIso: '2026-12-21T18:05:00.000Z',
};

describe('alert-relay', () => {
  it('allows public HTTPS URLs and strips query strings from redacted endpoints', () => {
    const result = validateAlertRelayUrl(
      'https://alerts.example.com/webhook?key=secret-key#hash'
    );
    expect(result).toEqual({
      ok: true,
      url: 'https://alerts.example.com/webhook?key=secret-key#hash',
      redactedEndpoint: 'https://alerts.example.com/webhook',
    });
  });

  it.each([
    ['http', 'http://alerts.example.com/webhook'],
    ['userinfo', 'https://admin:pw@alerts.example.com/webhook'],
    ['localhost', 'https://localhost:3000/webhook'],
    ['loopback', 'https://127.0.0.1/webhook'],
    ['RFC1918 10/8', 'https://10.2.3.4/webhook'],
    ['RFC1918 172.16/12', 'https://172.20.0.5/webhook'],
    ['RFC1918 192.168/16', 'https://192.168.0.1/webhook'],
    ['link-local metadata', 'https://169.254.169.254/latest/meta-data'],
    ['GCP metadata', 'https://metadata.google.internal/computeMetadata/v1'],
    ['IPv6 loopback', 'https://[::1]/webhook'],
    ['IPv6 ULA fc00', 'https://[fc00::1234]/webhook'],
    ['IPv6 ULA fd00', 'https://[fd00::1]/webhook'],
    ['IPv6 link-local', 'https://[fe80::1]/webhook'],
    ['IPv6 mapped metadata', 'https://[::ffff:169.254.169.254]/webhook'],
  ])('blocks %s URLs', (_label, url) => {
    expect(validateAlertRelayUrl(url).ok).toBe(false);
  });

  it('validates telegram config without exposing bot tokens', () => {
    const valid = validateAlertRelayConfig({
      enabled: true,
      mode: 'telegram',
      webhookUrl: '',
      telegramBotToken: SAMPLE_TOKEN,
      telegramChatId: '-1001234567890',
    });
    expect(valid.ok).toBe(true);
    if (valid.ok) {
      expect(valid.redactedEndpoint).not.toContain(SAMPLE_TOKEN);
      expect(valid.redactedEndpoint).toContain('[REDACTED]');
    }

    const badToken = validateAlertRelayConfig({
      enabled: true,
      mode: 'telegram',
      webhookUrl: '',
      telegramBotToken: 'short-bad-token',
      telegramChatId: '-1001234567890',
    });
    expect(badToken.ok).toBe(false);
    if (!badToken.ok) {
      expect(badToken.field).toBe('telegramBotToken');
      expect(badToken.reason).not.toContain('short-bad-token');
    }
  });

  it('omits message preview by default and redacts secrets when enabled', () => {
    expect(redactAlertSecrets(`bot${SAMPLE_TOKEN}`)).toBe('bot[REDACTED]');

    const withoutPreview = formatAlertRelayPayload(
      {
        enabled: true,
        mode: 'webhook',
        webhookUrl: 'https://alerts.example.com/hook',
        includePreview: false,
      },
      SAMPLE_EVENT
    );
    expect(
      'body' in withoutPreview ? withoutPreview.body : undefined
    ).toBeUndefined();

    const telegramWithPreview = formatAlertRelayPayload(
      {
        enabled: true,
        mode: 'telegram',
        webhookUrl: '',
        telegramBotToken: SAMPLE_TOKEN,
        telegramChatId: '@rox_alerts',
        includePreview: true,
      },
      SAMPLE_EVENT
    );
    expect('text' in telegramWithPreview).toBe(true);
    if ('text' in telegramWithPreview) {
      expect(telegramWithPreview.text).not.toContain('supersecret123');
      expect(telegramWithPreview.text).not.toContain('abc.def.ghi');
      expect(telegramWithPreview.text).toContain('[REDACTED]');
    }
  });

  it('skips when disabled, blocks unsafe URLs, and redacts logs on delivery failure', async () => {
    const fetchImpl = vi.fn<typeof fetch>(async () => {
      throw new Error(`boom ${SAMPLE_TOKEN}`);
    });

    const skipped = await sendAlertRelay(
      { enabled: false, mode: 'webhook', webhookUrl: '' },
      SAMPLE_EVENT,
      fetchImpl
    );
    expect(skipped).toEqual({ status: 'skipped', reason: 'disabled' });
    expect(fetchImpl).not.toHaveBeenCalled();

    const rejected = await sendAlertRelay(
      {
        enabled: true,
        mode: 'webhook',
        webhookUrl: 'https://10.0.0.1/hook',
      },
      SAMPLE_EVENT,
      fetchImpl
    );
    expect(rejected.status).toBe('rejected');
    expect(fetchImpl).not.toHaveBeenCalled();

    const telegramConfig = {
      enabled: true,
      mode: 'telegram' as const,
      webhookUrl: '',
      telegramBotToken: SAMPLE_TOKEN,
      telegramChatId: '-1001234567890',
    };
    const failed = await sendAlertRelay(
      telegramConfig,
      SAMPLE_EVENT,
      fetchImpl
    );
    expect(failed.status).toBe('failed');
    if (failed.status === 'failed') {
      expect(failed.endpoint).not.toContain(SAMPLE_TOKEN);
      expect(failed.error).not.toContain(SAMPLE_TOKEN);
    }
    expect(fetchImpl.mock.calls[0]?.[1]?.redirect).toBe('error');

    const log = formatAlertRelayLog(telegramConfig, SAMPLE_EVENT, failed);
    expect(log).not.toContain(SAMPLE_TOKEN);
    expect(log).toContain('[REDACTED]');
  });
});
