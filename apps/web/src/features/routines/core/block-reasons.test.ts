import { describe, expect, it } from 'vitest';
import { readBlockReasons } from './block-reasons';

describe('readBlockReasons', () => {
  it('reads nothing for a routine without a bot', () => {
    expect(readBlockReasons({})).toEqual([]);
    expect(readBlockReasons({ bot: null })).toEqual([]);
    expect(readBlockReasons({ bot: { bot_id: 'a' } })).toEqual([]);
  });

  it('keeps every known reason, in one order, and drops unknown ones', () => {
    const bot = {
      block_reasons: [
        'awaiting_dry_run',
        'from_a_newer_server',
        // Sent by older servers; nothing sets them any more.
        'needs_login',
        'plan_limit',
        'failures',
      ],
    };
    expect(readBlockReasons({ bot })).toEqual(['failures', 'awaiting_dry_run']);
  });
});
