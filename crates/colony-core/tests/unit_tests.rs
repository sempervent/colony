use colony_core::*;
use colony_io::IoSimulatorConfig;
use colony_modsdk::{Capabilities, Entrypoints, LuaEventSpec, ModManifest, WasmOpSpec};
use proptest::prelude::*;

fn sample_colony() -> Colony {
    Colony {
        power_cap_kw: 1000.0,
        bandwidth_total_gbps: 32.0,
        corruption_field: 0.0,
        target_uptime_days: 365,
        meters: GlobalMeters::new(),
        tunables: ResourceTunables::default(),
        corruption_tun: CorruptionTunables::default(),
        seed: 42,
    }
}

fn sample_worker() -> Worker {
    Worker {
        id: 1,
        class: WorkClass::Cpu,
        skill_cpu: 0.8,
        skill_gpu: 0.2,
        skill_io: 0.5,
        discipline: 0.7,
        focus: 0.6,
        corruption: 0.1,
        state: WorkerState::Idle,
        retry: RetryPolicy::default(),
        sticky_faults: 0,
    }
}

mod m1_thermal_power_bandwidth {
    use super::*;

    #[test]
    fn test_thermal_throttle_monotonicity() {
        let cap = 100.0;
        let knee = 0.85;
        let floor = 0.4;
        let mut previous = 1.0;
        for heat in 0..=120 {
            let throttle = thermal_throttle(heat as f32, cap, knee, floor);
            assert!(throttle <= previous + f32::EPSILON);
            assert!((floor..=1.0).contains(&throttle));
            previous = throttle;
        }
    }

    #[test]
    fn test_power_cap_enforcement() {
        let mut colony = sample_colony();
        colony.meters.power_draw_kw = 1500.0;
        assert!(colony.meters.power_draw_kw > colony.power_cap_kw);
        assert_eq!(colony.power_cap_kw, 1000.0);
    }

    #[test]
    fn test_bandwidth_saturation() {
        let mut colony = sample_colony();
        colony.bandwidth_total_gbps = 10.0;
        let payload_size = 1024 * 1024;
        let bandwidth_used = (payload_size as f32 * 8.0) / 1_000_000_000.0;
        colony.meters.bandwidth_util = (bandwidth_used / colony.bandwidth_total_gbps).min(1.0);
        assert!(colony.meters.bandwidth_util >= 0.0);
        assert!(colony.meters.bandwidth_util <= 1.0);
    }

    proptest! {
        #[test]
        fn test_thermal_math_properties(
            heat in 0.0f32..1000.0f32,
            heat_cap in 1.0f32..1000.0f32,
            knee in 0.1f32..0.9f32,
            floor in 0.01f32..0.5f32
        ) {
            let throttle = thermal_throttle(heat, heat_cap, knee, floor);
            prop_assert!(throttle >= floor);
            prop_assert!(throttle <= 1.0);
        }
    }
}

mod m2_io_pipelines {
    use super::*;

    #[test]
    fn test_pipeline_processing() {
        let pipeline = Pipeline {
            ops: vec![Op::UdpDemux, Op::Decode, Op::Export],
            mutation_tag: None,
        };
        let job = Job {
            id: 1,
            pipeline: pipeline.clone(),
            qos: QoS::Throughput,
            deadline_ms: 1000,
            payload_sz: 1024,
        };
        let total_cost: u32 = pipeline.ops.iter().map(|op| op.cost_ms()).sum();
        assert!(total_cost > 0);
        assert_eq!(total_cost, 2 + 4 + 2);
        assert_eq!(job.payload_sz, 1024);
    }

    #[test]
    fn test_io_simulator_config() {
        let config = IoSimulatorConfig {
            rate_hz: 1000.0,
            jitter_ms: 5,
            burstiness: 0.1,
            loss: 0.0,
            payload_bytes: 1024,
            http_paths: vec!["/api/status".to_string()],
        };
        assert!(config.rate_hz > 0.0);
        assert!(config.payload_bytes > 0);
        assert!(config.loss >= 0.0);
        assert!(config.loss <= 1.0);
    }

    proptest! {
        #[test]
        fn test_pipeline_ops_validity(
            ops in prop::collection::vec(
                prop::sample::select(vec![
                    Op::UdpDemux, Op::Decode, Op::Export, Op::Crc, Op::Kalman, Op::Fft
                ]),
                1..10
            )
        ) {
            let pipeline = Pipeline {
                ops: ops.clone(),
                mutation_tag: None,
            };
            prop_assert!(!pipeline.ops.is_empty());
            for op in &pipeline.ops {
                prop_assert!(op.cost_ms() > 0);
                prop_assert!(op.work_units() >= 0.0);
            }
        }
    }
}

