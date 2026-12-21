-- Rox Feed schema: Curated + Community news feed with Reddit voting,
-- reactions, bookmarks, subscriptions, and 3-mode privacy comments.

CREATE TABLE IF NOT EXISTS feed_items (
  id UUID PRIMARY KEY,
  source_type TEXT NOT NULL CHECK (source_type IN ('curated', 'org', 'user')),
  source_id UUID NULL,
  source_name TEXT NOT NULL,
  domain TEXT NOT NULL,
  category_group TEXT NOT NULL,
  category_slug TEXT NOT NULL,
  title TEXT NOT NULL,
  summary TEXT NOT NULL,
  url TEXT NULL,
  media_url TEXT NULL,
  author_id UUID NULL,
  author_name TEXT NOT NULL,
  upvotes BIGINT NOT NULL DEFAULT 0,
  downvotes BIGINT NOT NULL DEFAULT 0,
  views_count BIGINT NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_feed_items_source_created
  ON feed_items (source_type, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_feed_items_category_created
  ON feed_items (category_group, category_slug, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_feed_items_source_id
  ON feed_items (source_id)
  WHERE source_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS feed_votes (
  item_id UUID NOT NULL REFERENCES feed_items(id) ON DELETE CASCADE,
  user_id UUID NOT NULL,
  direction SMALLINT NOT NULL CHECK (direction IN (-1, 1)),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (item_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_feed_votes_user ON feed_votes (user_id);

CREATE TABLE IF NOT EXISTS feed_reactions (
  item_id UUID NOT NULL REFERENCES feed_items(id) ON DELETE CASCADE,
  user_id UUID NOT NULL,
  emoji TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (item_id, user_id, emoji)
);

CREATE INDEX IF NOT EXISTS idx_feed_reactions_item ON feed_reactions (item_id);

CREATE TABLE IF NOT EXISTS feed_bookmarks (
  item_id UUID NOT NULL REFERENCES feed_items(id) ON DELETE CASCADE,
  user_id UUID NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (item_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_feed_bookmarks_user_created
  ON feed_bookmarks (user_id, created_at DESC);

CREATE TABLE IF NOT EXISTS feed_comments (
  id UUID PRIMARY KEY,
  item_id UUID NOT NULL REFERENCES feed_items(id) ON DELETE CASCADE,
  author_id UUID NOT NULL,
  author_name TEXT NOT NULL,
  body TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('public', 'private_named', 'private_anon')),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_feed_comments_item_created
  ON feed_comments (item_id, created_at ASC);
CREATE INDEX IF NOT EXISTS idx_feed_comments_author
  ON feed_comments (author_id);

CREATE TABLE IF NOT EXISTS feed_subscriptions (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('category', 'org', 'user')),
  target_key TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (user_id, kind, target_key)
);

CREATE INDEX IF NOT EXISTS idx_feed_subscriptions_user
  ON feed_subscriptions (user_id, kind);
