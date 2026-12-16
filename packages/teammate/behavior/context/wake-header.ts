/**
 * The header that names the wake a request belongs to: the wake id, the same
 * on every request of the wake, whatever its provider. The harness stamps a
 * model call on that wake by its own clock, and reads it off a work-log row.
 */
export const wakeHeader = 'x-macro-agent-session-id';

/**
 * The header that binds a model call to the sponsored scheduled run that
 * woke the agent: a short-lived signed token (`agent_wake::SPONSORSHIP_BINDING_HEADER`
 * in Rust), so the brain gateway charges the schedule's payer. Sent only on
 * that wake's own model requests, kept in memory for the wake alone, and
 * never logged, written to a session or put on a span.
 */
export const SPONSORSHIP_BINDING_HEADER = 'x-macro-sponsorship-binding';
