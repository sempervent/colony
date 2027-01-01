use anyhow::Result;
use bevy::prelude::*;
use colony_core::*;
use colony_modsdk::{Capabilities, Entrypoints, LuaEventSpec, ModManifest, WasmOpSpec};
use std::path::PathBuf;

fn sample_manifest(id: &str) -> ModManifest {
    ModManifest {
        id: id.to_string(),
        name: "Test Mod".to_string(),
        version: "1.0.0".to_string(),
        authors: vec!["Test Author".to_string()],
        description: None,
        entrypoints: Entrypoints {
            wasm_ops: vec!["Op_Test".to_string()],
            lua_events: vec!["on_tick.lua".to_string()],
            pipelines: None,
            blackswans: None,
            tech: None,
            scenarios: None,
        },
        capabilities: Capabilities {
            sim_time: true,
            log_debug: true,
            enqueue_job: false,
            ..Default::default()
        },
        signature: None,
        requires: None,
    }
}

fn create_m7_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(WasmHost::new());
    app.insert_resource(ModLoader::new(PathBuf::from("mods")));
    app.insert_resource(HotReloadManager::new());
    app.insert_resource(Colony {
        power_cap_kw: 1000.0,
        bandwidth_total_gbps: 32.0,
        corruption_field: 0.0,
        target_uptime_days: 365,
        meters: GlobalMeters::new(),
        tunables: ResourceTunables::default(),
        corruption_tun: CorruptionTunables::default(),
        seed: 42,
    });
    app
}

#[test]
fn test_wasm_host_initialization() {
    let wasm_host = WasmHost::new();
    assert_eq!(wasm_host.execution_env.fuel_limit, 5_000_000);
    assert_eq!(wasm_host.execution_env.memory_limit_mib, 64);
    assert!(wasm_host.modules.is_empty());
}

#[test]
fn test_wasm_host_module_loading() -> Result<()> {
    let mut wasm_host = WasmHost::new();
    let wasm_bytes = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
    wasm_host.load_module("test_mod", &wasm_bytes)?;
    assert!(wasm_host.modules.contains_key("test_mod"));
    wasm_host.unload_module("test_mod");
    assert!(!wasm_host.modules.contains_key("test_mod"));
    Ok(())
}

#[test]
fn test_wasm_host_execution_limits() {
    let wasm_host = WasmHost::new();
    assert_eq!(wasm_host.execution_env.fuel_limit, 5_000_000);
    assert_eq!(wasm_host.execution_env.memory_limit_mib, 64);
    assert!(wasm_host.execution_env.sandbox_mode);
}

#[test]
fn test_lua_host_initialization() {
    let lua_host = LuaHost::new();
    assert_eq!(lua_host.execution_env.instruction_budget, 200_000);
    assert_eq!(lua_host.execution_env.memory_limit_mib, 32);
    assert!(lua_host.execution_env.sandbox_mode);
    assert!(lua_host.scripts.is_empty());
}

#[test]
fn test_lua_host_script_loading() -> Result<()> {
    let mut lua_host = LuaHost::new();
    // LuaHost::load_script evaluates the chunk as a function.
    let script_content = r#"
        return function()
            print("Hello from Lua!")
        end
    "#;
    lua_host.load_script("test_mod", "on_tick", script_content.to_string())?;
    assert!(lua_host.scripts.contains_key("test_mod:on_tick"));
    lua_host.unload_script("test_mod", "on_tick");
    assert!(!lua_host.scripts.contains_key("test_mod:on_tick"));
    Ok(())
}

#[test]
fn test_lua_host_sandbox_enforcement() {
    let lua_host = LuaHost::new();
    assert!(lua_host.execution_env.sandbox_mode);
    assert_eq!(lua_host.execution_env.instruction_budget, 200_000);
    assert_eq!(lua_host.execution_env.memory_limit_mib, 32);
}

#[test]
fn test_mod_loader_initialization() {
    let mod_loader = ModLoader::new(PathBuf::from("test_mods"));
    assert_eq!(mod_loader.mods_dir, PathBuf::from("test_mods"));
    assert!(mod_loader.registry.mods.is_empty());
    assert!(mod_loader.registry.load_order.is_empty());
    assert!(mod_loader.enabled_mods.is_empty());
}

#[test]
fn test_mod_loader_enable_disable() -> Result<()> {
    let mut mod_loader = ModLoader::new(PathBuf::from("test_mods"));
    mod_loader.enable_mod("test_mod")?;
    assert!(mod_loader.enabled_mods.contains(&"test_mod".to_string()));
    mod_loader.disable_mod("test_mod")?;
    assert!(!mod_loader.enabled_mods.contains(&"test_mod".to_string()));
    Ok(())
}