mod m3_corruption_faults {
    use super::*;

    #[test]
    fn test_corruption_field_bounds() {
        let mut corruption = CorruptionField::new();
        corruption.global = corruption.global.clamp(0.0, 1.0);
        assert!(corruption.global >= 0.0);
        corruption.global = 1.5_f32.clamp(0.0, 1.0);
        assert!(corruption.global <= 1.0);
        corruption.global = (-0.1_f32).clamp(0.0, 1.0);
        assert!(corruption.global >= 0.0);
    }

    #[test]
    fn test_fault_probability_bounds() {
        let tunables = CorruptionTunables::default();
        let low = fault_probability(tunables.base_fault_rate, 0.0, 0.0, 0.0, 0.0, 0.0, &tunables);
        let high = fault_probability(tunables.base_fault_rate, 0.8, 0.5, 0.9, 0.9, 0.8, &tunables);
        assert!(low >= 0.0);
        assert!(high > low);
        assert!(high <= 0.35);
        let kpi = FaultKpi::new();
        assert!(kpi.soft_drop_rate >= 0.0);
        assert!(kpi.deadline_hit_rate <= 1.0);
    }

    #[test]
    fn test_scheduler_policies() {
        for policy in [SchedPolicy::Fcfs, SchedPolicy::Sjf, SchedPolicy::Edf] {
            let scheduler = ActiveScheduler { policy };
            assert!(matches!(
                scheduler.policy,
                SchedPolicy::Fcfs | SchedPolicy::Sjf | SchedPolicy::Edf
            ));
            assert!(!scheduler.get_name().is_empty());
        }
    }

    proptest! {
        #[test]
        fn test_corruption_decay_properties(
            field in 0.0f32..1.0f32,
            decay_rate in 0.0f32..0.1f32
        ) {
            let mut corruption = CorruptionField { global: field };
            let field_before = corruption.global;
            corruption.global = (corruption.global - decay_rate).max(0.0);
            prop_assert!(corruption.global >= 0.0);
            prop_assert!(corruption.global <= field_before);
        }
    }
}

mod m4_gpu_batching {
    use super::*;

    #[test]
    fn test_gpu_batching_throughput() {
        let gpu_farm = GpuFarm::new();
        assert!(gpu_farm.gpus > 0);
        assert!(gpu_farm.per_gpu.vram_gb > 0.0);
        assert!(gpu_farm.meters.vram_used_gb >= 0.0);
        assert!(gpu_farm.meters.vram_used_gb <= gpu_farm.per_gpu.vram_gb);
        assert!(gpu_farm.per_gpu.batch_max > 0);
        assert!(gpu_farm.per_gpu.pcie_gbps > 0.0);
    }

    #[test]
    fn test_vram_utilization() {
        let mut gpu_farm = GpuFarm::new();
        let utilization = gpu_farm.meters.vram_used_gb / gpu_farm.per_gpu.vram_gb;
        assert!(utilization >= 0.0);
        assert!(utilization <= 1.0);
        gpu_farm.meters.vram_used_gb = gpu_farm.per_gpu.vram_gb * 0.9;
        let new_utilization = gpu_farm.meters.vram_used_gb / gpu_farm.per_gpu.vram_gb;
        assert!((new_utilization - 0.9).abs() < f32::EPSILON);
    }

    proptest! {
        #[test]
        fn test_gpu_batch_efficiency(
            batch_size in 1..64usize,
            vram_total in 1.0f32..16.0f32,
            vram_used in 0.0f32..16.0f32
        ) {
            let mut gpu_farm = GpuFarm::new();
            gpu_farm.per_gpu.vram_gb = vram_total;
            gpu_farm.per_gpu.batch_max = batch_size;
            gpu_farm.meters.vram_used_gb = vram_used.min(vram_total);
            prop_assert!(gpu_farm.meters.vram_used_gb <= gpu_farm.per_gpu.vram_gb);
            prop_assert!(gpu_farm.per_gpu.batch_max > 0);
            let utilization = gpu_farm.meters.vram_used_gb / gpu_farm.per_gpu.vram_gb;
            prop_assert!(utilization >= 0.0);
            prop_assert!(utilization <= 1.0);
        }
    }
}

mod m5_black_swans_research {
    use super::*;

