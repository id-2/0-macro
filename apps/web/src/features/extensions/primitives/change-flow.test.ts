import { createRoot } from 'solid-js';
import { describe, expect, it } from 'vitest';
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
