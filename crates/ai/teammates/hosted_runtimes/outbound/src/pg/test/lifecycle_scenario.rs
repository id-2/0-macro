//! One computer end to end on Postgres, from its purchase to its settlement:
//! the denials that create no machine, the minutes it is metered for, a stop
//! that counts only once its host confirms it, and the release that gives its
//! unit back. The host is simulated and its readings are synthetic; computers
//! are free, so settling one means metering it once and charging nothing.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use hosted_runtimes_core::enrollment::EnrollmentGeneration;
use hosted_runtimes_core::fakes::{FakeSetupNotices, FixedDeployment, MovingClock};
use hosted_runtimes_core::image::GuestImage;
use hosted_runtimes_core::models::{
    ComputerStatusKind, ControlPlaneId, FleetAttachment, HostName, HostRecord, Purchase,
    PurchaseRequest,
};
use hosted_runtimes_core::operator::ComputerOperator;
use hosted_runtimes_core::ports::{
    Fleet, FleetEnrollment, FleetError, FleetHandle, FleetInstance, Fleets, GuestProcess,
    GuestUsage, HostLimitsState, HostMemory, InstanceStatus, PaidPlan, PaidPlanError,
    StaticFleetAttachment, UsageHistory,
};
use hosted_runtimes_core::service::{Clock, ComputerError, ComputerService};
use hosted_runtimes_core::usage::StoredSample;

use super::overcommit_scenario::NoHarnesses;
use super::*;

const HOST: &str = "lifecycle-test";
const GUEST_MEMORY_BYTES: u64 = 1024 * 1024 * 1024;
/// CPU time a running guest reports.
const GUEST_CPU_MICROSECONDS: u64 = 1_000_000;

static CONTROL_PLANE: LazyLock<ControlPlaneId> =
    LazyLock::new(|| ControlPlaneId::try_new("lifecycle-test").unwrap());

#[derive(Debug, thiserror::Error)]
#[error("the simulated host did not answer")]
struct NoAnswer;

impl FleetError for NoAnswer {
    fn is_missing(&self) -> bool {
        false
    }

    fn is_permanent(&self) -> bool {
        false
    }
}

/// One host's guests, in memory, and whether each runs.
struct SimHost {
    clock: Arc<MovingClock>,
    guests: Mutex<HashMap<ComputerId, bool>>,
    /// Creations it was asked for.
    created: Mutex<Vec<ComputerId>>,
    /// The next stop gets no answer and changes nothing.
    stop_fails: AtomicBool,
}

impl SimHost {
    fn running(&self) -> Vec<ComputerId> {
        let guests = self.guests.lock().unwrap();
        guests
            .iter()
            .filter(|(_, running)| **running)
            .map(|(id, _)| *id)
            .collect()
    }

    fn set_running(&self, computer_id: ComputerId, running: bool) -> Result<(), NoAnswer> {
        *self
            .guests
            .lock()
            .unwrap()
            .get_mut(&computer_id)
            .ok_or(NoAnswer)? = running;
        Ok(())
    }
}

impl Fleet for SimHost {
    type Err = NoAnswer;

    fn control_plane_id(&self) -> &ControlPlaneId {
        &CONTROL_PLANE
    }

    async fn create(
        &self,
        computer: &Computer,
        _generation: EnrollmentGeneration,
        _enrollment: &impl FleetEnrollment,
        image: &GuestImage,
        start: bool,
    ) -> Result<GuestImage, NoAnswer> {
        self.created.lock().unwrap().push(computer.id);
        self.guests.lock().unwrap().insert(computer.id, start);
        Ok(image.clone())
    }

    async fn start(&self, computer_id: ComputerId) -> Result<(), NoAnswer> {
        self.set_running(computer_id, true)
    }

    async fn stop(&self, computer_id: ComputerId) -> Result<(), NoAnswer> {
        if self.stop_fails.swap(false, Ordering::SeqCst) {
            return Err(NoAnswer);
        }
        self.set_running(computer_id, false)
    }

    async fn restart(&self, computer_id: ComputerId) -> Result<(), NoAnswer> {
        self.set_running(computer_id, true)
    }

    async fn restart_daemon(
        &self,
        _computer_id: ComputerId,
        _role: hosted_runtimes_core::enrollment::ComputerRole,
    ) -> Result<(), NoAnswer> {
        Err(NoAnswer)
    }

    async fn destroy(&self, computer_id: ComputerId) -> Result<(), NoAnswer> {
        self.guests.lock().unwrap().remove(&computer_id);
        Ok(())
    }

    async fn clear_enrollment(&self, _computer_id: ComputerId) -> Result<(), NoAnswer> {
        Ok(())
    }

    async fn resources_match(&self, _computer: &Computer) -> Result<bool, NoAnswer> {
        Ok(true)
    }

