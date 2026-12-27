# News feed

## Feed: `/app/component/feed`

Posts by Rox's editors and by people in Rox. Requires authentication. The same
feed opens in three places that share one state per signed-in user: the page,
the side panel (`FeedDockPanel`) and the home widget (`FeedWidget`). The chosen
tab, the opened post, the saved filter and typed drafts carry over between them
(`features/feed/context/feed-context.tsx`).

- Tabs **All**, **Rox** and **Community** (`role="radio"`). All shows both. The
  choice is kept per user, with the list or card view and the categories.
- A post's title is a button (`aria-expanded`): it opens the whole text, the
  link, votes, reactions and comments in place. Opening a post counts one view
  per person, however often it is reopened.
- The line under a title names the source, its role (Rox team, Rox partner,
  outside publication, community member, organization), the category and the date.
- **Plus** and **Minus** are toggle buttons (`aria-pressed`) with separate
  counts. A refused action is taken back and says so in a toast.
- **Write** opens the composer. A post is public and signed with the profile
  name. When sending fails the text stays.
- Loading (skeleton), empty (a reason per tab and filter) and failed (**Try
  again**) are different states. A failed refresh keeps the posts already shown
  under a notice.

An empty database shows an empty feed: there are no sample posts in the app.
For test content, write a community post or use the owner panel on a local stack,
never a shared environment.

## Editing: owner panel, section **Новостная лента**

Only platform owners see it, and each command needs a passkey confirmation:
see the [owner panel runbook](../runbooks/rox-owner-admin.md#news-feed).
