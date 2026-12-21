CREATE TABLE IF NOT EXISTS channel_tabs (
  id UUID PRIMARY KEY,
  channel_id UUID NOT NULL,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  target_entity_id UUID,
  target_url TEXT,
  position INT NOT NULL DEFAULT 0,
  created_by UUID NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_channel_tabs_channel_position
  ON channel_tabs (channel_id, position);
