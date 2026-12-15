# Proposal

## Why

IDE agent hosts keep `claude` processes alive after the user is done with them. PyCharm/GoLand Air runs each
agent under a detached `air-session host --keep-awake` (closing the tab only detaches), and Zed's
`claude-agent-acp` keeps one `claude` per thread. Each of these stays in the session registry as a live, idle
session, so the screen keeps showing cards for work that is finished and never falls back to the idle screen.
On 2026-12-15 a dataops session (Air, 4.5 h old) and a vbet-fe session (Zed) had to be killed by hand.

## What Changes

- A live session that has waited for input longer than a new `dormant_after` setting (default 60 min, `0` turns
  it off) becomes **dormant**: it leaves the session cards and the header counters and is shown only as a
  "+N dormant" line. Any new activity in it (hook event, registry status change, transcript write) makes it a
  normal session again.
- Dormant sessions do not keep the dashboard on: with only dormant sessions left, the idle screen (dimmed) is
  shown after the idle timeout, the same as when no session is live.
- `claude-turzx status` lists dormant sessions separately; `status --json` marks them.
- New command `claude-turzx close <target>` ends a live session by sending SIGTERM to its `claude` process. The
  target is a pid, a session-id prefix, or a project name; `--dormant` closes every dormant session. Sessions that
  are working or need permission are refused unless `--force` is given. An ambiguous target is refused with the
  list of matches.
- The daemon itself never signals a process; only the explicit `close` command does.

## Capabilities

### New Capabilities
- `session-control`: user-initiated actions on live Claude Code sessions from the CLI, starting with closing a
  session by pid, session id or project.

### Modified Capabilities
- `claude-activity-tracking`: new dormant classification of long-waiting live sessions; the read-only data
  access requirement now states that only the explicit close command may signal Claude processes.
- `activity-display`: dashboard layout shows a "+N dormant" line instead of cards for dormant sessions; idle mode
  treats dormant-only as no live session; configurable behavior gains `dormant_after`.

## Impact

- `crates/claude-turzx/src/tracker.rs`, `model.rs`: dormant flag/list in the snapshot.
- `crates/claude-turzx/src/render/renderer.rs`, `daemon.rs`: dormant line, idle-mode condition.
- `crates/claude-turzx/src/config.rs`: `dormant_after`.
- `crates/claude-turzx/src/main.rs` plus a new `close` module: CLI command using `libc::kill` (libc is already a
  dependency; no new crates).
- Golden PNGs for the dashboard need regenerating; README documents the setting and command.
