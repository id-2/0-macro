import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { render, screen, within } from '@solidjs/testing-library';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import type { DraftedKind } from '../core/dry-run';
import { frequencyLimits } from '../core/frequency';
import { RoutineBotCard, type RunForecast } from './routine-bot-card';

beforeAll(() => {
  setInterfaceLanguage('en');
});
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

function show(card: {
  forecast?: RunForecast;
  actions?: DraftedKind[];
  overlaps?: string[];
}) {
  const onQuiet = vi.fn();
  render(() => (
    <RoutineBotCard
      forecast={card.forecast ?? { status: 'ready' }}
      onRetryForecast={() => undefined}
      actions={card.actions}
      frequency={frequencyLimits([{ kind: 'event' }])}
      overlaps={card.overlaps ?? []}
      priority={null}
      quiet={false}
      quietPending={false}
      onQuiet={onQuiet}
    />
  ));
  return {
    onQuiet,
    row: (name: string) =>
      screen.getByText(name).closest('div')?.textContent ?? '',
  };
}

describe('what a bot’s routine costs', () => {
  it('is an estimate, bounded by the cap, before the first run', () => {
    const { row } = show({
      forecast: { status: 'ready', capMicros: 5_000_000 },
    });
    expect(row('Cost of one run')).toContain('Estimate');
    expect(row('Cost of one run')).toContain('$5.00');
  });

  it('is a figure from other automations, still marked as an estimate', () => {
    const { row } = show({
      forecast: {
        status: 'ready',
        capMicros: 5_000_000,
        guess: { micros: 120_000, basis: 3 },
      },
    });
    const cost = row('Cost of one run');
    for (const part of ['Estimate', '$0.12', '3 other automations', '$5.00'])
      expect(cost).toContain(part);
  });

  it('is the middle and the range of its latest runs', () => {
    const { row } = show({
      forecast: {
        status: 'ready',
        capMicros: 5_000_000,
        costs: {
          samples: 10,
          medianMicros: 120_000,
          lowestMicros: 80_000,
          highestMicros: 300_000,
        },
      },
    });
    const cost = row('Cost of one run');
    for (const part of ['$0.12', '$0.08', '$0.30', '10'])
      expect(cost).toContain(part);
    expect(cost).not.toContain('Estimate');
    expect(cost).not.toContain('$5.00');
  });
});

describe('what a bot’s routine does', () => {
  it('names each type of action with whom it reaches', () => {
    show({
      actions: [
        { type: 'send_email', recipients: ['ada@example.com', '#sales'] },
        { type: 'a_newer_type', recipients: [] },
        { type: 'read', recipients: [], sites: ['news.example.com'] },
      ],
    });
    const [email, unknown, page] = screen.getAllByRole('listitem');
    expect(email.textContent).toContain('Send email');
    expect(email.textContent).toContain('ada@example.com, #sales');
    expect(unknown.textContent).not.toContain('a_newer_type');
    expect(page.textContent).toContain('Website: news.example.com');
    expect(page.textContent).not.toContain('To:');
  });

  it('warns of another bot on the same event', () => {
    show({ overlaps: ['News and Digest wait for the same event.'] });
    expect(screen.getByRole('note').textContent).toContain('Digest');
  });

  it('asks for quiet mode', () => {
    const { onQuiet } = show({});
    const card = screen.getByRole('region');
    within(card).getByRole('switch').click();
    expect(onQuiet).toHaveBeenCalledWith(true);
  });
});
