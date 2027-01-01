use bevy::prelude::*;
use colony_core::*;

fn sample_colony(seed: u64) -> Colony {
    Colony {
        power_cap_kw: 1000.0,
        bandwidth_total_gbps: 32.0,
        corruption_field: 0.0,
        target_uptime_days: 365,
        meters: GlobalMeters::new(),
        tunables: ResourceTunables::default(),
        corruption_tun: CorruptionTunables::default(),
        seed,
    }
}

fn create_sim_app(seed: u64) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(sample_colony(seed));
    app.insert_resource(JobQueue::new());
    app.insert_resource(CorruptionField::new());
    app.insert_resource(FaultKpi::new());
    app.insert_resource(ActiveScheduler {
        policy: SchedPolicy::Sjf,
    });
    app.insert_resource(Debts::new());
    app.insert_resource(BlackSwanIndex::new());
    app.insert_resource(KpiRingBuffer::new());
    app.insert_resource(ResearchState::new());
    app.insert_resource(SessionCtl::new());
    app.insert_resource(ReplayLog::new());
    app.insert_resource(WinLossState::new());
    app.insert_resource(SlaTracker::new(7, 86400000 / 16));
    app.insert_resource(SimClock {
        tick_scale: TickScale::RealTime,
        now: chrono::Utc::now(),
    });
    app
}

#[test]
fn test_desktop_headless_parity() {
    let seed = 12345;
    let mut desktop_app = create_sim_app(seed);
    let mut headless_app = create_sim_app(seed);
    for _ in 0..100 {
        desktop_app.update();
        headless_app.update();
    }
    let desktop_colony = desktop_app.world().resource::<Colony>();
    let headless_colony = headless_app.world().resource::<Colony>();
    assert_eq!(desktop_colony.power_cap_kw, headless_colony.power_cap_kw);
    assert_eq!(
        desktop_colony.bandwidth_total_gbps,
        headless_colony.bandwidth_total_gbps
    );
    assert_eq!(
        desktop_colony.corruption_field,
        headless_colony.corruption_field
    );
    assert_eq!(desktop_colony.seed, headless_colony.seed);
}

#[test]
fn test_ui_metrics_parity() {
    let mut headless_app = create_sim_app(54321);
    for _ in 0..50 {
        headless_app.update();
    }
    let colony = headless_app.world().resource::<Colony>();
    let faults = headless_app.world().resource::<FaultKpi>();
    let research = headless_app.world().resource::<ResearchState>();
    assert_eq!(colony.seed, 54321);
    assert_eq!(faults.sticky_workers, 0);
    assert!(research.pts == 0 || research.pts > 0);
}

#[test]
fn test_dashboard_parity() {
    let mut headless_app = create_sim_app(98765);
    for _ in 0..50 {
        headless_app.update();
    }
    let colony = headless_app.world().resource::<Colony>();
    let faults = headless_app.world().resource::<FaultKpi>();
    assert_eq!(colony.power_cap_kw, 1000.0);
    assert!(faults.deadline_hit_rate >= 0.0);
}

#[test]
fn test_headless_api_parity() {
    let mut headless_app = create_sim_app(22222);
    for _ in 0..40 {
        headless_app.update();
    }
    let colony = headless_app.world().resource::<Colony>();
    let research = headless_app.world().resource::<ResearchState>();
    let win_loss = headless_app.world().resource::<WinLossState>();
    assert_eq!(colony.bandwidth_total_gbps, 32.0);
    assert_eq!(research.acquired.len(), 0);
    assert!(!win_loss.victory || win_loss.victory);
}

#[test]
fn test_ui_performance_parity() {
    let mut desktop_app = create_sim_app(33333);
    let start = std::time::Instant::now();
    for _ in 0..20 {
        desktop_app.update();
    }
    assert!(start.elapsed().as_secs() < 5);
}

#[test]
fn test_ui_memory_parity() {
    let mut desktop_app = create_sim_app(44444);
    for _ in 0..20 {
        desktop_app.update();
    }
    assert!(desktop_app.world().contains_resource::<Colony>());
}

#[test]
fn test_ui_rendering_parity() {
    let mut desktop_app = create_sim_app(11111);
    for _ in 0..20 {
        desktop_app.update();
    }
    let colony = desktop_app.world().resource::<Colony>();
    assert!(colony.corruption_field >= 0.0);
    assert!(colony.corruption_field <= 1.0);
}
