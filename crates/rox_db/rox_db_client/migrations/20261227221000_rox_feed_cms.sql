-- Editorial management of the Rox feed: publication state, placement, sources,
-- categories, history, comment moderation and one counted view per person.
--
-- Additive: rows and writers from before this migration stay published and
-- visible in every feed. People write feed_items one post at a time and nothing
-- imports into it, so the backfill and the index builds hold their locks
-- briefly (about 1.5 s for 100,000 posts).

-- A blocked ALTER would queue every feed read behind it: give up instead.
SET LOCAL lock_timeout = '5s';

CREATE TABLE feed_sources (
  id UUID PRIMARY KEY,
  name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 120),
  -- What the source is to the reader: Rox's own editors, an outside
  -- publication Rox links to, or a partner.
  role TEXT NOT NULL CHECK (role IN ('rox', 'external', 'partner')),
  description TEXT NOT NULL DEFAULT '' CHECK (char_length(description) <= 500),
  url TEXT NULL,
  active BOOLEAN NOT NULL DEFAULT TRUE,
  revision INTEGER NOT NULL DEFAULT 1,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX feed_sources_name_key ON feed_sources (lower(name));

-- A NULL label means the client's own translation of a built-in category.
CREATE TABLE feed_categories (
  slug TEXT PRIMARY KEY CHECK (slug ~ '^[a-z0-9_]{1,48}$'),
  category_group TEXT NOT NULL
    CHECK (category_group IN ('topic', 'department', 'industry', 'everyday_life')),
  label_ru TEXT NULL CHECK (char_length(label_ru) BETWEEN 1 AND 80),
  label_en TEXT NULL CHECK (char_length(label_en) BETWEEN 1 AND 80),
  active BOOLEAN NOT NULL DEFAULT TRUE,
  position INTEGER NOT NULL DEFAULT 0,
  revision INTEGER NOT NULL DEFAULT 1,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO feed_categories (slug, category_group, position)
SELECT slug, category_group, position
FROM (VALUES
  ('topic', ARRAY['ai', 'product', 'design', 'startups', 'security', 'devtools',
                  'cloud', 'open_source', 'leadership', 'productivity']),
  ('department', ARRAY['engineering', 'design_dept', 'product_mgmt', 'marketing', 'sales',
                       'operations', 'finance', 'hr', 'legal', 'support']),
  ('industry', ARRAY['saas', 'fintech', 'healthcare', 'ecommerce', 'edtech', 'media',
                     'gaming', 'logistics', 'energy', 'hardware']),
  ('everyday_life', ARRAY['health', 'travel', 'food', 'books', 'culture', 'science',
                          'sports', 'personal_finance', 'home', 'technology'])
) AS groups(category_group, slugs)
CROSS JOIN LATERAL unnest(slugs) WITH ORDINALITY AS built_in(slug, position)
ON CONFLICT (slug) DO NOTHING;

ALTER TABLE feed_items
  ADD COLUMN status TEXT NOT NULL DEFAULT 'published'
    CHECK (status IN ('draft', 'published', 'unpublished', 'archived')),
  ADD COLUMN editorial_source_id UUID NULL REFERENCES feed_sources(id),
  -- Whether the post shows in the combined feed and in its own one (Rox or
  -- community).
  ADD COLUMN show_in_all BOOLEAN NOT NULL DEFAULT TRUE,
  ADD COLUMN show_in_own BOOLEAN NOT NULL DEFAULT TRUE,
  -- Higher ranks come first; equal ranks go by publication time.
  ADD COLUMN rank INTEGER NOT NULL DEFAULT 0 CHECK (rank BETWEEN 0 AND 1000),
  ADD COLUMN published_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  ADD COLUMN updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;

UPDATE feed_items SET published_at = created_at, updated_at = created_at;

CREATE INDEX idx_feed_items_all_page
  ON feed_items (rank DESC, published_at DESC, id DESC)
  WHERE status = 'published' AND show_in_all;
CREATE INDEX idx_feed_items_rox_page
  ON feed_items (rank DESC, published_at DESC, id DESC)
  WHERE status = 'published' AND show_in_own AND source_type = 'curated';
CREATE INDEX idx_feed_items_community_page
  ON feed_items (rank DESC, published_at DESC, id DESC)
  WHERE status = 'published' AND show_in_own AND source_type <> 'curated';
CREATE INDEX idx_feed_items_updated
  ON feed_items (updated_at DESC, id DESC);

-- Every change the owner made to a post. The snapshot holds the text of Rox's
-- own posts only: for a community post it holds state and placement.
CREATE TABLE feed_item_revisions (
  item_id UUID NOT NULL REFERENCES feed_items(id) ON DELETE CASCADE,
  revision INTEGER NOT NULL,
  action TEXT NOT NULL,
  snapshot JSONB NOT NULL,
  actor_account_id UUID NOT NULL,
  command_id UUID NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (item_id, revision)
);

-- One row per person and post, so reopening a post is not another view.
CREATE TABLE feed_views (
  item_id UUID NOT NULL REFERENCES feed_items(id) ON DELETE CASCADE,
  user_id UUID NOT NULL,
  viewed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (item_id, user_id)
);

ALTER TABLE feed_comments
  ADD COLUMN hidden_at TIMESTAMPTZ NULL;

CREATE INDEX idx_feed_comments_public_recent
  ON feed_comments (created_at DESC, id DESC)
  WHERE visibility = 'public';
