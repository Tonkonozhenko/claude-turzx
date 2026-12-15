# Design

## Context

`Tracker::snapshot` builds `ActivitySnapshot.live` from every registry entry whose pid is alive and whose start
time still matches (`registry::is_alive`). A `waiting-input` session already turns `idle` after
`session_idle_threshold` (30 min), but it keeps its card. `blink::is_idle` switches to the idle screen only when
`snap.live` is empty and nothing ended within `idle_timeout`, so one forgotten IDE session keeps the dashboard
lit for as long as the IDE runs.

Seen on 2026-12-15:
- Air: `air-session host --keep-awake` sits under `systemd --user`, not under PyCharm. An `air-session run`
  client attaches to it, and closing the tab leaves the host and `claude` running.
- Zed: `claude-agent-acp` keeps `claude` running with its stdin on a socket.
- In both cases SIGTERM to the `claude` pid ended it cleanly. Air's host logged `code: 0` and exited, and the
  registry file disappeared.

## Goals / Non-Goals

**Goals:**
- Forgotten sessions stop taking card slots and stop blocking the idle screen, with no action from the user.
- One command closes them on purpose.

**Non-Goals:**
- Detecting IDE-specific "detached" states (Air client attached or not, Zed thread open or not). These are
  undocumented internals, and each would cover only one host.
- Killing anything automatically, or escalating to SIGKILL.
- Tidying up the IDE's own host processes (`air-session`, `claude-agent-acp`). Each one exits or respawns as its
  IDE decides.

## Decisions

**Dormant is a time rule on the waiting state, kept separate from `live`.**
- The snapshot gets `dormant: Vec<Session>`. `live` keeps only the non-dormant sessions, so `blink::is_idle`,
  the header counters, attention, card layout and sorting need no change.
- Rule: the state is `WaitingInput` or `Idle` and `now - state_since > dormant_after`. `state_since` already
  moves on every hook signal and registry status change, so any activity resets it, and a resumed session
  comes back with no extra bookkeeping.
- `NeedsPermission` and `Working` (including background tasks) are never dormant.
- Alternative considered: hiding sessions by last transcript write time. Rejected: a session waiting on the
  user writes nothing, so a short wait would look the same as a forgotten one. The state clock is the signal
  we already trust.

**Default `dormant_after` = 60 min, `0` = off.** It is longer than `session_idle_threshold` (30 min), so a
session first shows IDLE on its card and only later collapses. The setting is not forced to exceed the
threshold. A smaller value is allowed and simply collapses `waiting-input` sessions sooner.

**Renderer: the dormant line takes the last line of the session area.**
- Cards view: when cards plus the line fit, the line goes below the last card. When they don't, the
  compact-list overflow path is used.
- Compact view: the overflow text becomes `+N more · M dormant`, or just `+M dormant` when there is no overflow
  and a free slot exists.
- Only that text region changes, so the dirty-rect cost is one short strip.
- No dormant sessions means the frame is pixel-identical to today's, so the existing golden PNGs stay valid. One
  new golden is added for the dormant case.

**`close` is a plain CLI subcommand, run outside the daemon.**
- It builds the same snapshot as `status` (`Tracker` plus registry plus events) and matches the target in this
  order: a numeric value equal to a live pid, a session-id prefix of 4 or more characters, then an exact
  project name.
- It sends `libc::kill(pid, SIGTERM)` and polls `registry::is_alive(pid, proc_start)` every 100 ms for up to 5 s.
- Re-checking `is_alive` with the registered start time right before `kill` closes the pid-reuse window.
- `--force` allows `working` and `needs-permission`. `--dormant` takes the dormant list as targets.
- Alternative considered: a daemon IPC call. Rejected: the daemon would need a control socket, and the read-only
  rule wants the daemon kept passive.
- Alternative considered: a SIGKILL fallback. Rejected: SIGTERM was enough in every case seen, and SIGKILL would
  skip Claude's own shutdown, which writes `cost-state`.

**`status` output:** dormant sessions are printed after the live ones, with the state column `dormant`.
`status --json` gets the new `dormant` array, which is additive.

## Risks / Trade-offs

- [A session the user is about to return to is collapsed] → It returns on the first prompt. Its wait time stays
  visible in `status`, and `dormant_after` is configurable.
- [A long `AskUserQuestion` left open becomes dormant] → Accepted. It already turns IDLE after 30 min today, and
  it is waiting-input, not a permission request.
- [`close` by project name hits the wrong session] → Only an exact, unique match is accepted, busy sessions need
  `--force`, and the command echoes the pid and title it closed.
- [Signalling a process under another host's supervision] → SIGTERM goes only to the registered `claude` pid.
  Air and Zed hosts were seen to handle the child exit cleanly.
