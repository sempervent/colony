# Compute Colony

Compute Colony is a Rust workspace that simulates a computational colony:
workers, workyards, jobs, and shared resources such as power, heat, bandwidth,
and corruption. The desktop binary uses Bevy. The headless binary uses Tokio and
Axum.

Public documentation:
[https://sempervent.github.io/colony/](https://sempervent.github.io/colony/)
Repository:
[https://github.com/sempervent/colony](https://github.com/sempervent/colony)

Read [docs/status.md](docs/status.md) for the boundary between implemented
systems and design notes. Several headless HTTP routes currently return canned
JSON. `colony-core` currently comments out Lua host updates, the mod loader, and
hot reload.

## Verified command path

These commands were executed against this tree on 2027-01-01. `colony-headless`
has no CLI flags; the listen address is `0.0.0.0:8080`.

```bash
git clone https://github.com/sempervent/colony.git
cd colony
cargo build --workspace
cargo run --bin colony-headless
```

In a second terminal:

```bash
curl -sS http://127.0.0.1:8080/state/summary
curl -sS http://127.0.0.1:8080/clock
curl -sS -X PUT http://127.0.0.1:8080/clock/scale \
  -H "Content-Type: application/json" \
  -d '{"scale":"seconds","value":1}'
```

Desktop:

```bash
cargo run --bin colony-desktop
```

On macOS the desktop process created a Bevy window titled `Compute Colony`. This
repository does not include a screenshot.

Mod CLI help, from source:

```bash
cargo build --bin colony-mod
./target/debug/colony-mod --help
```

Help lists `new`, `validate`, `sign`, `docs`, and `list`.

## Workspace

```text
crates/
  colony-core/         # ECS types, scheduling, time scaling, resource systems
  colony-io/           # I/O parsers and simulators
  colony-sim/          # thermal, corruption, and black-swan helpers
  colony-desktop/      # Bevy desktop application
  colony-headless/     # Axum HTTP server
  colony-mod/          # mod loader and schema validation
  colony-mod-cli/      # colony-mod binary
  colony-modsdk/       # mod manifest and capability types
  colony-content/      # scenario and pipeline TOML
  xtask/               # verification helper binary
```

`colony-core` registers systems for time, power and bandwidth, heat, corruption,
dispatch, GPU dispatch, maintenance, faults, debts, black swans, mutations,
research, SLA and win/loss, session control, and the WASM host.

## Headless HTTP

The router in `crates/colony-headless/src/main.rs` includes `/state/summary`,
`/clock`, `/clock/scale`, `/job`, scheduler and I/O simulator routes, metrics
routes, session/save/replay routes, and `/mods` routes.

Verified responses:

- `GET /state/summary` returns HTTP 200 JSON with `clock`, `colony`, `workers`,
  and `yards`. Worker and yard rows in that handler are currently hardcoded.
- `PUT /clock/scale` with `{"scale":"seconds","value":1}` updates the in-memory
  clock.
- `POST /job` returns `"status":"created"`. The handler currently constructs a
  job and does not enqueue it into a running ECS world.
- `POST /replay/start` echoes the requested path with
  `"status":"replay_started"`. No replay artifact ships in this repository, so
  playback is unverified.
- `GET /health` returns HTTP 200 JSON with `"status":"healthy"`.
- `POST /session/start` with
  `{"scenario_id":"first_light_chill","tick_scale":"RealTime"}` returns
  `"status":"started"`. The handler currently does not load a scenario file.

## Worker and resource dynamics

On desktop startup the plugin currently spawns one CPU array, one GPU farm, four
CPU workers, two GPU workers, and five sample jobs.

Each update:

- power draw is the sum of yard draw, scaled by debt multipliers; dispatch scale
  drops when draw exceeds the cap
- yard heat rises with workload and decays toward 20°C; throttle starts after a
  configurable knee of heat cap
- bandwidth utilization is I/O gigabits this tick over the colony bandwidth
  total; latency grows after utilization 0.7
- global and per-worker corruption decay each tick and rise with heat, bandwidth
  stress, and queue starvation

## What this README does not claim

- GitHub Releases or crates.io packages for `colony-desktop`, `colony-headless`,
  or `colony-mod`
- A published screenshot or recorded replay
- Feature-complete parity between desktop ECS state and headless JSON

Older sections of the MkDocs tree still describe a fuller game, including hot
reload and marketplace-style mod install. Use those pages as design notes unless
the status page marks a command as verified.

## Building

```bash
cargo build --workspace
```

`colony-core` depends on `mlua` with vendored Lua 5.4. The 2027-01-01
verification build did not need a system Lua `pkg-config` file. Ubuntu CI
still installs `libasound2-dev` and `libudev-dev` for Bevy.

`make help` lists Makefile targets. `cargo run -p xtask -- --help` lists
`verify`, `e2e`, `rc`, and `test`.

## License

MIT License. See [LICENSE](LICENSE).
