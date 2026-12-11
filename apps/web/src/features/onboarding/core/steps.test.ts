import { describe, expect, it } from 'vitest';
import { canBypassOnboarding, isMacroStaffEmail } from './staff';
import { ONBOARDING_STEPS, restoreOnboardingStep } from './steps';

describe('onboarding steps', () => {
  it('contains no removed features or paid-plan steps', () => {
    expect(ONBOARDING_STEPS).not.toContain('vision');
    expect(ONBOARDING_STEPS).not.toContain('plan');
  });

  it.each([
    ['email', 'handle'],
    ['connect-linear', 'tools'],
    ['building', 'team'],
    ['summary', 'team'],
    ['vision', 'security'],
    ['plan', 'team'],
    ['personal', 'personal'],
    ['team', 'team'],
  ])('migrates %s to %s', (saved, expected) => {
    expect(restoreOnboardingStep(saved)).toBe(expected);
  });

  it('never restores a removed step', () => {
    for (const saved of ONBOARDING_STEPS) {
      expect(restoreOnboardingStep(saved)).toBe(saved);
    }
    expect(restoreOnboardingStep('vision')).not.toBe('vision');
    expect(restoreOnboardingStep('plan')).not.toBe('plan');
  });

  it('moves a legacy plan past a skipped team step', () => {
    expect(
      restoreOnboardingStep('plan', undefined, { teamSkipped: true })
    ).toBe('routines');
    expect(
      restoreOnboardingStep('building', undefined, { teamSkipped: true })
    ).toBe('routines');
  });

  it.each([undefined, null, {}, 17, 'unknown'])(
    'starts safely for invalid saved steps',
    (saved) => {
      expect(restoreOnboardingStep(saved)).toBe('welcome');
    }
  );

  it('opens a valid step link when nothing is saved', () => {
    expect(restoreOnboardingStep(undefined, 'work')).toBe('work');
    expect(restoreOnboardingStep(undefined, 'security')).toBe('security');
  });

  it('migrates removed step links instead of restoring them', () => {
    expect(restoreOnboardingStep(undefined, 'plan')).toBe('team');
    expect(restoreOnboardingStep(undefined, 'vision')).toBe('security');
    expect(
      restoreOnboardingStep(undefined, 'plan', { teamSkipped: true })
    ).toBe('routines');
    for (const requested of ['building', 'nope', 'email'])
      expect(restoreOnboardingStep(undefined, requested)).toBe('welcome');
  });

  it('prefers saved progress over the step link', () => {
    expect(restoreOnboardingStep('team', 'security')).toBe('team');
    expect(restoreOnboardingStep('email', 'plan')).toBe('handle');
  });
});

const testMailbox = 'onboarding-test@';

describe('canBypassOnboarding', () => {
  it('shows Bypass for @macro.com accounts', () => {
    expect(canBypassOnboarding(`${testMailbox}macro.com`)).toBe(true);
    expect(canBypassOnboarding(`${testMailbox.toUpperCase()}Macro.com`)).toBe(
      true
    );
    expect(canBypassOnboarding(`  ${testMailbox}macro.com  `)).toBe(true);
  });

  it('hides Bypass from everyone else', () => {
    expect(canBypassOnboarding('test-user@example.com')).toBe(false);
    expect(canBypassOnboarding(`${testMailbox}notmacro.com`)).toBe(false);
    expect(canBypassOnboarding(undefined)).toBe(false);
    expect(canBypassOnboarding('not-an-email')).toBe(false);
  });
});

describe('isMacroStaffEmail', () => {
  it('matches only the macro.com domain', () => {
    expect(isMacroStaffEmail(`${testMailbox}macro.com`)).toBe(true);
    expect(isMacroStaffEmail(`${testMailbox}MACRO.com`)).toBe(true);
    expect(isMacroStaffEmail(`${testMailbox}sub.macro.com`)).toBe(false);
    expect(isMacroStaffEmail('test-user@example.com')).toBe(false);
  });
});