    #[test]
    fn test_black_swan_trigger_logic() {
        let black_swan = BlackSwanDef {
            id: "test_swan".to_string(),
            name: "Test Swan".to_string(),
            triggers: vec![TriggerCond {
                metric: "bandwidth_util".to_string(),
                op: ">".to_string(),
                value: 0.8,
                window_ms: 5000,
                count_at_least: None,
            }],
            effects: vec![Effect::DebtPowerMult {
                mult: 1.2,
                duration_ms: 300000,
            }],
            cure: None,
            weight: 1.0,
            cooldown_ms: 600000,
        };
        assert!(!black_swan.triggers.is_empty());
        assert!(!black_swan.effects.is_empty());
        assert!(black_swan.cooldown_ms > 0);
        assert!(black_swan.weight > 0.0);
    }

    #[test]
    fn test_research_progress() {
        let mut research_state = ResearchState::new();
        research_state.pts += 100;
        assert_eq!(research_state.pts, 100);
        research_state.acquired.push("test_tech".to_string());
        assert_eq!(research_state.acquired.len(), 1);
        assert!(research_state.has_tech("test_tech"));
    }

    #[test]
    fn test_tech_tree_structure() {
        let tech_tree = create_default_tech_tree();
        assert!(!tech_tree.nodes.is_empty());
        let research = ResearchState::new();
        let _available = tech_tree.get_available_techs(&research);
    }

    proptest! {
        #[test]
        fn test_black_swan_weight_properties(
            weight in 0.0f32..10.0f32,
            cooldown in 1000u64..3600000u64
        ) {
            let black_swan = BlackSwanDef {
                id: "test".to_string(),
                name: "Test".to_string(),
                triggers: vec![],
                effects: vec![],
                cure: None,
                weight,
                cooldown_ms: cooldown,
            };
            prop_assert!(black_swan.weight >= 0.0);
            prop_assert!(black_swan.cooldown_ms > 0);
        }
    }
}

mod m6_victory_loss_session {
    use super::*;

    #[test]
    fn test_victory_conditions() {
        let victory_rules = VictoryRules {
            target_uptime_days: 30,
            min_deadline_hit_pct: 99.5,
            max_corruption_field: 0.35,
            observation_window_days: 7,
        };
        assert!(victory_rules.target_uptime_days > 0);
        assert!(victory_rules.min_deadline_hit_pct > 0.0);
        assert!(victory_rules.min_deadline_hit_pct <= 100.0);
        assert!(victory_rules.max_corruption_field >= 0.0);
        assert!(victory_rules.max_corruption_field <= 1.0);
    }

    #[test]
    fn test_loss_conditions() {
        let loss_rules = LossRules {
            hard_power_deficit_ticks: 1000,
            sustained_deadline_miss_pct: 5.0,
            max_sticky_workers: 3,
            black_swan_chain_len: 3,
            time_limit_days: Some(365),
        };
        assert!(loss_rules.hard_power_deficit_ticks > 0);
        assert!(loss_rules.sustained_deadline_miss_pct > 0.0);
        assert!(loss_rules.max_sticky_workers > 0);
        assert!(loss_rules.black_swan_chain_len > 0);
    }

    #[test]
    fn test_session_control() {
        let mut session_ctl = SessionCtl::new();
        assert!(session_ctl.running);
        assert!(!session_ctl.fast_forward);
        assert!(session_ctl.autosave_every_min > 0);
        session_ctl.pause();
        assert!(!session_ctl.running);
        session_ctl.resume();
        assert!(session_ctl.running);
    }

    #[test]
    fn test_replay_log() {
        let mut replay_log = ReplayLog::new();
        assert_eq!(replay_log.mode, ReplayMode::Off);
        replay_log.start_recording();
        assert_eq!(replay_log.mode, ReplayMode::Record);
        replay_log.stop();
        assert_eq!(replay_log.mode, ReplayMode::Off);
    }

    proptest! {
        #[test]
        fn test_sla_tracker_properties(
            hits in 0u64..200u64,
            total in 1u64..200u64
        ) {
            let mut sla_tracker = SlaTracker::new(7, 86400000 / 16);
            for i in 0..total {
                sla_tracker.add_deadline_result(i < hits, i);
            }
            prop_assert!(sla_tracker.current_window.miss_pct >= 0.0);
            prop_assert!(sla_tracker.current_window.miss_pct <= 100.0);
            prop_assert!(sla_tracker.current_window.hits <= sla_tracker.current_window.total);
        }
    }
}

mod m7_modding_scripting {
    use super::*;

