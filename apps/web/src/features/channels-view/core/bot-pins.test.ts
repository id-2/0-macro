import { describe, expect, it } from 'vitest';
import { orderBotPins, unlistedBotPins } from './bot-pins';

const bots = [{ id: 'default' }, { id: 'old' }];
const chats = new Map([
  ['default', 'dm'],
  ['old', 'second'],
]);
const chatId = (id: string) => chats.get(id);
const known = new Set(chats.values());
const ordinary = ['a', 'b', 'c', 'd', 'e', 'f'].map((id) => ({ id }));

describe('personal conversations in Chat pins', () => {
  it('keeps the default on the first screen without reordering the other favorites', () => {
    const pins = [...ordinary, { id: 'second' }, { id: 'dm' }];
    const sorted = orderBotPins(pins, known);
    expect(sorted.map((c) => c.id)).toEqual([
      'dm',
      'a',
      'b',
      'c',
      'd',
      'e',
      'f',
      'second',
    ]);
    const grid = new Set(sorted.slice(0, 6).map((c) => c.id));
    expect(unlistedBotPins(bots, chatId, grid)).toEqual([bots[1]]);
    expect(pins[0]?.id).toBe('a');
  });
  it('does not reinstate a removed pin, or hide a shortcut before the directory catches up', () => {
    expect(orderBotPins(ordinary, known)).toEqual(ordinary);
    expect(unlistedBotPins(bots, () => undefined, known)).toEqual(bots);
    expect(unlistedBotPins(bots, chatId, known)).toEqual([]);
  });
  it('uses an existing personal conversation without depending on its name or adding a duplicate', () => {
    const pins = [...ordinary, { id: 'second' }, { id: 'second' }];
    expect(orderBotPins(pins, known)).toEqual([{ id: 'second' }, ...ordinary]);
    expect(unlistedBotPins(bots, chatId)).toEqual(bots);
  });
});
