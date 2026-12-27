import { afterEach, describe, expect, test } from 'bun:test';
import type {
  Agent as AgentRecord,
  BotProposal as BotProposalRecord,
} from '../generated/storage/types.gen';
import { Macro } from '../src/macro';
import { RoxForbiddenError } from '../src/utils';

const originalFetch = globalThis.fetch;

afterEach(() => {
  globalThis.fetch = originalFetch;
});

const BOT = '0198a4cc-e138-7670-a308-a6b766602700';
const SKILL = '0198a4cc-e138-7670-a308-a6b766602701';
const ROUTINE = '0198a4cc-e138-7670-a308-a6b766602702';
const SESSION = '0198a4cc-e138-7670-a308-a6b766602703';
const ENTRY = '0198a4cc-e138-7670-a308-a6b766602704';
const AT = '2026-12-21T08:00:00Z';
const LATER = '2026-12-22T08:00:00Z';

const record: AgentRecord = {
  bot: {
    id: BOT,
    kind: 'owned',
    owner: { type: 'user', user_id: 'macro|owner@example.com' },
    name: 'Post',
    handle: 'post',
    description: null,
    avatar_url: null,
    created_by: 'macro|owner@example.com',
    created_at: AT,
    updated_at: AT,
    deleted_at: null,
    has_agent: true,
  },
  instructions: 'Sort my mail.',
  harness: 'in-memory',
  personal: true,
  channel_scope: 'all',
  channel_ids: [],
  mcp: { scope: 'owner_connections' },
  is_coding: false,
  paused: { at: AT, by: { type: 'program', bot_id: BOT } },
};

const proposal: BotProposalRecord = {
  id: '0198a4cc-e138-7670-a308-a6b766602705',
  bot_id: BOT,
  proposed_by: BOT,
  change: { kind: 'enable_skill', skill_id: SKILL },
  previous: null,
  subject: 'Weekly report',
  status: 'pending',
  created_at: AT,
  expires_at: LATER,
};

const modes = [
  { actionType: 'send_email', mode: 'hand_over' },
  { actionType: 'act_on_website', mode: 'ask_first' },
];
const skill = { skillId: SKILL, enabled: false, updatedAt: AT };

/** What the app's profile of the bot reads, by path. */
const PROFILE: Record<string, unknown> = {
  '/agents': [record],
  [`/bots/${BOT}/action-modes`]: modes,
  [`/bots/${BOT}/action-grants`]: [
    {
      id: '0198a4cc-e138-7670-a308-a6b766602706',
      actionType: 'send_email',
      automationId: ROUTINE,
      recipients: ['friend@example.com'],
      grantedAt: AT,
    },
  ],
  [`/bots/${BOT}/action-requests`]: [
    {
      id: '0198a4cc-e138-7670-a308-a6b766602707',
      botId: BOT,
      sessionId: SESSION,
      operation: 'SendEmail',
      actionType: 'send_email',
      summary: 'Send email to friend@example.com: Report',
      recipients: ['friend@example.com'],
      content: { subject: 'Report' },
      status: 'pending',
      createdAt: AT,
      expiresAt: LATER,
    },
  ],
  [`/bots/${BOT}/external-actions`]: [
    {
      id: '0198a4cc-e138-7670-a308-a6b766602708',
      botId: BOT,
      sessionId: SESSION,
      actionType: 'send_email',
      summary: 'Send email to friend@example.com: Hello',
      recipients: ['friend@example.com'],
      outcome: 'done',
      grantId: '0198a4cc-e138-7670-a308-a6b766602706',
      createdAt: AT,
    },
  ],
  [`/bots/${BOT}/skills`]: { skills: [skill] },
  [`/bots/${BOT}/browser`]: {
    available: true,
    session: {
      id: 'browser-1',
      host: 'example.com',
      url: 'https://example.com/login',
      tab: '5f1c',
      openedAt: AT,
      state: 'waiting',
      request: {
        id: 'request-1',
        reason: 'Sign in.',
        status: 'waiting',
        createdAt: AT,
        expiresAt: LATER,
      },
    },
  },
  [`/bots/${BOT}/browser/sites`]: [{ site: 'example.com', addedAt: AT }],
  [`/bots/${BOT}/browser/logins`]: [
    { site: 'example.com', savedAt: AT, expiresAt: LATER },
  ],
  [`/bots/proposals?bot_id=${BOT}`]: [proposal],
  [`/memory/entries?botId=${BOT}`]: {
    general: { entries: [], revision: 0 },
    bot: [
      {
        id: ENTRY,
        content: 'Invoices go to the accountant.',
        sourceSessionId: SESSION,
        createdAt: AT,
        updatedAt: AT,
      },
    ],
  },
  '/scheduled-actions/bot-limit': {
    limitMicros: 50_000_000,
    source: 'default',
    spentMicros: 3_000_000,
    remainingMicros: 47_000_000,
    level: 'normal',
    resetsAt: LATER,
    defaultRunCapMicros: 5_000_000,
    bots: [{ botId: BOT, spentMicros: 2_000_000, dailyCapMicros: 10_000_000 }],
  },
  [`/scheduled-actions/initiative/bots/${BOT}`]: { enabled: false },
  [`/bot-spend/${BOT}?days=7`]: {
    from: AT,
    until: LATER,
    days: [],
    automations: [
      {
        automationId: ROUTINE,
        runs: 2,
        spend: {
          calls: 5,
          costMicros: 40_000,
          inputTokens: 10,
          outputTokens: 20,
          cacheReadTokens: 0,
          cacheWriteTokens: 0,
        },
      },
    ],
  },
  [`/scheduled-actions/${ROUTINE}/run-costs`]: {
    samples: 4,
    lowestMicros: 10_000,
    medianMicros: 20_000,
    highestMicros: 90_000,
  },
  [`/scheduled-actions/${ROUTINE}/dry-run`]: {
    run_id: SESSION,
    status: 'finished',
    by_person: true,
    current: true,
    started_at: AT,
    drafts: [
      {
        summary: 'Send email to friend@example.com',
        recipients: ['friend@example.com'],
      },
    ],
  },
};

