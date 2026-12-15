# Spec Delta

## ADDED Requirements

### Requirement: Dormant sessions
The system SHALL mark a live session as dormant when its state is `waiting-input` or `idle` and it has stayed in that state longer than the configured dormant threshold (default 60 minutes; 0 turns dormancy off). Dormant sessions SHALL be exposed separately from the other live sessions and SHALL NOT count as working or as needing attention.

#### Scenario: Forgotten IDE session
- **WHEN** a session hosted by an IDE has been `idle` for 4 hours and its process is still alive
- **THEN** the activity model lists it as dormant, not among the live sessions, and the attention count does not include it

#### Scenario: Activity wakes a dormant session
- **WHEN** a dormant session receives a hook event or its registry status becomes `busy`
- **THEN** it is a normal live session again in the next snapshot, with its new state

#### Scenario: Dormancy turned off
- **WHEN** the dormant threshold is configured as 0
- **THEN** no session is ever marked dormant

#### Scenario: Permission prompts are never dormant
- **WHEN** a session has been `needs-permission` for longer than the dormant threshold
- **THEN** it stays a live session that needs attention

#### Scenario: Dormant session exits
- **WHEN** the process of a dormant session exits
- **THEN** it moves to recent history like any other ended session

## MODIFIED Requirements

### Requirement: Read-only, local-only data access
The system SHALL NOT modify Claude Code's session registry or transcripts, and SHALL NOT send any activity data off the machine. Transcript message content (prompts, responses, tool inputs) SHALL NOT be shown or stored. Titles, names and numeric metadata are the only allowed outputs. The daemon SHALL NOT signal or otherwise act on Claude Code processes; only the explicit, user-run close command (see session-control) may do so.

#### Scenario: Transcript privacy
- **WHEN** a transcript contains user prompts and tool output
- **THEN** none of that text appears on the screen or in the daemon's state or logs

#### Scenario: Daemon leaves dormant sessions running
- **WHEN** a session has been dormant for a day
- **THEN** the daemon has not sent its process any signal and the process is still running
