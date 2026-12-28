import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  hasPendingCards,
  sendCardToBoard,
  takePendingCards,
} from './pending-cards';

const CARD = { id: 'doc-1', name: 'Quote', fileType: 'md' };

describe('pending cards', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    takePendingCards('board-1');
    takePendingCards('board-2');
    vi.useRealTimers();
  });

  it('hands a card once, to its own board', () => {
    sendCardToBoard('board-1', CARD);
    expect(takePendingCards('board-2')).toEqual([]);
    expect(hasPendingCards('board-1')).toBe(true);
    expect(takePendingCards('board-1')).toEqual([CARD]);
    expect(takePendingCards('board-1')).toEqual([]);
  });

  it('sends one card to several boards as the same document', () => {
    for (const board of ['board-1', 'board-2']) sendCardToBoard(board, CARD);
    expect(takePendingCards('board-1')).toEqual(takePendingCards('board-2'));
  });

  it('forgets a card whose board never opened', () => {
    sendCardToBoard('board-1', CARD);
    vi.advanceTimersByTime(60_001);
    expect(hasPendingCards('board-1')).toBe(false);
    expect(takePendingCards('board-1')).toEqual([]);
  });
});
