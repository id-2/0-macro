-- What the platform owner changed about each plan. A NULL column means the
-- built-in value still applies, so these rows change nothing until the owner
-- fills them in. The charged price stays in the payment provider: the price
-- columns only announce what it should become.

CREATE TABLE owner_plan_terms (
  tier TEXT PRIMARY KEY CHECK (tier IN ('free', 'premium', 'business', 'max')),
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  name TEXT NULL CHECK (char_length(name) BETWEEN 1 AND 40),
  description TEXT NULL CHECK (char_length(description) BETWEEN 1 AND 300),
  benefits TEXT[] NULL CHECK (cardinality(benefits) BETWEEN 1 AND 12),
  sale_closed BOOLEAN NOT NULL DEFAULT FALSE,
  monthly_price_cents BIGINT NULL CHECK (monthly_price_cents > 0),
  annual_price_per_month_cents BIGINT NULL CHECK (annual_price_per_month_cents > 0),
  max_active_routines INTEGER NULL CHECK (max_active_routines > 0),
  storage_quota_bytes BIGINT NULL CHECK (storage_quota_bytes > 0),
  updated_by_command_id UUID NULL,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  -- The free plan has no price and is never sold.
  CHECK (tier <> 'free' OR (NOT sale_closed AND monthly_price_cents IS NULL
                            AND annual_price_per_month_cents IS NULL))
);

INSERT INTO owner_plan_terms (tier)
VALUES ('free'), ('premium'), ('business'), ('max');
