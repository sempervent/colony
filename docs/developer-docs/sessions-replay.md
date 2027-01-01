# Developer Docs: Sessions & Replay

!!! warning "Documentation status"
    This chapter describes intended session and replay design plus the
    types that exist in the current tree. Playback, save/load, and
    session orchestration are unverified. Prefer
    [Status and limitations](../status.md) and
    [Getting started](../getting-started.md) for commands that were
    executed against the current tree.

This page records the current session and replay boundary. Older notes
described a complete session manager with deterministic playback. That
product behavior has not been verified.

## What the current tree actually contains

`colony-core` defines in-memory types in `crates/colony-core/src/session.rs`:

- `SessionCtl` with `running`, `fast_forward`, autosave interval, and an
  optional slot name
- `ReplayLog` with an event buffer, `ReplayMode` (`Off`, `Record`,
  `Playback`), and a bounded `max_events` value
- `ReplayEvent` variants such as `Tick`, `EnqueueJob`, `PolicyChange`,
  `TunableChange`, `SimStart`, `RitualStarted`, `EventFired`, and
  `MutationApplied`

`ColonyPlugin` inserts `ReplayLog` and `SessionCtl` resources.
`session_control_system` can append tick events while recording and can
print playback events. Those playback match arms still contain TODO
comments. `save_autosnap` and `load_snapshot` print slot names; they do
not serialize or restore a full game state.

Desktop startup previously logged `Replay events: 0`. No `.replay` or
save artifact ships in this repository.

## Headless HTTP surface

The headless server exposes stub routes:

```bash
curl -sS -X POST http://127.0.0.1:8080/replay/start \
  -H "Content-Type: application/json" \
  -d '{"path":"my_save"}'
curl -sS -X POST http://127.0.0.1:8080/replay/stop
```

On 2027-01-01, start returned
`{"path":"my_save","status":"replay_started"}`. The handler echoes the
path. The source comment says a real implementation would start replay
from that path. That response does not prove that a save was loaded or
that ticks were replayed.

A `POST /session/start` body of
`{"scenario_id":"first_light_chill","tick_scale":"RealTime"}` returned
HTTP 200 with `"status":"started"`. That acknowledgement does not prove
that a scenario file was loaded or that an ECS loop started.

## Historical design notes

Earlier manuals described pause, resume, save, load, rewind,
fast-forward, snapshotting, checksum validation, and a replay analyzer
as if those tools already shipped. Treat that material as historical
design, not as a verified command path.

No successful replay command, screenshot, or recorded playback artifact
is published here.

## Where to go next

- Executed commands: [Getting started](../getting-started.md)
- Current limitations: [Status and limitations](../status.md)
- Replay knowledge-base notes: [Deterministic
  replay](../kb/deterministic-replay.md)
