-- Fail-closed rollback: requires all 'rox' calendar rows to be removed first.
SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

ALTER TABLE calendar_events DROP CONSTRAINT calendar_events_canonical_source_kind_check;
ALTER TABLE calendar_events ADD CONSTRAINT calendar_events_canonical_source_kind_check
    CHECK (canonical_source_kind IN ('google', 'outlook'));

ALTER TABLE calendar_event_sources DROP CONSTRAINT calendar_event_sources_source_kind_check;
ALTER TABLE calendar_event_sources ADD CONSTRAINT calendar_event_sources_source_kind_check
    CHECK (source_kind IN ('google', 'outlook'));

ALTER TABLE calendar_accounts DROP CONSTRAINT calendar_accounts_provider_check;
ALTER TABLE calendar_accounts ADD CONSTRAINT calendar_accounts_provider_check
    CHECK (provider IN ('google', 'outlook'));
