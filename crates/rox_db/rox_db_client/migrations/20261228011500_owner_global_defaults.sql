-- What the platform owner set for everyone, one row per area. An empty value
-- means nothing is set and the built-in behaviour applies, so these rows
-- change nothing until the owner fills them in. The Home layout itself lives in
-- `home_layout`; its row here only carries the revision.
--
--   spaces  {"hidden": [navigation id]}
--   plugins {"unavailable": [package id]}
--   themes  {"light": id, "dark": id, "unavailable": [id]}
--   models  {"chat": model or release channel}
--   skills  {"off": [skill id], "unavailable": [skill id]}

CREATE TABLE owner_global_defaults (
  area TEXT PRIMARY KEY
    CHECK (area IN ('spaces', 'plugins', 'themes', 'models', 'skills', 'home')),
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  value JSONB NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(value) = 'object'),
  updated_by_command_id UUID NULL,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO owner_global_defaults (area)
VALUES ('spaces'), ('plugins'), ('themes'), ('models'), ('skills'), ('home');