function macroOver(
  answer: (path: string, request: Request) => Response,
): Macro {
  globalThis.fetch = (async (input, init) => {
    const request = input instanceof Request ? input : new Request(input, init);
    const { pathname, search } = new URL(request.url);
    return answer(`${pathname}${search}`, request);
  }) as typeof fetch;
  const host = 'https://rox.example.test';
  return new Macro({
    token: 'user-token',
    hosts: {
      storage: host,
      cognition: host,
      'agent-harness': host,
      'scheduled-action': host,
    },
  });
}

/** Answers what the profile reads, and fails on any other request. */
function profile(): Macro {
  return macroOver((path, request) => {
    const body = PROFILE[path];
    if (request.method !== 'GET' || body === undefined)
      throw new Error(`unexpected ${request.method} ${path}`);
    return Response.json(body);
  });
}

describe("the user's own bots", () => {
  test('list() shows the pause, modes, skills and proposals, and no model', async () => {
    const [bot] = await profile().agents.list();

    expect(await bot?.personal()).toBe(true);
    expect(await bot?.defaultModel()).toBeUndefined();
    const paused = await bot?.paused();
    expect(paused?.by).toBe('program');
    expect(paused?.agent?.id).toBe(BOT);
    // What a program prints is what the model reads.
    expect(JSON.parse(JSON.stringify(bot))).toEqual({
      id: BOT,
      detail: record,
      settings: { actionModes: modes, skills: [skill], proposals: [proposal] },
    });
  });

  test('list() asks nothing more about an agent that is not one', async () => {
    const paths: string[] = [];
    const macro = macroOver((path) => {
      paths.push(path);
      return Response.json([
        { ...record, personal: false, harness: 'cursor', default_model: 'x' },
      ]);
    });

    const [agent] = await macro.agents.list();

    expect(await agent?.personal()).toBe(false);
    expect(paths).toEqual(['/agents']);
  });

  test('a bot reads about itself what each tab of its profile shows', async () => {
    const macro = profile();
    const bot = macro.agents.byId(BOT);

    // Activity
    const [request] = await bot.actionRequests();
    expect(request).toMatchObject({
      summary: 'Send email to friend@example.com: Report',
      content: { subject: 'Report' },
      status: 'pending',
      expiresAt: LATER,
    });
    expect(request?.session.id).toBe(SESSION);
    const [action] = await bot.externalActions();
    expect(action).toMatchObject({ outcome: 'done', allowedBy: 'grant' });
    expect((await bot.proposals()).map((one) => one.record)).toEqual([
      proposal,
    ]);

    // Schedule
    const routine = macro.routines.byId(ROUTINE);
    expect(await routine.dryRun()).toMatchObject({
      by_person: true,
      drafts: [{ summary: 'Send email to friend@example.com' }],
    });

    // Memory
    const [entry] = await bot.memory();
    expect(entry?.content).toBe('Invoices go to the accountant.');
    expect(entry?.source?.id).toBe(SESSION);

    // Connections
    expect(await bot.apps()).toEqual({ scope: 'owner_connections' });
    expect(await bot.channelScope()).toBe('all');
    const { available, session: browser } = await bot.browser();
    expect(available).toBe(true);
    expect(browser?.host).toBe('example.com');
    expect(browser?.tab).toBe('5f1c');
    expect(browser?.state).toBe('waiting');
    expect(browser?.request).toEqual({
      reason: 'Sign in.',
      status: 'waiting',
      createdAt: AT,
      expiresAt: LATER,
    });
    expect((await bot.browserSites()).map(({ site }) => site)).toEqual([
      'example.com',
    ]);
    expect((await bot.browserLogins())[0]?.expiresAt).toBe(LATER);

    // Spend
    const { bots, ...limit } = await macro.agents.dailyLimit();
    expect(limit).toMatchObject({
      limitMicros: 50_000_000,
      spentMicros: 3_000_000,
    });
    expect(bots.map(({ bot: { id }, ...part }) => ({ id, ...part }))).toEqual([
      {
        id: BOT,
        spentMicros: 2_000_000,
        dailyCapMicros: 10_000_000,
        runCapMicros: undefined,
      },
    ]);
    expect((await routine.runCosts())?.medianMicros).toBe(20_000);
    const [spent] = (await bot.spend({ days: 7 })).automations;
    expect(spent?.automation.id).toBe(ROUTINE);
    expect(spent?.spend.costMicros).toBe(40_000);

    // Settings
    expect((await bot.initiative()).enabled).toBe(false);
    expect(await bot.instructions()).toBe('Sort my mail.');
    const settings = await bot.settings();
    expect(settings.actionModes as unknown).toEqual(modes);
    expect(settings.skills.map(({ id, enabled }) => ({ id, enabled }))).toEqual(
      [{ id: SKILL, enabled: false }],
    );
    const [grant] = await bot.actionGrants();
    expect(grant?.recipients).toEqual(['friend@example.com']);
    expect(grant?.automation?.id).toBe(ROUTINE);
  });

  test("a program's update() of a personal bot throws the proposal message", async () => {
    const message =
      "Nothing changed yet: only the owner of a personal bot can make this change. It is saved as a proposal in the bot's chat, where they can apply or reject it. Tell them it is waiting, and do not try another way.";
    const requests: string[] = [];
    const macro = macroOver((path, request) => {
      requests.push(`${request.method} ${path}`);
      return Response.json({ message, proposal }, { status: 403 });
    });

    const update = macro.agents.byId(BOT).update({ instructions: 'Be brief.' });

    const error = await update.then(
      () => undefined,
      (thrown: unknown) => thrown,
    );
    expect(error).toBeInstanceOf(RoxForbiddenError);
    expect((error as RoxForbiddenError).message).toContain(message);
    expect((error as RoxForbiddenError).data).toEqual({ message, proposal });
    expect(requests).toEqual([`PATCH /agents/${BOT}`]);
  });

  test('a bot gives itself less through the routes that let a program', async () => {
    const sent: unknown[] = [];
    const macro = macroOver((path, request) => {
      if (request.method === 'GET') return Response.json(PROFILE[path]);
      sent.push(`${request.method} ${path}`);
      return request.method === 'POST'
        ? Response.json({ at: AT, by: { type: 'program', bot_id: BOT } })
        : new Response(null, { status: 204 });
    });
    const bot = macro.agents.byId(BOT);

    expect((await bot.pause()).agent?.id).toBe(BOT);
    await bot.setActionMode('send_email', 'hand_over');
    await (await bot.browser()).session?.close();
    await (await bot.browserSites())[0]?.remove();
    await (await bot.browserLogins())[0]?.revoke();
    await (await bot.memory())[0]?.delete();

    expect(sent).toEqual([
      `POST /bots/${BOT}/pause`,
      `PUT /bots/${BOT}/action-modes/send_email`,
      `DELETE /bots/${BOT}/browser/sessions/browser-1`,
      `DELETE /bots/${BOT}/browser/sites/example.com`,
      `DELETE /bots/${BOT}/browser/logins/example.com`,
      `DELETE /memory/entries/${ENTRY}`,
    ]);
  });
});
