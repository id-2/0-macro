SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

ALTER TABLE email_import_jobs VALIDATE CONSTRAINT email_import_jobs_state_check;
