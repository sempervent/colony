# Status and limitations

This page records what the current `sempervent/colony` tree implements, how
workers and resources interact in `colony-core`, and which published behaviors
are stubs or design notes.

Verification date: 2027-01-01. Host for command checks: macOS with Rust 1.99.1.
Pages URL `https://sempervent.github.io/colony/` returned GitHub 404 before this
documentation change; live publication depends on the Pages workflow after merge
to `main`.

## Worker and resource dynamics

`ColonyPlugin` in `colony-core` inserts colony resources and runs update systems
for time, power/bandwidth, heat, corruption, dispatch, GPU dispatch,
maintenance, faults, debts, black swans, mutations, research, SLA/win-loss,
session control, and the WASM host.

### Startup colony

Desktop and core startup currently create:

- one CPU array yard: 4 slots, heat 20 / cap 100, 200 kW draw
- one GPU farm: 2 slots, heat 25 / cap 85, 300 kW draw
- four CPU workers and two GPU workers
- five sample jobs covering UDP, HTTP, CAN, and GPU pipelines

Default colony caps in the plugin are 1000 kW power and 32 Gbps bandwidth, seed
42. The headless process constructs a separate in-memory `Colony` with bandwidth
total 1.0 Gbps and seed 12345, then serves a hardcoded worker/yard summary.

### Power and dispatch

Each tick, `power_bandwidth_system` sums yard `power_draw_kw`, multiplies by
active debt power multipliers, and writes `colony.meters.power_draw_kw`. If draw
exceeds `power_cap_kw`, `DispatchScale` becomes `cap / draw`. Otherwise the
scale stays 1.0. Dispatch uses that scale when assigning idle workers.

### Heat and throttle

`heat_system` adds `workload * heat_generated_per_unit` plus debt heat, then
subtracts `heat_decay_per_tick`, with a floor of 20°C. Default tunables: decay
1.5°C per tick, generation 0.02°C per work unit, throttle knee 0.85 of heat cap,
minimum throttle 0.4. `thermal_throttle` returns 1.0 below the knee and
otherwise `clamp(cap / heat, floor, 1.0)`.

### Bandwidth

Bandwidth utilization is I/O gigabits accumulated this tick divided by
`bandwidth_total_gbps`, clamped to 0..1. `bandwidth_latency_multiplier` stays
1.0 through utilization 0.7, then grows with the configured tail exponent
(default 2.2).

### Corruption

Global corruption decays, then rises with heat fraction, bandwidth utilization,
and average queue starvation. Worker corruption decays faster while idle
(recovery boost) and rises with heat and bandwidth stress. Fault kinds in the
type system include transient, data skew, sticky config, queue drop, thermal,
power, corruption, network, and hardware.

### Time

`TickScale` supports real time (16 ms steps), seconds, days, and years (years
capped at 10 in the duration helper). Headless `PUT /clock/scale` accepts
`realtime`, `seconds`, `days`, and `years`.

## Desktop versus headless

| Concern | Desktop (`colony-desktop`) | Headless (`colony-headless`) |
| --- | --- | --- |
| Runtime | Bevy window, `ColonyPlugin` | Tokio + Axum, in-memory clock and colony structs |
| Simulation loop | ECS systems registered by the plugin | HTTP handlers; many routes do not drive the ECS loop |
| Summary data | UI reads Bevy resources | `GET /state/summary` returns hardcoded workers and yards |
| Metrics | On-screen text from colony resources | Several `/metrics/*` routes return canned JSON |
| Save | Legacy save helpers exist in `main.rs`; the live UI path uses keyboard controls | `POST /save/manual` returns a stub acknowledgement |
| Replay | Startup log printed `Replay events: 0` | `POST /replay/start` echoes the path |

The two binaries share types from `colony-core`. They do not currently present
the same live simulation state.

## Replay

`colony-core` defines `ReplayLog`, `ReplayEvent`, and `ReplayMode` (`Off`,
`Record`, `Playback`). Desktop startup logged `Replay events: 0`. No `.replay`
or save artifact ships in the repository.

Headless replay commands:

```bash
curl -sS -X POST http://127.0.0.1:8080/replay/start \
  -H "Content-Type: application/json" \
  -d '{"path":"my_save"}'
curl -sS -X POST http://127.0.0.1:8080/replay/stop
```

On 2027-01-01, start returned `{"path":"my_save","status":"replay_started"}`.
That response does not prove that a save was loaded or that ticks were replayed.
Replay playback remains unverified.

## Modding

In-tree pieces:

- `colony-modsdk` manifest and capability types
- `colony-mod` loader/schema modules
- `colony-mod` CLI (`new`, `validate`, `sign`, `docs`, `list`)
- WASM host resource registered on the desktop plugin
- Example content TOML under `crates/colony-content/` and `mods/`

The plugin currently comments out Lua host updates, mod loader initialization,
and hot reload. Docs that describe live Lua events, hot reload, signed
marketplace installs, or crates.io installs of `colony-mod` are design notes
until those commands succeed from this repository.

CLI validation of a freshly scaffolded mod exits 0 while still reporting the
missing compiled WASM op. That is a scaffold check, not a runtime mod load
inside the game.

## Tests and CI

- `cargo build --workspace` succeeded on the verification host with vendored
  Lua 5.4. A system Lua `pkg-config` file was not required for that build.
- `cargo test -p colony-core --lib` passed 75 tests on 2027-01-01. Colony-core
  integration tests in `crates/colony-core/tests/` also passed on that host.
- `cargo test --workspace --all-features` passed on the verification host on
  2027-01-01, including `colony-io` simulator tests and headless
  `e2e_integration`. Those e2e tests start `colony-headless` if `/health` is
  not already serving.
- Linux `cargo test -p colony-headless --test e2e_integration --no-run`
  compiled in Docker after the workspace Bevy dependency enabled `x11`.
  `cargo bench --workspace --all-features` compiled and ran the updated
  `colony_benchmarks` cases on the macOS verification host.
- `.github/workflows/verify.yml` describes a large matrix (fmt, clippy `-D
  warnings`, multi-OS build, cargo-audit, cargo-deny, e2e). `deny.toml` is
  present for cargo-deny. `/metrics/summary` still includes canned metric
  fields alongside a `colony.power_draw_kw` value.
- Local `cargo audit` reported 0 vulnerabilities and 16 allowed warnings.
  `chrono` 0.4 remains unmaintained (`RUSTSEC-2026-0543`) and has no patched
  release. Replacing it would be a cross-crate rewrite, and `time` / `jiff`
  are not already in the graph. cargo-deny 0.22 treats unmaintained as a
  scope rather than a warn level, so Security Audit runs
  `cargo deny check -W unmaintained`. Unmaintained advisories warn.
  Vulnerability and yanked checks stay denied.
- Historical changelog entries for `0.9.0-rc1` describe coverage, SBOM, and
  release packaging. No matching GitHub Release exists.

## Screenshot and exhibit

No screenshot, GIF, or replay capture is included. The desktop binary opened a
window during verification; the environment could not record the display. Parent
portfolio links should use this documentation root and the GitHub repository,
and should avoid empty image or demo URLs.

## How to read the rest of this site

Chapters under Player Manual, Developer Docs, Modding, Guides, and Knowledge
Base were written as a full product manual. Keep using them as maps of intended
systems. Prefer this page and [Getting started](getting-started.md) when you
need a command that has been executed against the current tree.
