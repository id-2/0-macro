import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { FeedView } from './FeedView';
import { FEED_CATEGORY_GROUPS } from './feed-categories';
import {
  applyVoteToItem,
  createFeedPost,
  DEFAULT_FEED_STATE,
  type FeedComment,
  sanitizeCommentForViewer,
} from './use-feed-store';

beforeEach(() => {
  localStorage.clear();
});

afterEach(cleanup);

describe('Rox Feed', () => {
  it('exposes the 4 required category groups', () => {
    expect(FEED_CATEGORY_GROUPS.map((g) => g.title)).toEqual([
      'Topic',
      'Department',
      'Industry',
      'Everyday life',
    ]);
    for (const group of FEED_CATEGORY_GROUPS) {
      expect(group.categories.length).toBeGreaterThan(0);
    }
  });

  it('toggles between RSS and Cards view modes in FeedView', () => {
    render(() => <FeedView />);
    expect(screen.getByTestId('feed-rss-list')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Карточки' }));
    expect(screen.getByTestId('feed-card-stream')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'RSS' }));
    expect(screen.getByTestId('feed-rss-list')).toBeTruthy();
  });

  it('applies Reddit-style voting math without double counting', () => {
    const initial = DEFAULT_FEED_STATE;
    const item = initial.items[0];
    const baseUp = item.upvotes;
    const baseDown = item.downvotes;

    const upvoted = applyVoteToItem(initial, item.id, 1);
    expect(upvoted.items[0].upvotes).toBe(baseUp + 1);
    expect(upvoted.votesByItem[item.id]).toBe(1);

    // Toggle upvote off
    const toggledOff = applyVoteToItem(upvoted, item.id, 1);
    expect(toggledOff.items[0].upvotes).toBe(baseUp);
    expect(toggledOff.votesByItem[item.id]).toBeUndefined();

    // Upvote then switch to downvote
    const switched = applyVoteToItem(upvoted, item.id, -1);
    expect(switched.items[0].upvotes).toBe(baseUp);
    expect(switched.items[0].downvotes).toBe(baseDown + 1);
    expect(switched.votesByItem[item.id]).toBe(-1);
  });

  it('enforces strict privacy filtering for private_named and private_anon comments', () => {
    const privateNamed: FeedComment = {
      id: 'cn',
      itemId: 'post-1',
      authorId: 'alice',
      authorName: 'Alice',
      body: 'Named private note',
      visibility: 'private_named',
      createdAt: '2026-12-21T09:00:00Z',
    };
    const privateAnon: FeedComment = {
      id: 'ca',
      itemId: 'post-1',
      authorId: 'alice',
      authorName: 'Alice',
      body: 'Anonymous feedback',
      visibility: 'private_anon',
      createdAt: '2026-12-21T09:01:00Z',
    };

    // Stranger sees neither
    expect(
      sanitizeCommentForViewer(privateNamed, 'stranger', false)
    ).toBeNull();
    expect(sanitizeCommentForViewer(privateAnon, 'stranger', false)).toBeNull();

    // Org admin sees private_named with author identity
    const adminNamed = sanitizeCommentForViewer(privateNamed, 'admin', true);
    expect(adminNamed?.authorId).toBe('alice');
    expect(adminNamed?.authorName).toBe('Alice');

    // Org admin sees private_anon body WITHOUT identity
    const adminAnon = sanitizeCommentForViewer(privateAnon, 'admin', true);
    expect(adminAnon?.body).toBe('Anonymous feedback');
    expect(adminAnon?.authorId).toBeNull();
    expect(adminAnon?.authorName).toBeNull();
  });

  it('creates an organization post at the top of the community feed', () => {
    const next = createFeedPost(DEFAULT_FEED_STATE, {
      sourceType: 'org',
      sourceName: 'Acme Product Org',
      categoryGroup: 'department',
      categorySlug: 'engineering',
      title: 'Zero-downtime deploy complete',
      summary: 'All regional clusters are healthy.',
      authorId: 'org-acme',
      authorName: 'Acme Admin',
    });

    expect(next.items.length).toBe(DEFAULT_FEED_STATE.items.length + 1);
    expect(next.items[0].sourceType).toBe('org');
    expect(next.items[0].title).toBe('Zero-downtime deploy complete');
    expect(next.votesByItem[next.items[0].id]).toBe(1);
  });
});
