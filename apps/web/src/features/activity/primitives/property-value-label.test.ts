import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { createRoot } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { ActivityContext } from '../context/activity-context';
import type { ActivityAction } from '../core/event';
import { createMockActivityContext } from '../tests/mock-context';
import { createPropertyValueLabel } from './property-value-label';

const references = (...ids: Array<[type: string, id: string]>) => ({
  type: 'EntityReference',
  value: ids.map(([entity_type, entity_id]) => ({ entity_type, entity_id })),
});

const change = (to: unknown, from: unknown = null): ActivityAction => ({
  kind: 'property-changed',
  property: 'assignees',
  from,
  to,
});

function labelOf(to: unknown, overrides: Partial<ActivityContext> = {}) {
  return createRoot((dispose) => {
    const label = createPropertyValueLabel(
      createMockActivityContext(overrides),
      () => change(to)
    )(to);
    dispose();
    return label;
  });
}

beforeEach(() => setInterfaceLanguage('en'));
afterEach(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

describe('createPropertyValueLabel', () => {
  it('names the people and items a change points at', () => {
    expect(labelOf(references(['USER', 'sam'], ['DOCUMENT', 'plan']))).toBe(
      'Entity sam, Entity plan'
    );
  });

  it('counts the references beyond the first two', () => {
    const many = references(
      ['USER', 'a'],
      ['USER', 'b'],
      ['USER', 'c'],
      ['USER', 'd']
    );
    expect(labelOf(many)).toBe('Entity a, Entity b and 2 more');
  });

  it('says the kind of an item that is loading or cannot be read', () => {
    const unreadable = (isLoading: boolean): Partial<ActivityContext> => ({
      entityDisplay: () => ({
        name: () => 'Private plan',
        icon: () => null,
        isLoading: () => isLoading,
        isAvailable: () => false,
        blockOrFileType: () => 'md',
        linkParams: () => undefined,
      }),
    });
    const document = references(['DOCUMENT', 'plan']);
    expect(labelOf(document, unreadable(false))).toBe('document');
    expect(labelOf(document, unreadable(true))).toBe('document');
  });

  it('leaves values that are not references to the caller', () => {
    expect(labelOf({ type: 'String', value: 'hello' })).toBeUndefined();
    expect(labelOf(references())).toBeUndefined();
  });

  it('keeps the generic word for a kind the app cannot name', () => {
    expect(labelOf(references(['GALAXY', 'x']))).toBe('an item');
  });
});
