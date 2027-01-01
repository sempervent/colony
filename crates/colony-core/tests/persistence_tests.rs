use anyhow::Result;
use bevy::prelude::*;
use colony_core::*;

fn sample_colony(seed: u64) -> Colony {
    Colony {
        power_cap_kw: 1000.0,
        bandwidth_total_gbps: 32.0,
        corruption_field: 0.1,
        target_uptime_days: 365,
        meters: GlobalMeters {
            power_draw_kw: 800.0,
            bandwidth_util: 0.5,
        },
        tunables: ResourceTunables::default(),
        corruption_tun: CorruptionTunables::default(),
        seed,
    }
}

fn sample_setup() -> GameSetup {
    GameSetup::new(Scenario {
        id: "test".to_string(),
        name: "Test".to_string(),
        description: "Test scenario".to_string(),
        seed: 42,
        difficulty: Difficulty::default(),
        victory: VictoryRules::default(),
        loss: LossRules::default(),
        start_tunables: None,
        enabled_pipelines: None,
        enabled_events: None,
    })
}

fn sample_kpis() -> KpiSummary {
    KpiSummary {
        bandwidth_util_history: vec![0.1, 0.2, 0.3],
        corruption_field_history: vec![0.01, 0.02, 0.03],
        power_draw_history: vec![100.0, 200.0, 300.0],
        heat_levels_history: vec![40.0, 50.0, 60.0],
        deadline_hit_rates: vec![99.0, 98.5, 99.1],
        black_swan_events: vec![("swan1".to_string(), 10)],
    }
}

fn make_save(colony: &Colony) -> SaveFileV1 {
    SaveFileV1::new(SaveSnapshot {
        game_setup: sample_setup(),
        colony,
        research_state: &ResearchState::new(),
        black_swan_state: &BlackSwanIndex::new(),
        debts: &Debts::new(),
        winloss: &WinLossState::new(),
        session_ctl: &SessionCtl::new(),
        replay_log: &ReplayLog::new(),
        kpi_summary: sample_kpis(),
    })
}

#[test]
fn test_save_file_v1_serialization() {
    let colony = sample_colony(42);
    let save_data = make_save(&colony);
    let encoded = serde_json::to_vec(&save_data);
    assert!(encoded.is_ok());
    let decoded: SaveFileV1 = serde_json::from_slice(&encoded.unwrap()).unwrap();
    assert_eq!(decoded.version, 1);
    assert_eq!(decoded.colony_state.power_cap_kw, colony.power_cap_kw);
    assert_eq!(
        decoded.colony_state.bandwidth_total_gbps,
        colony.bandwidth_total_gbps
    );
    assert_eq!(
        decoded.colony_state.corruption_field,
        colony.corruption_field
    );
}

#[test]
fn test_save_file_v1_migration() {
    let colony = sample_colony(42);
    let save_data = make_save(&colony);
    let bytes = serde_json::to_vec(&save_data).unwrap();
    let migrated = migrate_any_to_latest(&bytes).unwrap();
    assert_eq!(migrated.version, 1);
    assert!(migrated.colony_state.power_cap_kw > 0.0);
    assert!(migrated.colony_state.bandwidth_total_gbps > 0.0);
    assert!(migrated.colony_state.corruption_field >= 0.0);
    assert!(migrated.colony_state.corruption_field <= 1.0);
}

#[test]
fn test_save_load_cycle() {
    let mut app1 = create_test_app();
    for _ in 0..10 {
        app1.update();
    }
    let colony = app1.world().resource::<Colony>().clone();
    let save_data = make_save(&colony);
    let encoded = serde_json::to_vec(&save_data).unwrap();
    let decoded: SaveFileV1 = serde_json::from_slice(&encoded).unwrap();
    let mut app2 = create_test_app();
    load_save_data(&mut app2, &decoded);
    let colony2 = app2.world().resource::<Colony>();
    assert_eq!(colony.power_cap_kw, colony2.power_cap_kw);
    assert_eq!(colony.bandwidth_total_gbps, colony2.bandwidth_total_gbps);
    assert_eq!(colony.corruption_field, colony2.corruption_field);
    assert_eq!(colony.seed, colony2.seed);
}

#[test]
fn test_kpi_summary_serialization() {
    let kpi_summary = sample_kpis();
    let encoded = serde_json::to_vec(&kpi_summary);
    assert!(encoded.is_ok());
    let decoded: KpiSummary = serde_json::from_slice(&encoded.unwrap()).unwrap();
    assert_eq!(
        decoded.bandwidth_util_history,
        kpi_summary.bandwidth_util_history
    );
    assert_eq!(decoded.power_draw_history, kpi_summary.power_draw_history);
    assert_eq!(
        decoded.corruption_field_history,
        kpi_summary.corruption_field_history
    );
    assert_eq!(decoded.black_swan_events, kpi_summary.black_swan_events);
}

#[test]
fn test_replay_log_serialization() {
    let mut replay_log = ReplayLog::new();
    replay_log.start_recording();
    replay_log.record_event(ReplayEvent::Tick { n: 1 });
    replay_log.record_event(ReplayEvent::EnqueueJob {
        pipeline_id: "Decode".to_string(),
        payload: 1024,
    });
    replay_log.record_event(ReplayEvent::EventFired {
        swan_id: "test_swan".to_string(),
    });
    replay_log.record_event(ReplayEvent::SimStart {
        seed: 42,
        scenario_id: "test".to_string(),
    });
    let encoded = serde_json::to_vec(&replay_log).unwrap();
    let decoded: ReplayLog = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(replay_log.events.len(), decoded.events.len());
}