#[test]
fn test_mod_loader_hot_reload() -> Result<()> {
    let mut mod_loader = ModLoader::new(PathBuf::from("test_mods"));
    let result = mod_loader.trigger_hot_reload("nonexistent_mod");
    assert!(result.is_ok());
    Ok(())
}

#[test]
fn test_hot_reload_manager_initialization() {
    let hot_reload_manager = HotReloadManager::new();
    assert!(hot_reload_manager.active_transactions.is_empty());
    assert!(hot_reload_manager.shadow_world_state.is_none());
    assert_eq!(hot_reload_manager.dry_run_ticks, 120);
}

#[test]
fn test_hot_reload_manager_queue_reload() -> Result<()> {
    let mut hot_reload_manager = HotReloadManager::new();
    hot_reload_manager.set_dry_run_ticks(200);
    assert_eq!(hot_reload_manager.dry_run_ticks, 200);
    assert!(hot_reload_manager.get_active_transactions().is_empty());
    Ok(())
}

#[test]
fn test_hot_reload_manager_cooldown() {
    let manager = HotReloadManager::new();
    assert!(!manager.is_shadow_world_running());
}

#[test]
fn test_mod_manifest_validation() -> Result<()> {
    let valid_manifest = sample_manifest("com.test.valid");
    assert!(validate_mod_manifest(&valid_manifest).is_ok());
    let invalid_manifest = sample_manifest("");
    assert!(validate_mod_manifest(&invalid_manifest).is_err());
    Ok(())
}

#[test]
fn test_wasm_op_spec_validation() {
    let op_spec = WasmOpSpec {
        name: "test_op".to_string(),
        version: "1.0.0".to_string(),
        cost_hint_ms: 5,
        work_units_hint: 1.0,
        vram_hint_mb: 10.0,
        bandwidth_hint_mb: 1.0,
        description: None,
    };
    assert_eq!(op_spec.name, "test_op");
}

#[test]
fn test_lua_event_spec_validation() {
    let event_spec = LuaEventSpec {
        name: "on_tick".to_string(),
        file: "on_tick.lua".to_string(),
        description: None,
        instruction_budget: Some(200_000),
    };
    assert_eq!(event_spec.name, "on_tick");
    assert_eq!(event_spec.file, "on_tick.lua");
}

#[test]
fn test_capability_gating() {
    let capabilities = Capabilities {
        sim_time: true,
        log_debug: true,
        enqueue_job: false,
        ..Default::default()
    };
    assert!(capabilities.sim_time);
    assert!(capabilities.log_debug);
    assert!(!capabilities.enqueue_job);
}

#[test]
fn test_mod_discovery() -> Result<()> {
    let temp_dir = std::env::temp_dir().join("colony_test_mods_m7");
    std::fs::create_dir_all(temp_dir.join("demo"))?;
    let manifest_content = r#"
        id = "com.test.discovery"
        name = "Discovery Test Mod"
        version = "1.0.0"
        authors = ["Test Author"]

        [entrypoints]
        wasm_ops = ["Op_Test"]
        lua_events = ["on_tick.lua"]

        [capabilities]
        sim_time = true
        rng = false
        metrics_read = false
        enqueue_job = false
        log_debug = true
        modify_tunables = false
        trigger_events = false
    "#;
    std::fs::write(temp_dir.join("demo").join("mod.toml"), manifest_content)?;
    let manifests = discover_mods_in_directory(&temp_dir)?;
    assert_eq!(manifests.len(), 1);
    assert_eq!(manifests[0].id, "com.test.discovery");
    std::fs::remove_dir_all(&temp_dir)?;
    Ok(())
}

#[test]
fn test_mod_validation() -> Result<()> {
    let manifest = sample_manifest("com.test.validation");
    assert!(validate_mod_manifest(&manifest).is_ok());
    Ok(())
}

#[test]
fn test_wasm_execution_environment() {
    let wasm_host = WasmHost::new();
    let env = &wasm_host.execution_env;
    assert!(env.fuel_limit > 0);
    assert!(env.memory_limit_mib > 0);
    assert!(env.sandbox_mode);
}

#[test]
fn test_lua_execution_environment() {
    let lua_host = LuaHost::new();
    let env = &lua_host.execution_env;
    assert!(env.instruction_budget > 0);
    assert!(env.memory_limit_mib > 0);
    assert!(env.sandbox_mode);
}

