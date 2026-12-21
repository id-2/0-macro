-- Safe mode: one row per user switches off every package for that user until a person removes the row.
-- Package flags stay as they are, so leaving safe mode brings back the same packages.
CREATE TABLE extension_safe_mode (
    user_id     TEXT        PRIMARY KEY,
    reason      TEXT        NOT NULL CHECK (reason IN ('manual', 'launch', 'crash_loop', 'agent')),
    device_id   TEXT        NULL CHECK (device_id IS NULL OR char_length(device_id) <= 128),
    suspects    TEXT[]      NOT NULL DEFAULT '{}',
    entered_by  TEXT        NOT NULL CHECK (entered_by IN ('person', 'program')),
    entered_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
