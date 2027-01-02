use bevy::prelude::*;
use colony_core::*;
use colony_modsdk::WasmOpSpec;
use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};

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

fn sample_job(id: u64, ops: Vec<Op>, deadline_ms: u64) -> Job {
    Job {
        id,
        pipeline: Pipeline {
            ops,
            mutation_tag: None,
        },
        qos: QoS::Balanced,
        deadline_ms,
        payload_sz: 1024,
    }
}

fn sample_worker() -> Worker {
    Worker {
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
    }
}

fn sample_yard() -> Workyard {
    Workyard {
        kind: WorkyardKind::CpuArray,
        slots: 4,
        heat: 50.0,
        heat_cap: 100.0,
        power_draw_kw: 200.0,
        bandwidth_share: 0.3,
        isolation_domain: 0,
    }
}

fn benchmark_thermal_throttle(c: &mut Criterion) {
    let mut group = c.benchmark_group("thermal_throttle");

    for heat in [0.0, 25.0, 50.0, 75.0, 90.0, 95.0] {
        group.bench_with_input(BenchmarkId::new("throttle", heat), &heat, |b, &heat| {
            b.iter(|| {
                thermal_throttle(
                    black_box(heat),
                    black_box(100.0),
                    black_box(0.8),
                    black_box(0.1),
                )
            })
        });
    }

    group.finish();
}

fn benchmark_corruption_field_update(c: &mut Criterion) {
    let mut group = c.benchmark_group("corruption_field");
    let tunables = CorruptionTunables::default();

    for corruption in [0.0, 0.1, 0.3, 0.5, 0.7, 0.9] {
        group.bench_with_input(
            BenchmarkId::new("fault_probability", corruption),
            &corruption,
            |b, &corruption| {
                b.iter(|| {
                    fault_probability(
                        black_box(tunables.base_fault_rate),
                        black_box(corruption),
                        black_box(0.2),
                        black_box(0.5),
                        black_box(0.4),
                        black_box(0.1),
                        black_box(&tunables),
                    )
                })
            },
        );
    }

    group.finish();
}

fn benchmark_scheduler_policies(c: &mut Criterion) {
    let mut group = c.benchmark_group("scheduler_policies");

    let policies = [SchedPolicy::Sjf, SchedPolicy::Fcfs, SchedPolicy::Edf];

    for policy in policies {
        group.bench_with_input(
            BenchmarkId::new("policy", format!("{:?}", policy)),
            &policy,
            |b, &policy| {
                let mut job_queue = JobQueue::new();

                for i in 0..100 {
                    job_queue.push(sample_job(i, vec![Op::Decode], 1000 - (i * 10)), i);
                }

                let jobs: Vec<Job> = job_queue
                    .peek_cpu()
                    .iter()
                    .map(|enqueued| enqueued.job.clone())
                    .collect();
                let worker = sample_worker();
                let workers = vec![(Entity::from_raw(0), &worker)];
                let yard = sample_yard();
                let scheduler = ActiveScheduler { policy }.get_scheduler();

                b.iter(|| scheduler.pick(black_box(&yard), black_box(&jobs), black_box(&workers)))
            },
        );
    }

    group.finish();
}

fn benchmark_gpu_batching(c: &mut Criterion) {
    let mut group = c.benchmark_group("gpu_batching");
    let tunables = GpuTunables::default();

    for batch_size in [1, 2, 4, 8, 16, 32] {
        group.bench_with_input(
            BenchmarkId::new("batch", batch_size),
            &batch_size,
            |b, &batch_size| {
                b.iter(|| {
                    let mut gpu_queues = GpuBatchQueues::new();
                    {
                        let buffer = gpu_queues.get_or_create_buffer("gpu");
                        for i in 0..batch_size {
                            buffer.add_item(GpuBatchItem {
                                job_id: i,
                                op: Op::Yolo,
                                payload_sz: 256,
                                enqueue_tick: i,
                            });
                        }
                    }
                    let buffer = gpu_queues.get_or_create_buffer("gpu");
                    black_box(buffer.should_flush(black_box(&tunables), black_box(batch_size)))
                })
            },
        );
    }

    group.finish();
}