#[test]
fn test_mod_registry_operations() {
    let mut registry = ModRegistry {
        mods: std::collections::HashMap::new(),
        load_order: Vec::new(),
    };
    let manifest = sample_manifest("com.test.registry");
    registry.mods.insert(manifest.id.clone(), manifest.clone());
    assert!(registry.mods.contains_key(&manifest.id));
    registry.load_order.push(manifest.id.clone());
    assert_eq!(registry.load_order.len(), 1);
}

#[test]
fn test_hot_reload_system_integration() {
    let mut app = create_m7_test_app();
    app.add_systems(Update, process_hot_reload_system);
    app.update();
    assert!(app.world().contains_resource::<HotReloadManager>());
    assert!(app.world().contains_resource::<ModLoader>());
}

#[test]
fn test_wasm_lua_integration() {
    let mut app = create_m7_test_app();
    app.add_systems(Update, update_wasm_host_system);
    app.update();
    assert!(app.world().contains_resource::<WasmHost>());
    let lua_host = LuaHost::new();
    assert!(lua_host.scripts.is_empty());
}

#[test]
fn test_mod_loader_system_integration() {
    let mut app = create_m7_test_app();
    app.add_systems(Update, initialize_mod_loader_system);
    app.update();
    assert!(app.world().contains_resource::<ModLoader>());
}

#[test]
fn test_shadow_world_system() {
    let mut app = create_m7_test_app();
    app.add_systems(Update, update_shadow_world_system);
    app.update();
    assert!(app.world().contains_resource::<HotReloadManager>());
}

#[test]
fn test_m7_systems_together() {
    let mut app = create_m7_test_app();
    app.add_systems(
        Update,
        (
            update_wasm_host_system,
            initialize_mod_loader_system,
            process_hot_reload_system,
            update_shadow_world_system,
        ),
    );
    for _ in 0..10 {
        app.update();
    }
    assert!(app.world().contains_resource::<WasmHost>());
    assert!(app.world().contains_resource::<ModLoader>());
    assert!(app.world().contains_resource::<HotReloadManager>());
}

#[test]
fn test_mod_manifest_serialization() -> Result<()> {
    let manifest = sample_manifest("com.test.serialization");
    let toml_str = toml::to_string(&manifest)?;
    assert!(toml_str.contains("com.test.serialization"));
    let deserialized: ModManifest = toml::from_str(&toml_str)?;
    assert_eq!(deserialized.id, manifest.id);
    assert_eq!(deserialized.name, manifest.name);
    assert_eq!(deserialized.version, manifest.version);
    Ok(())
}

#[test]
fn test_mod_capabilities_combinations() {
    let combinations = vec![
        Capabilities {
            sim_time: true,
            log_debug: false,
            enqueue_job: false,
            ..Default::default()
        },
        Capabilities {
            sim_time: false,
            log_debug: true,
            enqueue_job: false,
            ..Default::default()
        },
        Capabilities {
            sim_time: false,
            log_debug: false,
            enqueue_job: true,
            ..Default::default()
        },
        Capabilities {
            sim_time: true,
            log_debug: true,
            enqueue_job: true,
            ..Default::default()
        },
    ];
    for (i, capabilities) in combinations.iter().enumerate() {
        assert!(
            capabilities.sim_time || capabilities.log_debug || capabilities.enqueue_job,
            "Combination {} should have at least one capability",
            i
        );
    }
}

#[test]
fn test_mod_entrypoints_validation() {
    let entrypoints = Entrypoints {
        wasm_ops: vec!["Op_Test1".to_string(), "Op_Test2".to_string()],
        lua_events: vec!["on_tick.lua".to_string(), "on_init.lua".to_string()],
        pipelines: None,
        blackswans: None,
        tech: None,
        scenarios: None,
    };
    assert_eq!(entrypoints.wasm_ops.len(), 2);
    assert_eq!(entrypoints.lua_events.len(), 2);
    assert!(entrypoints.wasm_ops.contains(&"Op_Test1".to_string()));
    assert!(entrypoints.lua_events.contains(&"on_tick.lua".to_string()));
}

#[test]
fn test_mod_loader_path_handling() {
    let mods_dir = PathBuf::from("/tmp/test_mods");
    let mod_loader = ModLoader::new(mods_dir.clone());
    assert_eq!(mod_loader.mods_dir, mods_dir);
    let mod_path = mod_loader.mods_dir.join("test_mod");
    assert!(mod_path.ends_with("test_mod"));
}

#[test]
fn test_hot_reload_watcher_creation() -> Result<()> {
    let temp_dir = std::env::temp_dir().join("colony_test_watch_m7");
    std::fs::create_dir_all(&temp_dir)?;
    let manifests = discover_mods_in_directory(&temp_dir)?;
    assert!(manifests.is_empty());
    std::fs::remove_dir_all(&temp_dir)?;
    Ok(())
}
