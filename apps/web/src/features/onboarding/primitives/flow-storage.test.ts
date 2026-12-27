import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
<<<<<<< HEAD
import { restoreOnboardingStep } from '../core/steps';
import { clearFlowProgress, readSavedStep, saveStep } from './flow-storage';
||||||| 969dd62ca1
import { clearFlowProgress, readSavedStep, saveStep } from './flow-storage';
=======
import {
  clearFlowProgress,
  readSavedStep,
  readSignupDraft,
  recordEmailCodeSignup,
  saveSignupDraft,
  saveStep,
} from './flow-storage';
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

const VIEWER = 'macro|ada@acme.com';
const realLocalStorage = window.localStorage;

function blockLocalStorage() {
  Object.defineProperty(window, 'localStorage', {
    configurable: true,
    get() {
      throw new DOMException('Blocked', 'SecurityError');
    },
  });
}

beforeEach(() => {
  sessionStorage.clear();
  localStorage.clear();
});
afterEach(() => {
  Object.defineProperty(window, 'localStorage', {
    configurable: true,
    value: realLocalStorage,
  });
  vi.restoreAllMocks();
});

describe('onboarding step storage', () => {
  it('keeps progress in the tab when localStorage access is blocked', () => {
    blockLocalStorage();
    saveStep(VIEWER, 'team');
    expect(readSavedStep(VIEWER)).toBe('team');
    clearFlowProgress();
    expect(readSavedStep(VIEWER)).toBeUndefined();
  });

  it('keeps the tab copy when a localStorage write fails', () => {
    const setItem = Storage.prototype.setItem;
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(function (
      this: Storage,
      key: string,
      value: string
    ) {
      if (this === realLocalStorage) throw new DOMException('Full');
      setItem.call(this, key, value);
    });
    saveStep(VIEWER, 'routines');
    expect(sessionStorage.getItem('onboarding-flow-step')).toContain(
      'routines'
    );
    expect(readSavedStep(VIEWER)).toBe('routines');
    expect(restoreOnboardingStep(readSavedStep(VIEWER))).toBe('routines');
  });

  it('restores a legacy plan save at the team step', () => {
    localStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: VIEWER, step: 'plan' })
    );
    expect(restoreOnboardingStep(readSavedStep(VIEWER))).toBe('team');
  });

  it('records email-code signup for /signup with work resume and accent preserved', () => {
    const prior = {
      step: 'work',
      accent: '#65d8ac',
      authenticating: false,
    } as const;
    saveSignupDraft(prior);
    const rollback = recordEmailCodeSignup({ resumeAtWork: true });
    expect(readSignupDraft()).toEqual({
      step: 'work',
      accent: '#65d8ac',
      authenticating: true,
      provider: 'email_code',
    });
    rollback();
    expect(readSignupDraft()).toEqual(prior);
  });

  it('starts at welcome for direct /signup?email links with no prior draft and clears on rollback', () => {
    const rollback = recordEmailCodeSignup({ resumeAtWork: true });
    expect(readSignupDraft()).toEqual({
      step: 'welcome',
      authenticating: false,
      provider: 'email_code',
    });
    rollback();
    expect(readSignupDraft()).toBeUndefined();
  });

  it('records email-code sign-in for /login without skipping welcome slides', () => {
    const rollback = recordEmailCodeSignup({ resumeAtWork: false });
    expect(readSignupDraft()).toEqual({
      step: 'welcome',
      authenticating: false,
      provider: 'email_code',
    });
    rollback();
    expect(readSignupDraft()).toBeUndefined();
  });
});
