//! A sponsored paid send's hold, from its reservation to its answer.
//!
//! The hold is given back only when the provider did no work: the caller hung
//! up before the request went out, the connection was never made, or a rate
//! limit turned the request away. Otherwise, once the request may have gone
//! out its outcome is unknown, so the hold stays until its usage settles it or
//! it expires into spend.

use std::sync::Arc;

use scheduled_action_core::sponsorship::{
    ScheduledSponsorshipGate, SponsorshipGrant, SponsorshipHoldRequest,
};
use tokio_util::task::{TaskTracker, task_tracker::TaskTrackerToken};
use tracing::{Instrument, Span};

/// How a paid call's cost was left, as `billing.settlement` on its span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Settlement {
    /// Its usage went to the recorder, which settles any hold it had.
    UsageRecorded,
    /// It reported no usage and had no hold.
    NoUsage,
    /// It never reached the provider, or was rate limited there, and its hold
    /// was given back.
    Released,
    /// Its outcome is unknown: the hold stays until it settles or expires.
    HoldKept,
}

impl Settlement {
    pub(super) fn record_on(self, span: &Span) {
        let settlement = match self {
            Self::UsageRecorded => "usage_recorded",
            Self::NoUsage => "no_usage",
            Self::Released => "released",
            Self::HoldKept => "hold_kept",
        };
        span.record("billing.settlement", settlement);
    }
}

/// How far a held send got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    /// Nothing went to the provider yet.
    Unsent,
    /// The request may have gone out.
    Sending,
    /// Someone else settles it from here.
    HandedOn,
}

/// A reserved hold for one paid send. Dropped before [`Self::sending`], as
/// when the caller hangs up, it gives the hold back.
pub(super) struct HeldSend {
    gate: Arc<dyn ScheduledSponsorshipGate>,
    hold_id: uuid::Uuid,
    invocation_id: uuid::Uuid,
    /// Where a release runs; shutdown waits for it.
    tasks: TaskTracker,
    /// Keeps shutdown waiting from here to that release, which may start only
    /// as the abandoned reservation's task ends.
    _pending: TaskTrackerToken,
    /// The paid call's span.
    span: Span,
    progress: Progress,
}

impl HeldSend {
    /// Reserve `request`'s bound under `grant`; `None` when the schedule needs
    /// no sponsorship. The reservation runs on its own task, so a caller that
    /// hangs up while it commits still has the hold given back.
    pub(super) async fn reserve(
        gate: Arc<dyn ScheduledSponsorshipGate>,
        grant: SponsorshipGrant,
        request: SponsorshipHoldRequest,
        tasks: TaskTracker,
        span: Span,
    ) -> anyhow::Result<Option<Self>> {
        span.record(
            "sponsorship.action_id",
            tracing::field::display(request.action_id),
        );
        span.record(
            "sponsorship.invocation_id",
            tracing::field::display(request.invocation_id),
        );
        span.record("sponsorship.hold_micro_usd", request.amount_micro_usd);
        let phase = tracing::info_span!(parent: &span, "sponsorship.reserve_hold");
        let reservation = {
            let tasks = tasks.clone();
            async move {
                let hold = gate.reserve_paid_send(&grant, request).await?;
                Ok(hold.map(|hold| {
                    span.record("sponsorship.hold_id", tracing::field::display(hold.id));
                    Self {
                        gate,
                        hold_id: hold.id,
                        invocation_id: hold.invocation_id,
                        _pending: tasks.token(),
                        tasks,
                        span,
                        progress: Progress::Unsent,
                    }
                }))
            }
        };
        tasks.spawn(reservation.instrument(phase)).await?
    }

    /// The request goes out now: from here its outcome is unknown.
    pub(super) fn sending(&mut self) {
        self.progress = Progress::Sending;
    }

    /// The request never went out, or was turned away before any work: give
    /// the hold back.
    pub(super) async fn unspent(mut self) {
        self.progress = Progress::HandedOn;
        // On its own task, so a caller that hangs up now can't stop it.
        let _ = self.release().await.inspect_err(
            |error| tracing::warn!(error = ?error, "a sponsorship hold's release did not finish"),
        );
    }

    /// The provider answered: the hold the answer's usage settles.
    pub(super) fn answered(mut self) -> uuid::Uuid {
        self.progress = Progress::HandedOn;
        self.hold_id
    }

    fn release(&self) -> tokio::task::JoinHandle<()> {
        let gate = Arc::clone(&self.gate);
        let (hold_id, invocation_id) = (self.hold_id, self.invocation_id);
        let span = self.span.clone();
        let phase = tracing::info_span!(parent: &span, "sponsorship.release_hold");
        self.tasks.spawn(
            async move {
                let settlement = match gate.release_paid_send(hold_id, invocation_id).await {
                    Ok(()) => Settlement::Released,
                    Err(error) => {
                        tracing::warn!(
                            error = ?error,
                            "could not release the sponsorship hold of an unspent request"
                        );
                        Settlement::HoldKept
                    }
                };
                settlement.record_on(&span);
            }
            .instrument(phase),
        )
    }
}

impl Drop for HeldSend {
    fn drop(&mut self) {
        match self.progress {
            Progress::Unsent => drop(self.release()),
            Progress::Sending => Settlement::HoldKept.record_on(&self.span),
            Progress::HandedOn => {}
        }
    }
}
