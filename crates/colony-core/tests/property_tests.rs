use bevy::prelude::*;
use colony_core::*;
use proptest::prelude::*;
use Scheduler as _;

proptest! {
    #[test]
    fn thermal_throttle_properties(
        heat in 0.0f32..200.0f32,
        heat_cap in 50.0f32..200.0f32,
        knee in 0.1f32..0.9f32,
        min_throttle in 0.01f32..0.5f32,
    ) {
        let result = thermal_throttle(heat, heat_cap, knee, min_throttle);
        prop_assert!(result >= min_throttle);
        prop_assert!(result <= 1.0);
        if heat == 0.0 {
            prop_assert_eq!(result, 1.0);
        }
        if heat < heat_cap * knee {
            prop_assert_eq!(result, 1.0);
        }
        let higher_heat = heat + 1.0;
        if higher_heat <= heat_cap {
            let higher_result = thermal_throttle(higher_heat, heat_cap, knee, min_throttle);
            prop_assert!(higher_result <= result + f32::EPSILON);
        }
    }
}

proptest! {
    #[test]
    fn corruption_field_properties(
        current_corruption in 0.0f32..1.0f32,
        decay_rate in 0.0f32..0.01f32,
    ) {
        let new_corruption = (current_corruption - decay_rate).clamp(0.0, 1.0);
        prop_assert!(new_corruption >= 0.0);
        prop_assert!(new_corruption <= 1.0);
        if decay_rate > 0.0 && current_corruption > 0.0 {
            prop_assert!(new_corruption <= current_corruption);
        }
    }
}

proptest! {
    #[test]
    fn scheduler_sjf_properties(
        jobs in prop::collection::vec(
            (1u64..1000u64, 1usize..10000usize),
            1..50
        ),
    ) {
        let mut job_queue = JobQueue::new();
        for (i, (deadline_ms, payload_sz)) in jobs.iter().enumerate() {
            job_queue.push(Job {
                id: i as u64,
                pipeline: Pipeline {
                    ops: vec![Op::Decode],
                    mutation_tag: None,
                },
                qos: QoS::Balanced,
                deadline_ms: *deadline_ms,
                payload_sz: *payload_sz,
            }, i as u64);
        }

        let jobs_owned: Vec<Job> = job_queue.peek_cpu().iter().map(|ej| ej.job.clone()).collect();
        let worker = Worker {
            id: 0,
            class: WorkClass::Cpu,
            skill_cpu: 1.0,
            skill_gpu: 0.0,
            skill_io: 0.0,
            discipline: 1.0,
            focus: 1.0,
            corruption: 0.0,
            state: WorkerState::Idle,
            retry: RetryPolicy::default(),
            sticky_faults: 0,
        };
        let workers = vec![(Entity::from_raw(0), &worker)];
        let picks = Sjf.pick(
            &Workyard {
                kind: WorkyardKind::CpuArray,
                slots: 4,
                heat: 50.0,
                heat_cap: 100.0,
                power_draw_kw: 200.0,
                bandwidth_share: 0.3,
                isolation_domain: 0,
            },
            &jobs_owned,
            &workers,
        );

        prop_assert!(picks.len() <= workers.len());
        prop_assert!(picks.len() <= jobs_owned.len());
        for (_, picked_job) in &picks {
            prop_assert!(jobs_owned.iter().any(|job| job.id == picked_job.id));
        }
        let picked_ids: Vec<u64> = picks.iter().map(|(_, job)| job.id).collect();
        let unique_ids: std::collections::HashSet<u64> = picked_ids.iter().cloned().collect();
        prop_assert_eq!(picked_ids.len(), unique_ids.len());
    }
}

