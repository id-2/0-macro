import { describe, expect, it } from 'vitest';
import { composerLift } from './composer-lift';

const stack = { top: 760, bottom: 880, left: 1040, right: 1420 };

describe('composerLift', () => {
  it('raises the notices clear of a composer under them', () => {
    const composer = { top: 757, bottom: 883, left: 373, right: 1141 };
    const lift = composerLift(stack, [composer]);
    expect(stack.bottom - lift).toBeLessThan(composer.top);
  });

  it('leaves the notices in their corner beside or below a composer', () => {
    expect(
      composerLift(stack, [{ top: 757, bottom: 883, left: 100, right: 1000 }])
    ).toBe(0);
    expect(
      composerLift(stack, [{ top: 300, bottom: 420, left: 373, right: 1141 }])
    ).toBe(0);
  });

  it('clears a menu open over the composer, whatever order they come in', () => {
    const composer = { top: 757, bottom: 883, left: 373, right: 1141 };
    const menu = { top: 500, bottom: 750, left: 900, right: 1200 };
    for (const holders of [
      [composer, menu],
      [menu, composer],
    ])
      expect(stack.bottom - composerLift(stack, holders)).toBeLessThan(
        menu.top
      );
  });

  it('stays in the corner when there is no room above the composer', () => {
    expect(
      composerLift(stack, [{ top: 90, bottom: 883, left: 373, right: 1141 }])
    ).toBe(0);
  });
});
