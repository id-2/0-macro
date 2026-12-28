# Email Scheduled Handler

This Lambda runs every minute and republishes eligible delivery/reconciliation
work from `email_scheduled_messages`. It also selects resolved or superseded
`email_deferred_message_deletions`, including rows with no remaining schedule.
Both use the existing scheduled message queue. The email domain worker reconciles
deferred deletion before claiming delivery; database claims prevent duplicate
submission. Failed queue writes remain eligible for the next scan. An
unconfirmed send with no recorded provider ids is republished for
`RECONCILIATION_WINDOW_SECONDS` (a day) after its submission, and not after.
The worker looks such a send up at the provider. Resend, which carries mail from
`@rox.one`, has no lookup by Message-ID, so the worker submits the same request
again under the same idempotency key while Resend still keeps the key.
