import { setInterfaceLanguage } from '@app/lib/i18n';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { TEST_CATALOG, testTemplate } from '../tests/catalog';
import {
  commitmentCalendar,
  importCommitmentLayout,
  initialCommitmentLayout,
  moveCommitmentField,
  verifyCommitment,
} from './commitment';
import { createEmptyDraft, validateRoutineDraft } from './routine-draft';
import {
  availableTemplates,
  featuredTemplates,
  templateChain,
  templateDraft,
} from './routine-templates';

// The default language is Russian; these tests read the English text.
beforeAll(() => setInterfaceLanguage('en'));

vi.mock(
  '@property/identifiers',
  async () => await vi.importActual('@property/identifiers')
);
vi.mock('@core/constant/allBlocks', () => ({
  blockNameToDefaultFile: () => 'New routine',
}));

const base = { ...createEmptyDraft('model'), triggers: [], enabled: true };
const target = { kind: 'model' as const, model: 'model' };
const template = testTemplate;

describe('routine templates', () => {
  it('starts code templates with the scheduler’s code', () => {
    const inbox = templateDraft(template('inbox'), base, {
      target,
      codeSteps: true,
    });
    expect(inbox).toMatchObject({
      name: 'Sort my inbox',
      description: 'AI labels new email by topic',
      triggers: [{ kind: 'event', events: ['email.message_received'] }],
      steps: [{ kind: 'code', title: 'Label by topic' }],
    });
  });

  it('falls back to Ask AI, kept in the simple form, where code is unavailable', () => {
    const inbox = templateDraft(template('inbox'), base, {
      target,
      codeSteps: false,
    });
    expect(inbox.steps).toBeUndefined();
    expect(inbox.prompt).toMatch(/Label this email/);
    // The scheduler serves no code where code can't be saved.
    const served = templateDraft(
      { ...template('inbox'), code: undefined },
      base,
      { target, codeSteps: true }
    );
    expect(served.prompt).toMatch(/Label this email/);
  });

  it('schedules briefs on weekdays in the served zone and keeps the update trigger’s condition', () => {
    const brief = templateDraft(template('brief'), base, {
      target,
      codeSteps: true,
    });
    expect(brief.triggers).toMatchObject([
      {
        kind: 'schedule',
        frequency: 'week',
        time: '09:00',
        daysOfWeek: ['2', '3', '4', '5', '6'],
        timezone: 'America/New_York',
      },
    ]);
    expect(validateRoutineDraft(brief, true)).toBeNull();
    const updates = templateDraft(template('updates'), base, {
      target,
      codeSteps: true,
    });
    expect(updates.triggers).toMatchObject([
      { events: ['task.status_changed'], condition: expect.any(String) },
    ]);
    expect(updates.steps).toMatchObject([{ kind: 'code' }]);
  });

  it('says what starts each card and whether AI acts', () => {
    expect(templateChain(template('brief'))).toEqual({
      trigger: 'Weekdays at 9:00 AM',
      action: 'Ask AI',
      actionAi: true,
    });
    expect(templateChain(template('updates')).actionAi).toBe(false);
  });

  it('features four templates on the list, filling in when one is off', () => {
    const keys = (decisions: boolean) =>
      featuredTemplates(TEST_CATALOG, decisions).map(
        (template) => template.key
      );
    expect(keys(true)).toEqual(['inbox', 'triage', 'brief', 'updates']);
    // Without decisions Share updates can't run; Chase stuck tasks fills in.
    expect(keys(false)).toEqual(['inbox', 'triage', 'brief', 'stuck']);
  });

  it('offers templates that need decisions only when decisions are available', () => {
    const keys = (decisions: boolean) =>
      availableTemplates(TEST_CATALOG, decisions).map(
        (template) => template.key
      );
    expect(keys(true)).toContain('updates');
    // Without decisions it would announce every status change as done.
    expect(keys(false)).not.toContain('updates');
    expect(keys(false)).toContain('inbox');
    // A routine only the drafter and suggestions see is never a template.
    expect(keys(true)).not.toContain('invoices');
  });
});

describe('portable commitment layouts', () => {
  it('moves only the chosen fields and does not accept data or extra actions', () => {
    const layout = initialCommitmentLayout();
    const moved = moveCommitmentField(layout, 'quote', -1);
    expect(moved.fields).toEqual(['quote', 'promise', 'deadline', 'draft']);
    expect(layout.fields[0]).toBe('promise');
    expect(importCommitmentLayout(JSON.stringify(moved))).toEqual(moved);
    expect(
      importCommitmentLayout(JSON.stringify({ ...moved, send: true }))
    ).toBeUndefined();
    expect(
      importCommitmentLayout(
        JSON.stringify({ ...moved, quote: 'private text' })
      )
    ).toBeUndefined();
    expect(
      importCommitmentLayout(JSON.stringify({ ...moved, leadMinutes: -10 }))
    ).toBeUndefined();
    expect(
      importCommitmentLayout(
        JSON.stringify({
          ...moved,
          fields: ['quote', 'promise', 'deadline', 'quote'],
        })
      )
    ).toBeUndefined();
    expect(importCommitmentLayout('{"kind":')).toBeUndefined();
  });

  it('requires exact evidence and a real date at an explicit UTC offset', () => {
    const input = {
      message: 'Please send a proposal before Friday.',
      quote: 'send a proposal',
      promise: 'Prepare proposal',
      wall: '2032-02-29T02:15',
      offset: '+05:30',
      draft: 'Working on it.',
    };
    expect(verifyCommitment(input)?.deadline.toISOString()).toBe(
      '2032-02-28T20:45:00.000Z'
    );
    expect(
      verifyCommitment({ ...input, message: 'Please call.' })
    ).toBeUndefined();
    expect(verifyCommitment({ ...input, quote: ' ' })).toBeUndefined();
    expect(
      verifyCommitment({ ...input, wall: '2031-02-29T02:15' })
    ).toBeUndefined();
    expect(verifyCommitment({ ...input, offset: '+14:30' })).toBeUndefined();
    expect(verifyCommitment({ ...input, draft: ' ' })).toBeUndefined();
  });

  it('exports a folded reminder without recipients, quotes or reply drafts', () => {
    const file = commitmentCalendar(
      {
        promise: 'Договор'.repeat(20) + '\r\nATTENDEE:test',
        deadline: new Date('2032-03-01T12:30Z'),
        quote: 'private quote',
        draft: 'private draft',
      },
      60,
      'event-id',
      new Date('2032-03-01T00:00Z')
    );
    expect(file).toContain('DTSTART:20320301T123000Z');
    expect(file).toContain('TRIGGER:-PT60M');
    expect(file).not.toContain('private');
    expect(file).not.toContain('\r\nATTENDEE:');
    expect(
      file
        .split('\r\n')
        .every((line) => new TextEncoder().encode(line).length <= 75)
    ).toBe(true);
  });
});
