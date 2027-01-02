# Compute Colony

Compute Colony is a Rust simulation of a computational colony: workers,
workyards, jobs, and shared resources such as power, heat, bandwidth, and
corruption. The repository is
[`sempervent/colony`](https://github.com/sempervent/colony). Source builds
produce a Bevy desktop binary and an Axum headless HTTP server.

This site is the public documentation for that repository. Start with the
verified command path, then read the status notes before treating later chapters
as a complete product manual.

## Verified command path

These commands were checked against the current tree on 2027-01-01. The headless
server listens on port 8080 and does not accept `--help`, `--port`, or
`--scenario`.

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

`GET /state/summary` returns JSON with `clock`, `colony`, `workers`, and
`yards`. `PUT /clock/scale` updates the in-memory clock. Full transcript notes
and extra commands are on [Getting started](getting-started.md).

The desktop binary is:

```bash
cargo run --bin colony-desktop
```

On macOS that process created a Bevy window titled `Compute Colony`. This
documentation environment could not capture a screenshot. No screenshot is
published here.

## What the simulation models

The Bevy/`colony-core` loop keeps workers in yards and advances shared meters
each update:

- **Workers** have CPU, GPU, and I/O skills, a state (`Idle`, `Queued`,
  `Running`, `Blocked`, `Recovering`), and per-worker corruption.
- **Workyards** track heat, heat cap, power draw, and a bandwidth share. Startup
  currently spawns one CPU array and one GPU farm.
- **Power** sums yard draw, applies debt multipliers, and scales dispatch when
  draw exceeds the cap.
- **Heat** rises with yard workload and decays toward a floor of 20°C. Thermal
  throttle starts after a configurable knee of heat cap.
- **Bandwidth** utilization is derived from I/O gigabits this tick over the
  colony bandwidth total. Latency grows after utilization passes 0.7.
- **Corruption** decays each tick and rises with heat fraction, bandwidth
  utilization, and queue starvation. Idle workers recover faster.

Those dynamics live in `colony-core`. Read [Status and limitations](status.md)
before using the HTTP metrics as live telemetry: several headless routes
currently return canned JSON.

## Implemented in this tree

| Surface | What exists in source |
| --- | --- |
| Workspace crates | `colony-core`, `colony-io`, `colony-sim`, `colony-desktop`, `colony-headless`, `colony-mod`, `colony-mod-cli`, `colony-modsdk`, `colony-content`, `xtask` |
| Desktop | `colony-desktop` Bevy app with a text UI and keyboard controls |
| Headless | `colony-headless` Axum server bound to `0.0.0.0:8080` |
| Core simulation | Jobs, schedulers, thermal/power/bandwidth/corruption systems, GPU dispatch, research/debts/black-swan types |
| Content files | `crates/colony-content/scenarios.toml` and `pipelines.toml` |
| Mod CLI | `colony-mod` with `new`, `validate`, `sign`, `docs`, and `list` |

## Design notes and incomplete surfaces

Later pages still describe a fuller game, including hot reload, Lua event
execution, crates.io installs, GitHub Releases, Discord, and a complete replay
product. Treat those chapters as historical design notes unless [Status and
limitations](status.md) marks the command as verified.

Notable gaps observed in this tree:

- There are no GitHub Releases.
- `colony-core` currently comments out Lua host, mod loader, and hot-reload
  systems.
- Headless replay, session, GPU metrics, and several other routes acknowledge
  the request and return stub payloads.
- `cargo test -p colony-core --lib` passed 75 tests on the verification host.

## Documentation map

- [Getting started](getting-started.md): clone, build, headless curl path,
  desktop launch, mod CLI help
- [Status and limitations](status.md): implemented features, stub HTTP behavior,
  replay, worker/resource details
- [Player manual](player-manual/basics.md): intended player-facing concepts
- [Developer docs](developer-docs/architecture.md): architecture notes
- [Modding](modding/intro.md): mod layout and CLI notes
- [License](license.md): MIT, matching the repository `LICENSE` file

Repository:
[https://github.com/sempervent/colony](https://github.com/sempervent/colony)
