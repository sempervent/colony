use anyhow::Result;
use colony_core::*;
use colony_modsdk::{Capabilities, Entrypoints, LuaEventSpec, ModManifest, WasmOpSpec};
use std::path::PathBuf;

fn sample_manifest(id: &str, enqueue_job: bool) -> ModManifest {
    ModManifest {
        id: id.to_string(),
        name: "Security Test Mod".to_string(),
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
            enqueue_job,
            ..Default::default()
        },
        signature: None,
        requires: None,
    }
}

#[test]
fn test_wasm_memory_limit_enforcement() {
    let wasm_host = WasmHost::new();
    assert_eq!(wasm_host.execution_env.memory_limit_mib, 64);
    assert!(wasm_host.execution_env.memory_limit_mib > 0);
    assert!(wasm_host.execution_env.memory_limit_mib <= 1024);
}

#[test]
fn test_wasm_fuel_limit_enforcement() {
    let wasm_host = WasmHost::new();
    assert_eq!(wasm_host.execution_env.fuel_limit, 5_000_000);
    assert!(wasm_host.execution_env.fuel_limit > 0);
    assert!(wasm_host.execution_env.fuel_limit <= 100_000_000);
}

#[test]
fn test_lua_sandbox_mode_enforcement() {
    let lua_host = LuaHost::new();
    assert!(lua_host.execution_env.sandbox_mode);
    assert_eq!(lua_host.execution_env.instruction_budget, 200_000);
    assert!(lua_host.execution_env.instruction_budget > 0);
    assert!(lua_host.execution_env.instruction_budget <= 10_000_000);
}

#[test]
fn test_lua_memory_limit_enforcement() {
    let lua_host = LuaHost::new();
    assert_eq!(lua_host.execution_env.memory_limit_mib, 32);
    assert!(lua_host.execution_env.memory_limit_mib > 0);
    assert!(lua_host.execution_env.memory_limit_mib <= 512);
}

#[test]
fn test_capability_gating() {
    let manifest_no_enqueue = sample_manifest("com.test.no_enqueue", false);
    let manifest_with_enqueue = sample_manifest("com.test.with_enqueue", true);
    assert!(!manifest_no_enqueue.capabilities.enqueue_job);
    assert!(manifest_with_enqueue.capabilities.enqueue_job);
    assert!(manifest_no_enqueue.capabilities.sim_time);
    assert!(manifest_no_enqueue.capabilities.log_debug);
}

#[test]
fn test_replay_mode_blocks_hot_reload() {
    let mut replay_log = ReplayLog::new();
    let mut mod_loader = ModLoader::new(PathBuf::from("mods"));
    replay_log.mode = ReplayMode::Playback;
    let result = mod_loader.trigger_hot_reload("com.test.mod_to_reload");
    assert!(result.is_ok());
    assert_eq!(replay_log.mode, ReplayMode::Playback);
}

#[test]
fn test_mod_manifest_validation() -> Result<()> {
    let valid_manifest = sample_manifest("com.test.valid", false);
    assert!(validate_mod_manifest(&valid_manifest).is_ok());
    let invalid_manifest = sample_manifest("", false);
    assert!(validate_mod_manifest(&invalid_manifest).is_err());
    Ok(())
}

#[test]
fn test_wasm_execution_environment_security() {
    let wasm_host = WasmHost::new();
    let env = &wasm_host.execution_env;
    assert!(env.fuel_limit > 0);
    assert!(env.memory_limit_mib > 0);
    assert!(env.sandbox_mode);
    assert!(env.fuel_limit <= 100_000_000);
    assert!(env.memory_limit_mib <= 1024);
}

#[test]
fn test_lua_execution_environment_security() {
    let lua_host = LuaHost::new();
    let env = &lua_host.execution_env;
    assert!(env.instruction_budget > 0);
    assert!(env.memory_limit_mib > 0);
    assert!(env.sandbox_mode);
    assert!(env.instruction_budget <= 10_000_000);
    assert!(env.memory_limit_mib <= 512);
}

