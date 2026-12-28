import { describe, expect, it } from 'vitest';
import {
  homeDraft,
  pluginsDraft,
  skillsDraft,
  spacesDraft,
  themesDraft,
} from './defaults-model';

const at = <T>(value: T) => ({ revision: 3, changed_at: null, value });

describe('owner defaults drafts', () => {
  it('sends nothing while the set of ids stays the same', () => {
    const current = at({ hidden: ['calls', 'mail'] });
    expect(spacesDraft(current, ['mail', 'calls']).ok).toBe(false);
    expect(spacesDraft(current, ['mail'])).toEqual({
      ok: true,
      input: {
        action: 'save_spaces',
        expected_revision: 3,
        hidden: ['mail'],
      },
    });
    expect(spacesDraft(at({}), []).ok).toBe(false);
  });

  it('keeps a starting theme among the offered ones', () => {
    const current = at({ unavailable: ['Ember'] });
    expect(
      themesDraft(current, { light: '', dark: 'Ember', unavailable: ['Ember'] })
        .ok
    ).toBe(false);
    expect(
      themesDraft(current, { light: '', dark: 'Ember', unavailable: [] })
    ).toMatchObject({ input: { light: null, dark: 'Ember', unavailable: [] } });
  });

  it('moves a skill between states without losing the others', () => {
    const current = at({ off: ['a', 'b'], unavailable: ['c'] });
    expect(
      skillsDraft(current, { a: 'unavailable', c: 'on', d: 'off' })
    ).toMatchObject({ input: { off: ['b', 'd'], unavailable: ['a'] } });
    expect(skillsDraft(current, { a: 'off' }).ok).toBe(false);
  });

  it('tells the built-in Home from one without widgets', () => {
    expect(homeDraft(at({ widgets: null }), undefined).ok).toBe(false);
    expect(homeDraft(at({ widgets: null }), []).ok).toBe(true);
    expect(homeDraft(at({ widgets: [] }), undefined)).toMatchObject({
      input: { widgets: null },
    });
  });

  it('refuses more entries than the server takes', () => {
    const many = Array.from({ length: 201 }, (_, index) => `plugin-${index}`);
    expect(pluginsDraft(at({}), many).ok).toBe(false);
  });
});
