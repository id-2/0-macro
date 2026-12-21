import { createRoot } from 'solid-js';
import { describe, expect, it } from 'vitest';
import { temporaryEnable } from '../components/plan-summary';
import type { Plan } from '../core/types';
import { createFakeExtensionsService } from '../tests/fake-source';
import { AGENT_GRAPH_ID } from '../tests/fixtures';
import { canConfirm, createChangeFlow } from './change-flow';

function setup(profileId: string | null = 'p-personal') {
  const service = createFakeExtensionsService();
  const flow = createRoot(() =>
    createChangeFlow(service.source, () => profileId ?? undefined)
  );
  return { service, flow };
}

describe('createChangeFlow', () => {
  it('reviews the service plan before anything changes', async () => {
    const { service, flow } = setup();
    await flow.start({ kind: 'install', packageId: AGENT_GRAPH_ID });
    const phase = flow.phase();
    expect(phase.t).toBe('review');
    expect(service.calls.apply).toHaveLength(0);
    expect(service.stateOf('p-personal', AGENT_GRAPH_ID)).toBeNull();
  });

  it('refuses to confirm a widening plan until consent is given', async () => {
    const { service, flow } = setup();
    await flow.start({ kind: 'install', packageId: AGENT_GRAPH_ID });
    expect(canConfirm(flow.phase())).toBe(false);
    await flow.confirm();
    expect(service.calls.consent).toHaveLength(0);
    expect(service.calls.apply).toHaveLength(0);

    flow.setConsent(true);
    await flow.confirm();
    expect(flow.phase().t).toBe('done');
    expect(service.calls.consent.map((c) => c.digest)).toEqual(
      service.calls.apply.map((c) => c.digest)
    );
  });

  it('turns a lost apply answer into unknown, and a status check settles it', async () => {
    const { service, flow } = setup();
    service.loseNextApplyAnswer();
    await flow.start({ kind: 'install', packageId: AGENT_GRAPH_ID });
    flow.setConsent(true);
    await flow.confirm();
    expect(flow.phase().t).toBe('unknown');
    await flow.checkStatus();
    expect(flow.phase().t).toBe('done');
    expect(service.calls.apply).toHaveLength(1);
  });

  it('reports a refused change as failed and leaves state alone', async () => {
    const { service, flow } = setup();
    await flow.start({ kind: 'rollback', packageId: AGENT_GRAPH_ID });
    await flow.confirm();
    const phase = flow.phase();
    expect(phase.t).toBe('done');
    if (phase.t === 'done') {
      expect(phase.outcome.application).toBe('refused');
      expect(phase.outcome.code).toBe('not_installed');
    }
    expect(service.stateOf('p-personal', AGENT_GRAPH_ID)).toBeNull();
  });

  it('drops an answer that arrives after close', async () => {
    const { flow } = setup();
    const pending = flow.start({ kind: 'install', packageId: AGENT_GRAPH_ID });
    flow.close();
    await pending;
    expect(flow.phase().t).toBe('closed');
  });

  it('does nothing without a profile', async () => {
    const { service, flow } = setup(null);
    await flow.start({ kind: 'install', packageId: AGENT_GRAPH_ID });
    expect(flow.phase().t).toBe('closed');
    expect(service.calls.apply).toHaveLength(0);
  });
});

describe('temporaryEnable', () => {
  const plan = (ttl?: number): Plan => ({
    planId: 'plan',
    profileId: 'p-personal',
    digest: 'd',
    changes: [{ kind: 'enable', packageId: AGENT_GRAPH_ID, ttl }],
    consent: 'not_required',
    expiresAt: '2026-12-16T10:10:00Z',
    effect: {
      newDependencies: [],
      permissionsAdded: [],
      permissionsRemoved: [],
      widens: false,
      agentsAffected: 0,
      restart: 'none',
      dataKept: false,
      blockedBy: [],
    },
  });

  it('states the minutes and the end of a plan with a time to live', () => {
    const now = new Date('2026-12-16T10:00:00Z');
    const temporary = temporaryEnable(plan(900), now);
    expect(temporary?.minutes).toBe(15);
    expect(temporary?.until).toBe(
      new Date('2026-12-16T10:15:00Z').toLocaleTimeString(undefined, {
        hour: '2-digit',
        minute: '2-digit',
      })
    );
  });

  it('states nothing for a plan without one', () => {
    expect(temporaryEnable(plan(), new Date())).toBeUndefined();
  });
});
