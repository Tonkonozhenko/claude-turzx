# Tasks

## 1. Dormant classification

- [x] 1.1 Add `dormant_after` (seconds, default 3600, 0 = off) to `Config` and its TOML parsing; verify with a
      config unit test that the default, a custom value and `0` load as expected
- [x] 1.2 Add `dormant: Vec<Session>` to `ActivitySnapshot` (serialised, sorted like `live`) and split it off in
      `Tracker::snapshot` by the rule in design.md; set `tracker.dormant_after` from config in `daemon::build`
      and `status`; verify with tracker tests for: idle past threshold → dormant, needs-permission past
      threshold stays live, a newer hook event makes it live again, `0` disables, a dormant session whose
      process exits moves to recent
- [x] 1.3 Verify `blink::is_idle` returns true with only dormant sessions and nothing recently ended (unit test
      in `blink.rs`), and that the daemon wakes when a dormant session gets a prompt (extend the daemon test
      next to `idle_and_wake_on_new_session`)

## 2. Display

- [x] 2.1 Render the dormant line in `renderer.rs`: below the cards when it fits, otherwise merged into the
      compact list's last slot as `+N more · M dormant`; verify with renderer tests for both layouts
- [x] 2.2 Add a dormant scenario to the demo renders and a golden PNG for it (`UPDATE_GOLDEN=1`), review the
      image; verify the existing goldens are unchanged (`cargo test --locked` passes without updating them)
- [x] 2.3 Show dormant sessions in `claude-turzx status` (state column `dormant`, after live ones); verify by
      running `cargo run --locked -- status` and `status --json | jq '.dormant'` against the live registry

## 3. close command

- [x] 3.1 Add a `close` module: target matching (pid, session-id prefix ≥ 4 chars, exact project), refusal
      rules (none/ambiguous/busy without `--force`), candidate listing; verify with unit tests over a fake
      snapshot for each match and refusal case
- [x] 3.2 Implement signalling: re-check `registry::is_alive(pid, proc_start)`, `libc::kill(SIGTERM)`, poll
      100 ms up to 5 s, report closed / still running with exit codes; verify with a test that spawns a
      `sleep` child as the target and asserts it is gone, and one with a mismatched start time asserting no
      signal is sent
- [x] 3.3 Wire `Cmd::Close { target, force, dormant }` in `main.rs` (target and `--dormant` mutually exclusive);
      verify `claude-turzx close --help` and a manual run against a throwaway `claude` session started in a
      scratch directory

## 4. Docs and checks

- [x] 4.1 Document `dormant_after` and `claude-turzx close` in README.md (config table and usage), and add the
      Air/Zed host behaviour to the "Facts not obvious from the code" section of CLAUDE.md; verify the README
      config example parses with the new key
- [x] 4.2 Run `pre-commit run --all-files` and `cargo test --locked`; both pass
- [ ] 4.3 Reinstall and restart the daemon (`cargo install --locked --path crates/claude-turzx && systemctl
      --user restart claude-turzx`) and confirm on the screen that a session left idle past `dormant_after`
      collapses to the dormant line

## Workflow follow-up

- Archive the change after review and sync the delta specs into `openspec/specs/`.
