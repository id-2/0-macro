import { createRoot } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  createFakeOnboarding,
  type FakeOnboardingWorld,
} from '../tests/fake-onboarding-context';
import { createFlowFinish } from './flow-finish';
import {
  readSavedNext,
  readSavedStep,
  saveNext,
  saveStep,
} from './flow-storage';

const VIEWER = 'macro|ada@acme.com';

let dispose: (() => void) | undefined;
afterEach(() => dispose?.());
beforeEach(() => {
  sessionStorage.clear();
  localStorage.clear();
});

function setup(world: Partial<FakeOnboardingWorld> = {}, next?: string) {
  const fake = createFakeOnboarding(world);
  const navigate = vi.fn();
  const finish = createRoot((cleanup) => {
    dispose = cleanup;
    return createFlowFinish(fake.context, {
      next: () => next,
      onNavigate: navigate,
    });
  });
  return { fake, finish, navigate };
}

describe('leaving onboarding', () => {
  it('finishes on Free and enters the app', async () => {
    saveNext('/channel/example');
    saveStep(VIEWER, 'team');
    const { fake, finish, navigate } = setup();
    await finish.finishFree();
    expect(navigate).toHaveBeenCalledWith('/channel/example');
    expect(readSavedNext()).toBeUndefined();
    expect(readSavedStep(VIEWER)).toBeUndefined();
    expect(finish.finishing()).toBe(true);
    expect(fake.events().at(-1)).toEqual({
      event: 'onboarding_v4_completed',
      data: expect.objectContaining({
        plan: 'free',
        plan_skipped: false,
      }),
    });
  });

  it('completes free onboarding once, even if finishing is requested twice', async () => {
    const { fake, finish } = setup();
    await Promise.all([finish.finishFree(), finish.finishFree()]);
    expect(
      fake.calls().filter((call) => call === 'completeOnboarding')
    ).toHaveLength(1);
  });

  it('prefers the live ?next over the saved one, and remembers it for OAuth returns', async () => {
    saveNext('/md/older');
    const { finish, navigate } = setup({}, '/channel/live');
    expect(readSavedNext()).toBe('/channel/live');
    await finish.finishFree();
    expect(navigate).toHaveBeenCalledWith('/channel/live');
  });

  it('lands on Home without a deep link', async () => {
    const { finish, navigate } = setup({}, '/home');
    await finish.finishFree(true);
    expect(navigate).toHaveBeenCalledWith('/home');
  });

  it('stays on setup with saved progress and a Russian message when completion fails', async () => {
    saveStep(VIEWER, 'team');
    const { fake, finish, navigate } = setup({
      failures: { completion: 'offline' },
    });
    await finish.finishFree();
    expect(navigate).not.toHaveBeenCalled();
    expect(readSavedStep(VIEWER)).toBe('team');
    expect(fake.notifications()).toEqual([
      'Не удалось завершить настройку — попробуйте ещё раз',
    ]);
    expect(finish.finishing()).toBe(false);
  });

  it('lets staff bypass from any step, recorded as skipped and landing in the app', async () => {
    saveStep(VIEWER, 'tools');
    const { fake, finish, navigate } = setup();
    await finish.bypass('tools');
    expect(fake.calls()).toContain('completeOnboarding:skipped');
    expect(fake.events()).toEqual([
      { event: 'onboarding_v4_bypassed', data: { step: 'tools' } },
    ]);
    expect(navigate).toHaveBeenCalledWith('/home');
    expect(readSavedStep(VIEWER)).toBeUndefined();
  });

  it('keeps the deep link when bypassing', async () => {
    const { finish, navigate } = setup({}, '/channel/launch');
    await finish.bypass('welcome');
    expect(navigate).toHaveBeenCalledWith('/channel/launch');
  });
});
