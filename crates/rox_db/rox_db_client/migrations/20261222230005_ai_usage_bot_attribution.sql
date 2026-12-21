-- The user-owned bot the call was made for, in conversation or in background
-- work (feature 'bot_background'). No foreign key: a bot's spend stays in its
-- owner's totals after the bot is deleted. Nullable without a default, so
-- adding it rewrites nothing and deployed writers, which omit it, keep
-- working. Old rows stay NULL.
SET LOCAL lock_timeout = '5s';
ALTER TABLE ai_usage ADD COLUMN bot_id UUID;
