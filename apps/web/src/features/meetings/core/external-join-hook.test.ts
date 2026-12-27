import { describe, expect, it, vi } from 'vitest';
import {
  buildExternalJoinPayload,
  dispatchExternalJoinHook,
  formatExternalJoinLog,
  redactMeetingPasscode,
  validateExternalJoinHookConfig,
  validateExternalJoinUrl,
} from './external-join-hook';

describe('external-join-hook', () => {
  it('accepts public HTTPS URLs and strips query strings from redacted endpoints', () => {
    const result = validateExternalJoinUrl(
      'https://hooks.example.com:8443/meetings/join?token=supersecret#frag'
    );
    expect(result).toEqual({
      ok: true,
      url: 'https://hooks.example.com:8443/meetings/join?token=supersecret#frag',
      redactedEndpoint: 'https://hooks.example.com:8443/meetings/join',
    });
    expect(validateExternalJoinUrl('https://93.184.216.34/hook').ok).toBe(true);
    expect(validateExternalJoinUrl('https://172.32.0.1/hook').ok).toBe(true);
  });

  it.each([
    ['http scheme', 'http://hooks.example.com/join'],
    ['javascript scheme', 'javascript:alert(1)'],
    ['userinfo', 'https://user:pass@hooks.example.com/join'],
    ['localhost', 'https://localhost/join'],
    ['localhost trailing dot', 'https://localhost./join'],
    ['sub.localhost', 'https://bot.localhost/join'],
    ['dot local', 'https://bot.local/join'],
    ['dot internal', 'https://service.internal/join'],
    ['metadata hostname', 'https://metadata.google.internal/computeMetadata'],
    ['IPv4 loopback', 'https://127.0.0.1/join'],
    ['IPv4 unspecified', 'https://0.0.0.0/join'],
    ['IPv4 RFC1918 10/8', 'https://10.1.2.3/join'],
    ['IPv4 RFC1918 172.16/12', 'https://172.16.5.4/join'],
    ['IPv4 RFC1918 192.168/16', 'https://192.168.1.10/join'],
    ['IPv4 CGNAT', 'https://100.64.0.1/join'],
    ['IPv4 metadata link-local', 'https://169.254.169.254/latest/meta-data'],
    ['IPv6 loopback', 'https://[::1]/join'],
    ['IPv6 unspecified', 'https://[::]/join'],
    ['IPv6 ULA fc00', 'https://[fc00::1]/join'],
    ['IPv6 ULA fd00', 'https://[fd12:3456::1]/join'],
    ['IPv6 link-local', 'https://[fe80::1]/join'],
    ['IPv6 mapped loopback', 'https://[::ffff:127.0.0.1]/join'],
    ['IPv6 mapped metadata', 'https://[::ffff:169.254.169.254]/join'],
    ['IPv6 mapped RFC1918', 'https://[::ffff:10.0.0.1]/join'],
    ['IPv6 NAT64 private', 'https://[64:ff9b::10.0.0.1]/join'],
  ])('blocks %s URLs', (_label, url) => {
    const result = validateExternalJoinUrl(url);
    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.reason).not.toContain('pass');
      expect(result.reason).not.toContain('token');
    }
  });

  it('redacts meeting passcodes and sensitive query parameters', () => {
    const redacted = redactMeetingPasscode(
      'Join https://meet.example.com/j/123?pwd=my-secret-pwd&role=guest passcode=987654'
    );
    expect(redacted).not.toContain('my-secret-pwd');
    expect(redacted).not.toContain('987654');
    expect(redacted).toContain('[REDACTED]');
    expect(redacted).toContain('role=guest');
  });

  it('omits passcodes from payloads by default and redacts logs', () => {
    const config = {
      enabled: true,
      webhookUrl: 'https://hooks.example.com/join?token=wh_secret_123',
      secret: 'hmac_secret_456',
      botDisplayName: 'Rox Notetaker',
    };
    const request = {
      meetingId: 'mtg-42',
      meetingUrl: 'https://meet.example.com/j/42?pwd=room-password-789',
      title: 'Weekly sync',
      passcode: 'room-password-789',
    };

    const defaultPayload = buildExternalJoinPayload(request, {
      botDisplayName: config.botDisplayName,
      nowIso: '2026-12-21T18:00:00.000Z',
    });
    expect(defaultPayload.hasPasscode).toBe(true);
    expect(defaultPayload.passcode).toBeUndefined();
    expect(defaultPayload.meetingUrl).not.toContain('room-password-789');

    const log = formatExternalJoinLog(config, request, {
      status: 'sent',
      statusCode: 202,
      endpoint: 'https://hooks.example.com/join',
    });
    expect(log).not.toContain('wh_secret_123');
    expect(log).not.toContain('hmac_secret_456');
    expect(log).not.toContain('room-password-789');
    expect(log).toContain('endpoint=https://hooks.example.com/join');
  });

  it('validates config, skips when disabled, rejects SSRF, and posts with redirect=error', async () => {
    expect(
      validateExternalJoinHookConfig({ enabled: false, webhookUrl: '' }).ok
    ).toBe(true);
    expect(
      validateExternalJoinHookConfig({
        enabled: true,
        webhookUrl: 'https://169.254.169.254/latest',
      }).ok
    ).toBe(false);

    const fetchImpl = vi.fn<typeof fetch>(
      async () => new Response(null, { status: 202 })
    );
    const skipped = await dispatchExternalJoinHook(
      { enabled: false, webhookUrl: 'https://hooks.example.com/join' },
      { meetingId: 'm1', meetingUrl: 'https://meet.example.com/m1' },
      { fetchImpl }
    );
    expect(skipped).toEqual({ status: 'skipped', reason: 'disabled' });
    expect(fetchImpl).not.toHaveBeenCalled();

    const rejected = await dispatchExternalJoinHook(
      { enabled: true, webhookUrl: 'https://192.168.1.5/join' },
      { meetingId: 'm1', meetingUrl: 'https://meet.example.com/m1' },
      { fetchImpl }
    );
    expect(rejected.status).toBe('rejected');
    expect(fetchImpl).not.toHaveBeenCalled();

    const sent = await dispatchExternalJoinHook(
      {
        enabled: true,
        webhookUrl: 'https://hooks.example.com/join?key=secret-qs',
        secret: 'top-secret',
        events: ['meeting.join.requested'],
      },
      {
        meetingId: 'm1',
        meetingUrl: 'https://meet.example.com/m1?pwd=abc',
        passcode: 'abc',
      },
      { fetchImpl, nowIso: '2026-12-21T18:00:00.000Z' }
    );
    expect(sent).toEqual({
      status: 'sent',
      statusCode: 202,
      endpoint: 'https://hooks.example.com/join',
    });
    expect(fetchImpl).toHaveBeenCalledOnce();
    const init = fetchImpl.mock.calls[0]?.[1];
    expect(init?.redirect).toBe('error');
    expect(String(init?.body)).not.toContain('abc');
  });

  it('redacts error results when fetch fails', async () => {
    const fetchImpl = vi.fn<typeof fetch>(async () => {
      throw new Error('network error leaking secret=xyz');
    });
    const failed = await dispatchExternalJoinHook(
      {
        enabled: true,
        webhookUrl: 'https://hooks.example.com/join?token=xyz',
        secret: 'xyz',
      },
      { meetingId: 'm2', meetingUrl: 'https://meet.example.com/m2?pwd=p1' },
      { fetchImpl }
    );
    expect(failed.status).toBe('failed');
    if (failed.status === 'failed') {
      expect(failed.error).not.toContain('xyz');
      expect(failed.endpoint).not.toContain('xyz');
    }
  });
});
