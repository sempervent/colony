# Getting started

This page lists commands that were executed against the current source tree.
Commands that appear in older README or design notes and failed verification are
listed separately.

## Prerequisites

- Git
- A current stable Rust toolchain (`rustc` / `cargo`)
- A C compiler. `colony-core` builds Lua 5.4 from the vendored `mlua`
  sources.
- Native libraries required by Bevy. Ubuntu CI jobs install `pkg-config`,
  `libasound2-dev`, `libudev-dev`, and `liblua5.4-dev`.
- Linux `winit` needs a windowing backend. The workspace Bevy dependency
  enables the `x11` feature because `bevy_winit` builds `winit` with default
  features off. The `x11` backend loads X11 at runtime; the 2027-01-01 Docker
  compile of `cargo test -p colony-headless --test e2e_integration --no-run`
  succeeded with the same Ubuntu packages listed above.

The 2027-01-01 follow-up build on macOS succeeded without a Homebrew Lua
`PKG_CONFIG_PATH`. Linux compile logs first failed on `alsa.pc`, then on
`libudev.pc`. A later package-only headless test compile failed because
`winit` had neither the `x11` nor `wayland` feature enabled.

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

`GET /health` returned HTTP 200 JSON with `"status":"healthy"` and
`"version":"0.1.0"`.

A `POST /session/start` body of
`{"scenario_id":"first_light_chill","tick_scale":"RealTime"}` returned HTTP 200
with `"status":"started"`. The handler records those fields. It currently does
not load a scenario file or start an ECS loop.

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

## Public documentation site

The published site is
[https://sempervent.github.io/colony/](https://sempervent.github.io/colony/).

```bash
curl -sS -o /dev/null -w '%{http_code}\n' \
  https://sempervent.github.io/colony/
curl -sS -o /dev/null -w '%{http_code}\n' \
  https://sempervent.github.io/colony/getting-started/
curl -sS -o /dev/null -w '%{http_code}\n' \
  https://sempervent.github.io/colony/status/
```

On 2027-01-01, after the documentation workflow deployed from `main`,
those URLs and the sitemap returned HTTP 200. Replay playback remains
unverified.

## Commands that failed or were not verified

| Command or claim | Result |
| --- | --- |
| GitHub Releases download of `colony-desktop` | No releases on `sempervent/colony` |
| `./target/release/colony-headless --port 8080` | Binary ignores flags; port is hardcoded to 8080 |
| `./target/release/colony-headless --scenario first_light_chill` | No scenario flag |
| `./colony-desktop --check-requirements` | Desktop has no such flag |
| Screenshot or recorded replay exhibit | No image or replay artifact available |

## Next

Read [Status and limitations](status.md) for worker/resource dynamics and the
boundary between implemented systems and design notes.
