# Knowledge Base: Deterministic Replay

!!! warning "Documentation status"
    This article records the current replay boundary. Deterministic
    record and playback have not been verified on this tree. Prefer
    [Status and limitations](../status.md) and
    [Getting started](../getting-started.md) for commands that were
    executed.

This page does not provide a verified how-to for recording or playing
back a Colony session. Older knowledge-base notes described a complete
replay product. That guidance is historical until a replay file can be
recorded and played back from this repository.

## Current evidence

Verified or inspected facts:

- `colony-core` contains `ReplayLog`, `ReplayEvent`, and `ReplayMode`
- desktop startup logged `Replay events: 0`
- the repository ships no `.replay` file
- headless `POST /replay/start` echoes a path and returns
  `"status":"replay_started"`
- the headless handler comments that a real implementation would start
  replay from the given path
- playback match arms in `session_control_system` still print TODO
  messages rather than restoring simulation state

Those facts support treating replay as an in-core type plus a stub HTTP
surface. They do not support claiming identical playback, checksum
validation, or a shareable session archive.

## Unverified historical claims

The following items appeared in earlier manuals and remain unverified:

- recording a complete simulation session
- playing a recording back exactly
- using replay to debug, profile, or share a run
- snapshot intervals, checksum comparison, and a replay analyzer CLI

Do not treat sample recorder or player types from those notes as public
APIs of the current binaries.

## How to check the stub

Start the headless server with the verified command path, then send the
documented stub request listed on
[Status and limitations](../status.md). Interpret a
`replay_started` JSON body as an acknowledgement only.

## Related pages

- [Sessions and replay developer notes](../developer-docs/sessions-replay.md)
- [Getting started](../getting-started.md)
- [Status and limitations](../status.md)