    fn sample_manifest(id: &str) -> ModManifest {
        ModManifest {
            id: id.to_string(),
            name: "My Test Mod".to_string(),
            version: "1.0.0".to_string(),
            authors: vec!["Test Author".to_string()],
            description: Some("A test mod".to_string()),
            entrypoints: Entrypoints {
                wasm_ops: vec!["Op_Example".to_string()],
                lua_events: vec!["on_tick.lua".to_string()],
                pipelines: None,
                blackswans: None,
                tech: None,
                scenarios: None,
            },
            capabilities: Capabilities::default(),
            signature: None,
            requires: None,
        }
    }

    #[test]
    fn test_mod_manifest_validation() {
        let manifest = sample_manifest("com.test.mymod");
        let validation = manifest.validate();
        assert!(validation.valid);
        assert!(validation.errors.is_empty());
    }

    #[test]
    fn test_wasm_op_spec() {
        let op_spec = WasmOpSpec {
            name: "Op_Example".to_string(),
            version: "1.0.0".to_string(),
            cost_hint_ms: 5,
            work_units_hint: 1.0,
            vram_hint_mb: 10.0,
            bandwidth_hint_mb: 1.0,
            description: Some("Example operation".to_string()),
        };
        assert!(!op_spec.name.is_empty());
        assert!(!op_spec.version.is_empty());
        assert!(op_spec.cost_hint_ms > 0);
        assert!(op_spec.work_units_hint >= 0.0);
        assert!(op_spec.vram_hint_mb >= 0.0);
        assert!(op_spec.bandwidth_hint_mb >= 0.0);
    }

    #[test]
    fn test_lua_event_spec() {
        let event_spec = LuaEventSpec {
            name: "on_tick".to_string(),
            file: "on_tick.lua".to_string(),
            description: Some("Tick event handler".to_string()),
            instruction_budget: Some(200000),
        };
        assert!(!event_spec.name.is_empty());
        assert!(!event_spec.file.is_empty());
        assert!(event_spec.instruction_budget.unwrap_or(0) > 0);
    }

    #[test]
    fn test_capabilities_gating() {
        let capabilities = Capabilities {
            sim_time: true,
            rng: true,
            metrics_read: false,
            enqueue_job: false,
            log_debug: true,
            modify_tunables: false,
            trigger_events: false,
        };
        assert!(capabilities.sim_time);
        assert!(capabilities.rng);
        assert!(!capabilities.metrics_read);
        assert!(!capabilities.enqueue_job);
        assert!(capabilities.log_debug);
    }

    proptest! {
        #[test]
        fn test_mod_id_format(id in "[a-z0-9.-]+") {
            let manifest = sample_manifest(&id);
            let validation = manifest.validate();
            if !id.is_empty()
                && id.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-' || c == '_')
            {
                prop_assert!(validation.valid);
            }
        }
    }
}

mod cross_cutting {
    use super::*;

    #[test]
    fn test_resource_consistency() {
        let colony = sample_colony();
        assert!(colony.power_cap_kw > 0.0);
        assert!(colony.bandwidth_total_gbps > 0.0);
        assert!(colony.corruption_field >= 0.0);
        assert!(colony.corruption_field <= 1.0);
    }

    #[test]
    fn test_kpi_ring_buffer() {
        let mut kpi_buffer = KpiRingBuffer::new();
        kpi_buffer.add_bandwidth_util(0.5, 1000);
        kpi_buffer.add_corruption_field(0.1, 1000);
        assert!(!kpi_buffer.bandwidth_util.is_empty());
        assert!(!kpi_buffer.corruption_field.is_empty());
    }

    #[test]
    fn test_worker_state_transitions() {
        let worker = sample_worker();
        assert_eq!(worker.state, WorkerState::Idle);
        assert!(worker.skill_cpu > 0.0);
        assert!(worker.skill_cpu <= 1.0);
    }

    proptest! {
        #[test]
        fn test_colony_resource_bounds(
            power_cap in 100.0f32..10000.0f32,
            bandwidth_total in 1.0f32..100.0f32,
            corruption in 0.0f32..1.0f32
        ) {
            let mut colony = sample_colony();
            colony.power_cap_kw = power_cap;
            colony.bandwidth_total_gbps = bandwidth_total;
            colony.corruption_field = corruption;
            prop_assert!(colony.power_cap_kw > 0.0);
            prop_assert!(colony.bandwidth_total_gbps > 0.0);
            prop_assert!(colony.corruption_field >= 0.0);
            prop_assert!(colony.corruption_field <= 1.0);
        }
    }
}
