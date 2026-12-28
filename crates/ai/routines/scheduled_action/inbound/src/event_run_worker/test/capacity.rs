//! Measures the event worker's queue latency and time to drain at controlled
//! levels, with stand-in runs that call no model. How to run it and what the
//! numbers mean: `docs/development/agent-capacity.md`.

use std::time::Instant;

use tokio::sync::watch;

use super::*;

/// How long a stand-in run takes.
const RUN: Duration = Duration::from_millis(200);
/// How many runs are due at once.
const DUE: usize = 8;

#[derive(Clone)]
struct Measured {
    runs: Service,
    /// Whether runs last until the worker is told to stop.
    until_stopped: bool,
    due_at: Instant,
    waited: Arc<Mutex<Vec<Duration>>>,
    /// How many runs have started, and how many have finished.
    started: watch::Sender<usize>,
    finished: watch::Sender<usize>,
}

impl Measured {
    fn new(due: usize, until_stopped: bool) -> Self {
        Self {
            runs: service(due, false),
            until_stopped,
            due_at: Instant::now(),
            waited: Arc::default(),
            started: watch::Sender::new(0),
            finished: watch::Sender::new(0),
        }
    }
}

impl EventRunDispatch for Measured {
    async fn pending(&self, limit: PageSize) -> Result<Vec<PendingEventRun>, Report> {
        self.runs.pending(limit).await
    }

    async fn reconcile(&self, _: PageSize) -> Result<u16, Report> {
        Ok(0)
    }

    async fn dispatch(
        &self,
        _: PendingEventRun,
        cancellation: impl Future<Output = ()> + Send,
    ) -> Result<DispatchResult, Report> {
        let state = &self.runs.state;
        self.waited.lock().unwrap().push(self.due_at.elapsed());
        let active = state.active.fetch_add(1, Ordering::SeqCst) + 1;
        state.maximum.fetch_max(active, Ordering::SeqCst);
        self.started.send_modify(|count| *count += 1);
        if self.until_stopped {
            cancellation.await;
        } else {
            tokio::time::sleep(RUN).await;
        }
        state.active.fetch_sub(1, Ordering::SeqCst);
        self.finished.send_modify(|count| *count += 1);
        Ok(DispatchResult::NotStarted)
    }
}

/// Runs the worker as the service does until `counted` reaches `count`, stops
/// it, and returns how long it took to drain.
async fn measure(
    measured: &Measured,
    concurrency: u16,
    counted: &watch::Sender<usize>,
    count: usize,
) -> Duration {
    let executions = TaskTracker::new();
    let shutdown = CancellationToken::new();
    let worker = tokio::spawn(run_event_worker(
        measured.clone(),
        shutdown.clone(),
        executions.clone(),
        PageSize::try_from(concurrency).unwrap(),
    ));
    tokio::time::timeout(
        Duration::from_secs(60),
        counted.subscribe().wait_for(|reached| *reached == count),
    )
    .await
    .unwrap()
    .unwrap();
    let stopping = Instant::now();
    shutdown.cancel();
    worker.await.unwrap();
    executions.close();
    executions.wait().await;
    let drained = stopping.elapsed();

    let state = &measured.runs.state;
    assert!(executions.is_empty());
    assert_eq!(state.active.load(Ordering::SeqCst), 0);
    assert_eq!(
        state.maximum.load(Ordering::SeqCst),
        usize::from(concurrency)
    );
    drained
}

#[tokio::test]
#[ignore = "a measurement of about 10 seconds; see docs/development/agent-capacity.md"]
async fn event_run_queue_latency_and_time_to_drain() {
    for concurrency in [1, 2, 4] {
        let queue = Measured::new(DUE, false);
        measure(&queue, concurrency, &queue.finished, DUE).await;
        let mut waited = queue.waited.lock().unwrap().clone();
        waited.sort();

        let stopped = Measured::new(DUE, true);
        let active = usize::from(concurrency);
        let drained = measure(&stopped, concurrency, &stopped.started, active).await;
        // Stopping starts nothing more: the rest stay queued.
        assert_eq!(*stopped.started.borrow(), active);

        println!(
            "event runs: due={DUE} active_limit={concurrency} most_active={} \
             queue_latency_median={:?} queue_latency_max={:?} time_to_drain={drained:?}",
            queue.runs.state.maximum.load(Ordering::SeqCst),
            waited[waited.len() / 2],
            waited[waited.len() - 1],
        );
    }
}