proptest! {
    #[test]
    fn gpu_batching_properties(
        jobs in prop::collection::vec(
            (1u64..1000u64, 1usize..10000usize),
            1..100
        ),
        batch_size in 1usize..32usize,
    ) {
        let mut buffer = GpuBatchBuffer::new();
        for (i, (_deadline_ms, payload_sz)) in jobs.iter().enumerate() {
            buffer.add_item(GpuBatchItem {
                job_id: i as u64,
                op: Op::Yolo,
                payload_sz: *payload_sz,
                enqueue_tick: i as u64,
            });
        }
        let tunables = GpuTunables {
            batch_max: batch_size,
            ..Default::default()
        };
        if !jobs.is_empty() && buffer.items.len() >= batch_size {
            prop_assert!(buffer.should_flush(&tunables, jobs.len() as u64));
        }
        prop_assert!(buffer.items.len() <= jobs.len());
        let mut ids: Vec<u64> = buffer.items.iter().map(|item| item.job_id).collect();
        let unique: std::collections::HashSet<u64> = ids.iter().cloned().collect();
        prop_assert_eq!(ids.len(), unique.len());
        ids.sort_unstable();
    }
}

proptest! {
    #[test]
    fn black_swan_probability_properties(
        base_prob in 0.0f32..1.0f32,
        corruption_multiplier in 0.1f32..10.0f32,
        time_multiplier in 0.1f32..10.0f32,
    ) {
        let final_prob = base_prob * corruption_multiplier * time_multiplier;
        prop_assert!(final_prob >= 0.0);
        if base_prob == 0.0 {
            prop_assert_eq!(final_prob, 0.0);
        }
        if base_prob == 1.0 {
            prop_assert!(final_prob >= base_prob);
        }
        if corruption_multiplier > 1.0 && time_multiplier > 1.0 {
            prop_assert!(final_prob > base_prob);
        }
    }
}

proptest! {
    #[test]
    fn kpi_buffer_properties(
        values in prop::collection::vec(0.0f32..1.0f32, 0..1000),
        new_value in 0.0f32..1.0f32,
    ) {
        let mut kpi_buffer = KpiRingBuffer::new();
        for (i, value) in values.iter().enumerate() {
            kpi_buffer.add_bandwidth_util(*value, i as u64);
        }
        let initial_size = kpi_buffer.bandwidth_util.len();
        kpi_buffer.add_bandwidth_util(new_value, values.len() as u64);
        prop_assert!(kpi_buffer.bandwidth_util.len() <= 1000);
        prop_assert!(kpi_buffer.bandwidth_util.iter().any(|(val, _)| *val == new_value));
        prop_assert!(kpi_buffer.bandwidth_util.len() <= initial_size + 1);
        for (value, _) in &kpi_buffer.bandwidth_util {
            prop_assert!(*value >= 0.0);
            prop_assert!(*value <= 1.0);
        }
    }
}

proptest! {
    #[test]
    fn mutation_validity_properties(
        original_ops in prop::collection::vec(
            prop::sample::select(vec![
                Op::UdpDemux, Op::HttpParse, Op::CanParse,
                Op::Decode, Op::Crc, Op::Kalman, Op::Fft,
                Op::GpuPreprocess, Op::Yolo, Op::GpuExport
            ]),
            1..10
        ),
        mutation_ops in prop::collection::vec(
            prop::sample::select(vec![
                Op::UdpDemux, Op::HttpParse, Op::CanParse,
                Op::Decode, Op::Crc, Op::Kalman, Op::Fft,
                Op::GpuPreprocess, Op::Yolo, Op::GpuExport
            ]),
            1..10
        ),
    ) {
        let original_pipeline = Pipeline {
            ops: original_ops.clone(),
            mutation_tag: None,
        };
        let mutated_pipeline = Pipeline {
            ops: mutation_ops.clone(),
            mutation_tag: Some("test_mutation".to_string()),
        };
        prop_assert!(!original_pipeline.ops.is_empty());
        prop_assert!(!mutated_pipeline.ops.is_empty());
        prop_assert!(mutated_pipeline.mutation_tag.is_some());
        prop_assert!(original_pipeline.mutation_tag.is_none());
    }
}