    async fn instances(&self) -> Result<Vec<FleetInstance>, NoAnswer> {
        let guests = self.guests.lock().unwrap();
        Ok(guests
            .iter()
            .map(|(computer_id, running)| FleetInstance {
                computer_id: *computer_id,
                status: if *running {
                    InstanceStatus::Running
                } else {
                    InstanceStatus::Stopped
                },
                control_plane_id: CONTROL_PLANE.clone(),
                created_at: Some(now()),
            })
            .collect())
    }

    async fn host(&self) -> Result<HostRegistration, NoAnswer> {
        Ok(HostRegistration {
            name: HostName::try_new(HOST).unwrap(),
            vcpus: 16,
            memory_gb: 15,
        })
    }

    async fn memory(&self) -> Result<HostMemory, NoAnswer> {
        Ok(HostMemory {
            report: hosted_runtimes_core::overcommit::MemoryReport {
                resident_memory_mib: 0,
                reported_at: self.clock.now(),
            },
            limits: HostLimitsState::Enforced(None),
            guests: self
                .running()
                .into_iter()
                .map(|computer_id| GuestUsage {
                    computer_id,
                    hibernated: false,
                    private_memory_bytes: Some(GUEST_MEMORY_BYTES),
                    swap_bytes: Some(0),
                    cpu_usage_microseconds: Some(GUEST_CPU_MICROSECONDS),
                })
                .collect(),
        })
    }

    async fn set_host_limits(
        &self,
        _limits: hosted_runtimes_core::overcommit::HostAgentLimits,
    ) -> Result<(), NoAnswer> {
        Ok(())
    }

    async fn hibernate(&self, _computer_id: ComputerId) -> Result<(), NoAnswer> {
        Err(NoAnswer)
    }

    async fn exec(
        &self,
        _computer_id: ComputerId,
        _argv: &[&str],
    ) -> Result<GuestProcess<NoAnswer>, NoAnswer> {
        Err(NoAnswer)
    }
}

struct OneHost(Arc<SimHost>);

impl Fleets for OneHost {
    type Fleet = SimHost;
    type Err = std::convert::Infallible;

    fn home(&self) -> Option<&SimHost> {
        Some(&self.0)
    }

    fn drives(&self, _host: &HostRecord) -> bool {
        false
    }

    fn fleet(&self, _host: &HostRecord) -> Result<FleetHandle<'_, SimHost>, Self::Err> {
        Ok(FleetHandle::Host(Arc::clone(&self.0)))
    }
}

/// The team's plan: paid unless it is on a trial.
struct Plan {
    on_trial: Arc<AtomicBool>,
}

impl PaidPlan for Plan {
    async fn require_paid_plan(&self, _team_id: Uuid) -> Result<(), PaidPlanError> {
        if self.on_trial.load(Ordering::SeqCst) {
            return Err(PaidPlanError::TeamOnTrial);
        }
        Ok(())
    }
}

type Operator =
    ComputerOperator<PgComputerRepo, OneHost, NoHarnesses, Arc<MovingClock>, FakeSetupNotices>;

type Service = ComputerService<PgComputerRepo, Plan, Arc<MovingClock>, StaticFleetAttachment>;

/// A control-plane replica working the host.
async fn replica(repo: &PgComputerRepo, sim: &Arc<SimHost>) -> Operator {
    ComputerOperator::start(
        repo.clone(),
        OneHost(Arc::clone(sim)),
        NoHarnesses,
        FakeSetupNotices::default(),
        Arc::clone(&sim.clock),
        Arc::new(FixedDeployment),
        hosted_runtimes_core::fakes::fixed_images(),
    )
    .await
    .unwrap()
}

/// Carry out every effect that is due. A computer's effects run one a pass.
async fn carry_out(operator: &Operator) {
    while operator.run_fleet_effects().await.unwrap() > 0 {}
}

fn purchase(key: &str) -> PurchaseRequest {
    PurchaseRequest {
        purchase_key: PurchaseKey::try_new(key.to_owned()).unwrap(),
        team_id: TEAM,
        created_by: RoxUserIdStr::try_from("macro|owner@example.com".to_owned()).unwrap(),
        name: Some("Test computer".to_owned()),
    }
}

/// The team's only computer, as its settings list it.
async fn status(service: &Service) -> ComputerStatusKind {
    let listed = service.list(TEAM).await.unwrap();
    assert_eq!(listed.len(), 1);
    listed[0].status
}