#[test]
fn test_colony_state_serialization() {
    let colony = sample_colony(42);
    let encoded = serde_json::to_vec(&colony).unwrap();
    let decoded: Colony = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(colony.power_cap_kw, decoded.power_cap_kw);
    assert_eq!(colony.bandwidth_total_gbps, decoded.bandwidth_total_gbps);
    assert_eq!(colony.corruption_field, decoded.corruption_field);
    assert_eq!(colony.target_uptime_days, decoded.target_uptime_days);
    assert_eq!(colony.meters.power_draw_kw, decoded.meters.power_draw_kw);
    assert_eq!(colony.meters.bandwidth_util, decoded.meters.bandwidth_util);
    assert_eq!(colony.seed, decoded.seed);
}

#[test]
fn test_research_state_serialization() {
    let mut research_state = ResearchState::new();
    research_state.pts = 1000;
    research_state.acquired.push("tech1".to_string());
    research_state.acquired.push("tech2".to_string());
    let encoded = serde_json::to_vec(&research_state).unwrap();
    let decoded: ResearchState = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(research_state.pts, decoded.pts);
    assert_eq!(research_state.acquired, decoded.acquired);
}

#[test]
fn test_black_swan_index_serialization() {
    let mut black_swan_index = BlackSwanIndex::new();
    black_swan_index.add_black_swan(BlackSwanDef {
        id: "swan1".to_string(),
        name: "Swan 1".to_string(),
        triggers: vec![],
        effects: vec![],
        cure: None,
        weight: 0.1,
        cooldown_ms: 1000,
    });
    black_swan_index.mark_fired("swan1".to_string(), 10);
    let encoded = serde_json::to_vec(&black_swan_index).unwrap();
    let decoded: BlackSwanIndex = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(black_swan_index.defs.len(), decoded.defs.len());
    assert_eq!(
        black_swan_index.meters.recently_fired,
        decoded.meters.recently_fired
    );
}

#[test]
fn test_debts_serialization() {
    let mut debts = Debts::new();
    debts.add_debt(Debt::PowerMult {
        mult: 1.2,
        until_tick: 100,
    });
    debts.add_debt(Debt::BandwidthTax {
        mult: 1.1,
        until_tick: 200,
    });
    let encoded = serde_json::to_vec(&debts).unwrap();
    let decoded: Debts = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(debts.active.len(), decoded.active.len());
}

#[test]
fn test_win_loss_state_serialization() {
    let mut win_loss_state = WinLossState::new();
    win_loss_state.victory = true;
    win_loss_state.doom = false;
    win_loss_state.score = 10000;
    win_loss_state.achieved_days = 30;
    let encoded = serde_json::to_vec(&win_loss_state).unwrap();
    let decoded: WinLossState = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(win_loss_state.victory, decoded.victory);
    assert_eq!(win_loss_state.doom, decoded.doom);
    assert_eq!(win_loss_state.score, decoded.score);
    assert_eq!(win_loss_state.achieved_days, decoded.achieved_days);
}

#[test]
fn test_session_ctl_serialization() {
    let mut session_ctl = SessionCtl::new();
    session_ctl.running = true;
    session_ctl.fast_forward = false;
    session_ctl.next_autosave_tick = 1000;
    let encoded = serde_json::to_vec(&session_ctl).unwrap();
    let decoded: SessionCtl = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(session_ctl.running, decoded.running);
    assert_eq!(session_ctl.fast_forward, decoded.fast_forward);
    assert_eq!(session_ctl.next_autosave_tick, decoded.next_autosave_tick);
}

fn create_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(sample_colony(42));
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

fn load_save_data(app: &mut App, save_data: &SaveFileV1) {
    let mut colony = app.world().resource::<Colony>().clone();
    colony.power_cap_kw = save_data.colony_state.power_cap_kw;
    colony.bandwidth_total_gbps = save_data.colony_state.bandwidth_total_gbps;
    colony.corruption_field = save_data.colony_state.corruption_field;
    colony.target_uptime_days = save_data.colony_state.target_uptime_days;
    colony.meters = save_data.colony_state.meters.clone();
    colony.tunables = save_data.colony_state.tunables.clone();
    colony.corruption_tun = save_data.colony_state.corruption_tun.clone();
    colony.seed = save_data.colony_state.seed;
    *app.world_mut().resource_mut::<Colony>() = colony;
    *app.world_mut().resource_mut::<ResearchState>() = save_data.research_state.clone();
    *app.world_mut().resource_mut::<BlackSwanIndex>() = save_data.black_swan_state.clone();
    *app.world_mut().resource_mut::<Debts>() = save_data.debts.clone();
    *app.world_mut().resource_mut::<WinLossState>() = save_data.winloss.clone();
    *app.world_mut().resource_mut::<SessionCtl>() = save_data.session_ctl.clone();
    *app.world_mut().resource_mut::<ReplayLog>() = save_data.replay_log.clone();
}

#[allow(dead_code)]
fn _keep_result_import() -> Result<()> {
    Ok(())
}