fn benchmark_black_swan_scan(c: &mut Criterion) {
    let mut group = c.benchmark_group("black_swan_scan");

    for swan_count in [1, 5, 10, 20, 50, 100] {
        group.bench_with_input(
            BenchmarkId::new("scan", swan_count),
            &swan_count,
            |b, &swan_count| {
                let mut world = World::new();
                let mut black_swan_index = BlackSwanIndex::new();

                for i in 0..swan_count {
                    black_swan_index.add_black_swan(BlackSwanDef {
                        id: format!("swan_{}", i),
                        name: format!("Swan {}", i),
                        triggers: vec![TriggerCond {
                            metric: "bandwidth_util".to_string(),
                            op: ">".to_string(),
                            value: 0.1 + (i as f32 * 0.01),
                            window_ms: 5000,
                            count_at_least: None,
                        }],
                        effects: vec![],
                        cure: None,
                        weight: 1.0,
                        cooldown_ms: 10000,
                    });
                }

                let mut kpi_buffer = KpiRingBuffer::new();
                kpi_buffer.add_bandwidth_util(0.95, 1000);

                world.insert_resource(black_swan_index);
                world.insert_resource(kpi_buffer);
                world.insert_resource(SimClock {
                    tick_scale: TickScale::RealTime,
                    now: chrono::Utc::now(),
                });
                world.insert_resource(Debts::new());

                b.iter(|| {
                    world
                        .run_system_cached(black_swan_scan_system)
                        .expect("black swan scan system");
                })
            },
        );
    }

    group.finish();
}

fn benchmark_kpi_buffer_update(c: &mut Criterion) {
    let mut group = c.benchmark_group("kpi_buffer");

    for buffer_size in [100, 500, 1000, 5000, 10000] {
        group.bench_with_input(
            BenchmarkId::new("update", buffer_size),
            &buffer_size,
            |b, &buffer_size| {
                let mut world = World::new();
                let mut kpi_buffer = KpiRingBuffer::new();

                for i in 0..buffer_size {
                    kpi_buffer.add_bandwidth_util(i as f32 * 0.1, i as u64);
                }

                world.insert_resource(kpi_buffer);
                world.insert_resource(sample_colony());
                world.insert_resource(SimClock {
                    tick_scale: TickScale::RealTime,
                    now: chrono::Utc::now(),
                });

                b.iter(|| {
                    world
                        .run_system_cached(update_kpi_buffer_system)
                        .expect("kpi buffer system");
                })
            },
        );
    }

    group.finish();
}

fn benchmark_wasm_execution(c: &mut Criterion) {
    let mut group = c.benchmark_group("wasm_execution");

    for fuel_limit in [1000, 10000, 100000, 1000000] {
        group.bench_with_input(
            BenchmarkId::new("fuel", fuel_limit),
            &fuel_limit,
            |b, &fuel_limit| {
                let mut wasm_host = WasmHost::new();
                wasm_host.execution_env.fuel_limit = fuel_limit;

                b.iter(|| {
                    wasm_host.execute_op(
                        black_box("test_mod"),
                        black_box(&WasmOpSpec {
                            name: "test_op".to_string(),
                            version: "0.1.0".to_string(),
                            cost_hint_ms: 1,
                            work_units_hint: 1.0,
                            vram_hint_mb: 0.0,
                            bandwidth_hint_mb: 0.0,
                            description: None,
                        }),
                        black_box(&[1, 2, 3, 4]),
                    )
                })
            },
        );
    }

    group.finish();
}

fn benchmark_lua_execution(c: &mut Criterion) {
    let mut group = c.benchmark_group("lua_execution");

    for instruction_budget in [1000, 10000, 100000, 200000] {
        group.bench_with_input(
            BenchmarkId::new("instructions", instruction_budget),
            &instruction_budget,
            |b, &instruction_budget| {
                let mut lua_host = LuaHost::new();
                lua_host.execution_env.instruction_budget = instruction_budget;
                lua_host
                    .load_script("test_mod", "on_tick", "return function() end".to_string())
                    .expect("load lua bench script");

                b.iter(|| lua_host.call_event_hook(black_box("test_mod"), black_box("on_tick")))
            },
        );
    }

    group.finish();
}

fn benchmark_hot_reload(c: &mut Criterion) {
    let mut group = c.benchmark_group("hot_reload");

    for mod_count in [1, 5, 10, 20] {
        group.bench_with_input(
            BenchmarkId::new("reload", mod_count),
            &mod_count,
            |b, &mod_count| {
                let mut world = World::new();
                let mut hot_reload_manager = HotReloadManager::new();
                let _mod_loader = ModLoader::new(std::path::PathBuf::from("mods"));

                for i in 0..mod_count {
                    hot_reload_manager
                        .start_shadow_world(&format!("mod_{}", i), KpiSnapshot::default())
                        .ok();
                    hot_reload_manager.shadow_world_state = None;
                }

                world.insert_resource(hot_reload_manager);

                b.iter(|| {
                    world
                        .run_system_cached(process_hot_reload_system)
                        .expect("hot reload system");
                })
            },
        );
    }

    group.finish();
}

criterion_group!(
    benches,
    benchmark_thermal_throttle,
    benchmark_corruption_field_update,
    benchmark_scheduler_policies,
    benchmark_gpu_batching,
    benchmark_black_swan_scan,
    benchmark_kpi_buffer_update,
    benchmark_wasm_execution,
    benchmark_lua_execution,
    benchmark_hot_reload
);

criterion_main!(benches);
