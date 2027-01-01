# Getting started

This page lists commands that were executed against the current source tree.
Commands that appear in older README or design notes and failed verification are
listed separately.

## Prerequisites

- Git
- A current stable Rust toolchain (`rustc` / `cargo`)
- Native libraries required by Bevy, plus Lua 5.4 development files for the
  `mlua` dependency in `colony-core`

On macOS with Homebrew, Lua 5.4 is keg-only. The local verification build used:

```bash
export PKG_CONFIG_PATH="/opt/homebrew/opt/lua@5.4/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
```

Linux CI images need the matching Lua 5.4 package for `pkg-config`.

## Clone and build

```bash
git clone https://github.com/sempervent/colony.git
cd colony
cargo build --workspace
```

That build produced these binaries in `target/debug/`:

- `colony-desktop`
- `colony-headless`
- `colony-mod`
- `xtask`

`make build` also runs `cargo build --workspace`. `make help` prints the
Makefile targets.

## Headless server

`colony-headless` has no CLI flags. Passing `--help` still starts the server.

```bash
cargo run --bin colony-headless
```

Expected log line:

```text
Headless server running on http://0.0.0.0:8080
```

From another terminal:

```bash
curl -sS http://127.0.0.1:8080/state/summary
curl -sS http://127.0.0.1:8080/clock
curl -sS -X PUT http://127.0.0.1:8080/clock/scale \
  -H "Content-Type: application/json" \
  -d '{"scale":"seconds","value":1}'
curl -sS -X POST http://127.0.0.1:8080/job \
  -H "Content-Type: application/json" \
  -d '{"pipeline":["UdpDemux","Decode","Kalman"],"qos":"Balanced","deadline_ms":50,"payload_sz":4096}'
```

Observed results on 2027-01-01:

- `GET /state/summary` returned HTTP 200 JSON. Colony fields included
  `power_cap_kw: 1000.0` and `seed: 12345`. The `workers` and `yards` arrays in
  that handler are currently hardcoded.
- `GET /clock` returned `tick_scale: "RealTime"`.
- `PUT /clock/scale` returned `{"status":"ok","scale":"seconds","value":1}` and
  a later `GET /clock` showed `{"Seconds":1}`.
- `POST /job` returned HTTP 200 with `"status":"created"` and a generated
  `job_id`. The handler builds a job object and currently does not enqueue it
  into a running ECS world.

`GET /health` returned HTTP 404. That path is absent from the router.

Session start expects a full `GameSetup` body with a nested `scenario` object. A
body of `{"scenario_id":"first_light_chill","tick_scale":"RealTime"}` returned
HTTP 422.

## Desktop application

```bash
cargo run --bin colony-desktop
```

On macOS the process logged `Creating new window Compute Colony` and stayed
running until stopped. `--help` is not a desktop CLI. Screenshot capture failed
in the documentation environment (`could not create image from display`), so
this site does not include a screenshot.

Keyboard labels in the current text UI include Space to start, P to pause, and
1/2/3 for FCFS, SJF, and EDF. See the [desktop player
notes](player-manual/desktop.md) and confirm behavior in the running window.

## Mod CLI

Build and print help from source. Crates.io installs named `colony-mod` or
`colony-mod-cli` are unverified for this repository; use the in-tree binary.

```bash
cargo build --bin colony-mod
./target/debug/colony-mod --help
./target/debug/colony-mod --version
```

Help lists `new`, `validate`, `sign`, `docs`, and `list`. Version printed
`colony-mod 1.0`.

Verified scaffold and validate:

```bash
./target/debug/colony-mod new com.example.wave3demo --output /tmp
./target/debug/colony-mod validate /tmp/com.example.wave3demo
```

`validate` exited 0 and reported that WASM op `Op_Example` was missing, which
matches the scaffold (source in `ops/example_op.rs`, no compiled WASM artifact).

`colony-mod test` is not a subcommand.

## Replay

There is no replay file in the repository. The HTTP call

```bash
curl -sS -X POST http://127.0.0.1:8080/replay/start \
  -H "Content-Type: application/json" \
  -d '{"path":"my_save"}'
```

returned `{"status":"replay_started","path":"my_save"}`. The handler currently
echoes the path. Treat replay as a stub HTTP surface plus in-core `ReplayLog`
types, not as a verified playback product. Details: [Status and
limitations](status.md).

## Commands that failed or were not verified

| Command or claim | Result |
| --- | --- |
| GitHub Releases download of `colony-desktop` | No releases on `sempervent/colony` |
| `./target/release/colony-headless --port 8080` | Binary ignores flags; port is hardcoded to 8080 |
| `./target/release/colony-headless --scenario first_light_chill` | No scenario flag |
| `./colony-desktop --check-requirements` | Desktop has no such flag |
| `GET /health` | HTTP 404 |
| `cargo test -p colony-core --lib` | Test crate failed to compile |
| Screenshot or recorded replay exhibit | No image or replay artifact available |
| Live Pages site at `https://sempervent.github.io/colony/` | GitHub 404 until this documentation workflow deploys from `main` |

## Next

Read [Status and limitations](status.md) for worker/resource dynamics and the
boundary between implemented systems and design notes.
