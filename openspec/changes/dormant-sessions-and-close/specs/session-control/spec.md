# Spec Delta

## Purpose

Lets the user end live Claude Code sessions from the command line, so sessions that IDE hosts leave running
can be closed without finding and killing their processes by hand.

## ADDED Requirements

### Requirement: Close a session
The system SHALL provide a `close` command that ends one live session by sending SIGTERM to its Claude Code process, waits up to 5 seconds for it to exit, and reports whether it exited. The target SHALL be given as a process id, a session-id prefix, or a project name.

#### Scenario: Close by project
- **WHEN** the user runs `claude-turzx close dataops` and exactly one live session has project `dataops` and is `idle`
- **THEN** that session's process receives SIGTERM, exits, and the command prints that it closed and exits 0

#### Scenario: Process does not exit
- **WHEN** the signalled process is still running after 5 seconds
- **THEN** the command reports that it is still running and exits non-zero, without sending a stronger signal

### Requirement: Refuse unsafe or unclear targets
The `close` command SHALL refuse, without signalling anything, a target that matches no live session or more than one, and a session that is `working` or `needs-permission` unless `--force` is given. A refusal SHALL list the candidate sessions (pid, project, state, title) and exit non-zero.

#### Scenario: Ambiguous project
- **WHEN** two live sessions have project `vbet-fe` and the user runs `claude-turzx close vbet-fe`
- **THEN** no process is signalled, both sessions are listed with their pids, and the command exits non-zero

#### Scenario: Busy session
- **WHEN** the target session is `working` and `--force` is not given
- **THEN** no process is signalled and the command says the session is working and suggests `--force`

#### Scenario: Unknown target
- **WHEN** no live session matches the target
- **THEN** the live sessions are listed and the command exits non-zero

### Requirement: Close all dormant sessions
The `close --dormant` option SHALL close every session that is currently dormant, report each result, and exit non-zero if any of them did not exit.

#### Scenario: Two forgotten sessions
- **WHEN** two sessions are dormant and one is working
- **THEN** `claude-turzx close --dormant` signals only the two dormant sessions and leaves the working one alone

### Requirement: Signal only the registered process
The `close` command SHALL signal a process only if it is the live session's registered process: the pid from the session registry, with a start time that still matches the registered one. It SHALL never signal parent or host processes.

#### Scenario: Reused pid
- **WHEN** a registry entry's pid now belongs to a different process (its start time differs)
- **THEN** the session is not treated as live and the command does not signal that pid