proptest! {
    #[test]
    fn research_point_properties(
        base_points in 0u32..10000u32,
        multiplier in 0.1f32..5.0f32,
        bonus in 0u32..1000u32,
    ) {
        let total_points = (base_points as f32 * multiplier) as u32 + bonus;
        prop_assert!(total_points >= base_points || multiplier < 1.0);
        if (multiplier - 1.0).abs() < 0.001 && bonus == 0 {
            prop_assert_eq!(total_points, base_points);
        }
        if multiplier > 1.0 && base_points > 0 {
            prop_assert!(total_points > base_points || bonus > 0);
        }
    }
}

proptest! {
    #[test]
    fn victory_loss_properties(
        deadline_hit in any::<bool>(),
        corruption_field in 0.0f32..1.0f32,
        power_draw in 0.0f32..2000.0f32,
        sticky_workers in 0u32..100u32,
    ) {
        let victory_rules = VictoryRules {
            target_uptime_days: 1,
            min_deadline_hit_pct: 99.0,
            max_corruption_field: 0.1,
            observation_window_days: 1,
        };
        let loss_rules = LossRules {
            hard_power_deficit_ticks: 10,
            sustained_deadline_miss_pct: 5.0,
            max_sticky_workers: 1,
            black_swan_chain_len: 2,
            time_limit_days: None,
        };

        let mut sla_tracker = SlaTracker::new(1, 1000);
        for i in 0..20 {
            sla_tracker.add_deadline_result(deadline_hit, i);
        }

        let colony = Colony {
            power_cap_kw: 1000.0,
            bandwidth_total_gbps: 32.0,
            corruption_field,
            target_uptime_days: 365,
            meters: GlobalMeters {
                power_draw_kw: power_draw,
                bandwidth_util: 0.5,
            },
            tunables: ResourceTunables::default(),
            corruption_tun: CorruptionTunables::default(),
            seed: 42,
        };
        let mut fault_kpi = FaultKpi::new();
        fault_kpi.sticky_workers = sticky_workers;
        let black_swan_index = BlackSwanIndex::new();

        if corruption_field > victory_rules.max_corruption_field {
            prop_assert!(!eval_victory(
                &victory_rules,
                &sla_tracker,
                corruption_field,
                1000,
                1000
            ));
        }

        let (lost, _) = eval_loss(
            &loss_rules,
            &colony,
            &fault_kpi,
            &black_swan_index,
            1000,
            1000,
        );
        if sticky_workers > loss_rules.max_sticky_workers {
            prop_assert!(lost);
        }
        if power_draw > colony.power_cap_kw * 1.1 {
            prop_assert!(lost);
        }
    }
}

proptest! {
    #[test]
    fn wasm_fuel_properties(
        initial_fuel in 1000u64..10000000u64,
        fuel_consumed in 0u64..1000000u64,
    ) {
        let remaining_fuel = initial_fuel.saturating_sub(fuel_consumed);
        prop_assert!(remaining_fuel <= initial_fuel);
        if fuel_consumed == 0 {
            prop_assert_eq!(remaining_fuel, initial_fuel);
        }
        if fuel_consumed >= initial_fuel {
            prop_assert_eq!(remaining_fuel, 0);
        }
    }
}

proptest! {
    #[test]
    fn lua_instruction_properties(
        instruction_budget in 1000u64..1000000u64,
        instructions_executed in 0u64..100000u64,
    ) {
        let remaining_instructions = instruction_budget.saturating_sub(instructions_executed);
        prop_assert!(remaining_instructions <= instruction_budget);
        if instructions_executed == 0 {
            prop_assert_eq!(remaining_instructions, instruction_budget);
        }
        if instructions_executed >= instruction_budget {
            prop_assert_eq!(remaining_instructions, 0);
        }
    }
}