async fn metered(repo: &PgComputerRepo, id: ComputerId) -> Vec<StoredSample> {
    repo.usage_since(&[id], now())
        .await
        .unwrap()
        .into_iter()
        .map(|(_, sample)| sample)
        .collect()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_computer_is_metered_once_a_minute_until_its_confirmed_stop_and_never_charged(
    pool: PgPool,
) {
    insert_team(&pool).await;
    let repo = PgComputerRepo::new(pool.clone());
    let clock = MovingClock::new();
    let sim = Arc::new(SimHost {
        clock: Arc::clone(&clock),
        guests: Mutex::default(),
        created: Mutex::default(),
        stop_fails: AtomicBool::new(false),
    });
    let operator = replica(&repo, &sim).await;
    let other_replica = replica(&repo, &sim).await;
    // Room for exactly one computer of one unit.
    let host = host(&repo, HOST, 15, 7, 1).await;
    assert_eq!(
        (host.awake_capacity_units, host.sold_capacity_units),
        (1, 1)
    );
    let on_trial = Arc::new(AtomicBool::new(true));
    let service = ComputerService::new(
        repo.clone(),
        Plan {
            on_trial: Arc::clone(&on_trial),
        },
        Arc::clone(&clock),
        StaticFleetAttachment(FleetAttachment::Attached),
    );

    // A team that isn't paying is refused before anything is held.
    let refused = service.purchase(purchase("buy-1")).await;
    assert!(matches!(
        refused,
        Err(ComputerError::PaidPlan(PaidPlanError::TeamOnTrial))
    ));
    carry_out(&operator).await;
    assert!(sim.created.lock().unwrap().is_empty());
    assert!(!sold_out(&repo, 1).await);

    // Paying, it buys one, and the purchase repeated is the same computer.
    on_trial.store(false, Ordering::SeqCst);
    let Purchase::Ready(id) = service.purchase(purchase("buy-1")).await.unwrap() else {
        panic!("expected a ready purchase");
    };
    assert_eq!(
        service.purchase(purchase("buy-1")).await.unwrap(),
        Purchase::Ready(id)
    );
    // It holds the host's only unit, so the next purchase makes no machine.
    let refused = service.purchase(purchase("buy-2")).await;
    assert!(matches!(refused, Err(ComputerError::SoldOut)));
    carry_out(&operator).await;
    assert_eq!(*sim.created.lock().unwrap(), vec![id]);
    changed(&repo, id, Event::MacrodConnected, clock.now()).await;
    assert_eq!(status(&service).await, ComputerStatusKind::Ready);

    // Three minutes awake are three readings, however often and by however
    // many replicas each minute is reported.
    for _ in 0..3 {
        for replica in [&operator, &other_replica, &operator] {
            replica.overcommit().await.unwrap();
        }
        clock.advance(Duration::minutes(1));
    }
    let awake = metered(&repo, id).await;
    assert_eq!(
        awake
            .iter()
            .map(|sample| sample.sampled_at)
            .collect::<Vec<_>>(),
        [0, 1, 2].map(|minute| now() + Duration::minutes(minute))
    );
    assert!(awake.iter().all(|sample| {
        (sample.cpu_usage_microseconds, sample.memory_bytes)
            == (GUEST_CPU_MICROSECONDS, GUEST_MEMORY_BYTES)
    }));

    // A stop its host doesn't confirm is still stopping, on a live guest.
    sim.stop_fails.store(true, Ordering::SeqCst);
    service.set_power(TEAM, id, false).await.unwrap();
    carry_out(&operator).await;
    assert_eq!(sim.running(), vec![id]);
    assert_eq!(
        repo.get(id)
            .await
            .unwrap()
            .unwrap()
            .into_healthy()
            .unwrap()
            .state
            .phase,
        Phase::Stopping
    );
    // Tried again, the host confirms it.
    clock.advance(Duration::minutes(1));
    carry_out(&operator).await;
    assert!(sim.running().is_empty());
    assert_eq!(status(&service).await, ComputerStatusKind::Stopped);

    // Stopped, it is metered no more, and it still holds its unit.
    for _ in 0..2 {
        clock.advance(Duration::minutes(1));
        operator.overcommit().await.unwrap();
    }
    assert_eq!(metered(&repo, id).await, awake);
    assert!(sold_out(&repo, 1).await);

    // Released, its machine is gone and its unit is for sale again.
    service
        .release_now(TEAM, id, "Test computer")
        .await
        .unwrap();
    carry_out(&operator).await;
    assert!(sim.guests.lock().unwrap().is_empty());
    assert!(!sold_out(&repo, 1).await);

    // A late report of a metered minute adds nothing, and the computer
    // settles as it was sold: metered for its minutes awake, never priced.
    let late = hosted_runtimes_core::usage::UsageSample {
        computer_id: id,
        cpu_usage_microseconds: 9_000_000,
        memory_bytes: 9 * GUEST_MEMORY_BYTES,
    };
    assert_eq!(repo.record_usage(now(), &[late]).await.unwrap(), 0);
    assert_eq!(metered(&repo, id).await, awake);
    let settled = sqlx::query!(
        r#"SELECT price_id, comp_reason, state->'billing'->>'billing' AS billing FROM hosted_runtime WHERE id = $1"#,
        id.as_uuid(),
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (
            settled.price_id,
            settled.comp_reason.as_deref(),
            settled.billing.as_deref()
        ),
        (None, Some("free"), Some("comped"))
    );
}