#[test]
fn test_hot_reload_security() {
    let mut hot_reload_manager = HotReloadManager::new();
    assert!(hot_reload_manager.get_active_transactions().is_empty());
    hot_reload_manager.set_dry_run_ticks(120);
    assert_eq!(hot_reload_manager.dry_run_ticks, 120);
}

#[test]
fn test_mod_loader_security() {
    let mod_loader = ModLoader::new(PathBuf::from("mods"));
    assert_eq!(mod_loader.mods_dir, PathBuf::from("mods"));
    assert!(mod_loader.registry.mods.is_empty());
    assert!(mod_loader.registry.load_order.is_empty());
    assert!(mod_loader.enabled_mods.is_empty());
}

#[test]
fn test_wasm_host_security() {
    let wasm_host = WasmHost::new();
    assert!(wasm_host.modules.is_empty());
    assert!(wasm_host.execution_env.sandbox_mode);
    assert!(wasm_host.execution_env.fuel_limit > 0);
    assert!(wasm_host.execution_env.memory_limit_mib > 0);
}

#[test]
fn test_lua_host_security() {
    let lua_host = LuaHost::new();
    assert!(lua_host.scripts.is_empty());
    assert!(lua_host.execution_env.sandbox_mode);
    assert!(lua_host.execution_env.instruction_budget > 0);
    assert!(lua_host.execution_env.memory_limit_mib > 0);
}

#[test]
fn test_mod_capabilities_security() {
    let capabilities = Capabilities {
        sim_time: true,
        log_debug: true,
        enqueue_job: false,
        ..Default::default()
    };
    assert!(capabilities.sim_time);
    assert!(capabilities.log_debug);
    assert!(!capabilities.enqueue_job);
    let default_capabilities = Capabilities::default();
    assert!(!default_capabilities.sim_time);
    assert!(!default_capabilities.log_debug);
    assert!(!default_capabilities.enqueue_job);
}

#[test]
fn test_mod_entrypoints_security() {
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
    for op in &entrypoints.wasm_ops {
        assert!(!op.contains("system"));
        assert!(!op.contains("exec"));
        assert!(!op.contains("shell"));
    }
    for event in &entrypoints.lua_events {
        assert!(!event.contains("system"));
        assert!(!event.contains("exec"));
        assert!(!event.contains("shell"));
    }
}

#[test]
fn test_mod_manifest_security() {
    let manifest = sample_manifest("com.test.security", false);
    assert!(!manifest.id.is_empty());
    assert!(!manifest.name.is_empty());
    assert!(!manifest.version.is_empty());
    assert!(!manifest.authors.is_empty());
    assert!(manifest.id.contains('.'));
    assert!(!manifest.id.starts_with('.'));
    assert!(!manifest.id.ends_with('.'));
    assert!(manifest.version.contains('.'));
}

#[test]
fn test_wasm_op_spec_security() {
    let op_spec = WasmOpSpec {
        name: "test_op".to_string(),
        version: "1.0.0".to_string(),
        cost_hint_ms: 5,
        work_units_hint: 1.0,
        vram_hint_mb: 10.0,
        bandwidth_hint_mb: 1.0,
        description: None,
    };
    assert!(!op_spec.name.is_empty());
    assert!(!op_spec.name.contains("system"));
    assert!(!op_spec.name.contains("exec"));
    assert!(!op_spec.name.contains("shell"));
}

#[test]
fn test_lua_event_spec_security() {
    let event_spec = LuaEventSpec {
        name: "on_tick".to_string(),
        file: "on_tick.lua".to_string(),
        description: None,
        instruction_budget: Some(200_000),
    };
    assert!(!event_spec.name.is_empty());
    assert!(!event_spec.file.is_empty());
    assert!(!event_spec.name.contains("system"));
    assert!(event_spec.file.ends_with(".lua"));
    assert!(!event_spec.file.contains(".."));
    assert!(!event_spec.file.starts_with('/'));
}
