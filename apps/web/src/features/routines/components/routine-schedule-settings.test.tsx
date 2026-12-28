import { setInterfaceLanguage } from '@app/lib/i18n';
import type { SponsorshipView } from '@service-scheduled-action/sponsorship';
import { fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { RoutineSponsorshipConsent } from './routine-schedule-settings';

// The default language is Russian; these tests read the English text.
beforeAll(() => setInterfaceLanguage('en'));

function baseView(overrides: Partial<SponsorshipView> = {}): SponsorshipView {
  return {
    jobId: '01900000-0000-7000-8000-000000000100',
    jobName: 'Daily Inbox Triage',
    configurationRevision: 2,
    requiresPaidSponsorship: true,
    enabled: false,
    status: 'paused',
    termsVersion: 1,
    scopeDigest: 'scope-abc',
    termsDigest: 'terms-def',
    confirmedTermsDigest: 'terms-old',
    payerUserId: 'macro|owner@rox.one',
    payerAccountId: '01900000-0000-7000-8000-000000000001',
    membershipGeneration: 4,
    confirmedMembershipGeneration: 3,
    teamId: '01900000-0000-7000-8000-000000000002',
    actions: [
      { kind: 'model', title: 'Summarize emails', target: 'gpt-5', paid: true },
      { kind: 'code', title: 'Format note', paid: false },
    ],
    triggerConditions: {
      kind: 'events',
      description: 'On events: email.message_received',
      hasConditions: true,
    },
    term: {
      startsAt: '2026-12-15T10:00:00Z',
    },
    ceilingMicroUsd: 5_000_000,
    pauseReason: 'scope_changed',
    pauseReasonMessage:
      "Paid runs were paused because the schedule's actions or trigger conditions changed.",
    ...overrides,
  };
}

describe('RoutineSponsorshipConsent', () => {
  it('renders job, actions, trigger conditions, term, ceiling, and pause reason and confirms new consent', () => {
    const onConfirm = vi.fn();
    const onRevoke = vi.fn();
    render(() => (
      <RoutineSponsorshipConsent
        view={baseView()}
        pending={false}
        onConfirm={onConfirm}
        onRevoke={onRevoke}
      />
    ));

    expect(screen.getByText('Daily Inbox Triage')).toBeTruthy();
    expect(screen.getByText('Summarize emails')).toBeTruthy();
    expect(screen.getByText(/On events: email\.message_received/)).toBeTruthy();
    expect(
      screen.getByText(/actions or trigger conditions changed/i)
    ).toBeTruthy();

    const ceilingInput = screen.getByLabelText(/Spending ceiling/i);
    fireEvent.input(ceilingInput, { target: { value: '12.50' } });

    fireEvent.click(
      screen.getByRole('button', { name: /Re-confirm sponsorship/i })
    );
    expect(onConfirm).toHaveBeenCalledWith({
      ceilingMicroUsd: 12_500_000,
      endsAt: undefined,
      scopeDigest: 'scope-abc',
    });
    expect(onRevoke).not.toHaveBeenCalled();
  });

  it('keeps the typed ceiling when the routine changed and confirms the terms now shown', () => {
    const onConfirm = vi.fn();
    const [view, setView] = createSignal(baseView());
    render(() => (
      <RoutineSponsorshipConsent
        view={view()}
        pending={false}
        onConfirm={onConfirm}
        onRevoke={vi.fn()}
      />
    ));
    fireEvent.input(screen.getByLabelText(/Spending ceiling/i), {
      target: { value: '12.50' },
    });

    setView({ ...baseView(), scopeDigest: 'scope-changed' });
    fireEvent.click(
      screen.getByRole('button', { name: /Re-confirm sponsorship/i })
    );
    expect(onConfirm).toHaveBeenCalledWith({
      ceilingMicroUsd: 12_500_000,
      endsAt: undefined,
      scopeDigest: 'scope-changed',
    });
  });

  it('allows the owner to revoke confirmed consent', () => {
    const onConfirm = vi.fn();
    const onRevoke = vi.fn();
    render(() => (
      <RoutineSponsorshipConsent
        view={baseView({
          status: 'confirmed',
          enabled: true,
          pauseReason: undefined,
          pauseReasonMessage: undefined,
          confirmedAt: '2026-12-15T10:00:00Z',
        })}
        pending={false}
        onConfirm={onConfirm}
        onRevoke={onRevoke}
      />
    ));

    fireEvent.click(screen.getByRole('button', { name: /Revoke consent/i }));
    expect(onRevoke).toHaveBeenCalledWith({});
  });
});
