-- Exa reports the dollar cost of each call; the adapter records it in credits
-- of a tenth of a cent. Preserve any rate already configured by an administrator.
INSERT INTO ai_pricing (model, price_per_million_in, price_per_million_out, price_per_provider_credit)
VALUES ('exa', 0, 0, 0.001)
ON CONFLICT (model) DO NOTHING;
