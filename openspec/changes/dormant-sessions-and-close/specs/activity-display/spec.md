# Spec Delta

## ADDED Requirements

### Requirement: Dormant sessions line
Dormant sessions SHALL NOT get a card and SHALL NOT count in the header counters. When any exist, the session area SHALL end with a muted line "+N dormant".

#### Scenario: Dormant sessions collapsed
- **WHEN** there is 1 working session and 2 dormant sessions
- **THEN** the dashboard shows a single card for the working session, the header shows "1 working", and a line "+2 dormant" appears below the card

#### Scenario: Dormant line with overflow
- **WHEN** there are more live sessions than slots and 1 dormant session
- **THEN** the last slot shows "+N more · 1 dormant", where N counts only the live sessions not shown

## MODIFIED Requirements

### Requirement: Idle mode
When no live session exists and no session ended within the idle timeout (default 15 minutes), the system SHALL switch to a dimmed idle screen showing the clock, today's totals and the last session. Dormant sessions SHALL NOT count as live for this rule. Any new session, attention event, or dormant session becoming active again SHALL restore the dashboard and normal brightness.

#### Scenario: Enter idle
- **WHEN** the last session ended 15 minutes ago and no session is live
- **THEN** the screen shows the idle view at reduced brightness

#### Scenario: Wake on new session
- **WHEN** a new Claude Code session starts while idle
- **THEN** the dashboard is shown at normal brightness within 3 seconds

#### Scenario: Only dormant sessions left
- **WHEN** every remaining session is dormant and no session ended within the idle timeout
- **THEN** the screen shows the idle view at reduced brightness

#### Scenario: Dormant session resumes
- **WHEN** the screen is idle and the user sends a prompt in a dormant session
- **THEN** the dashboard is shown at normal brightness within 3 seconds with that session's card

### Requirement: Configurable behavior
The system SHALL read an optional user configuration file covering:
- serial port
- normal, dim and blink brightness
- screen orientation (normal or rotated 180°)
- panel colour correction (`panel_saturation`)
- idle timeout, blink resume delay and blink limit
- idle threshold for sessions
- dormant threshold for sessions (`dormant_after`, 0 = off)
- maximum recent sessions
- whether to show cost

Missing keys SHALL use defaults.

#### Scenario: Hide cost
- **WHEN** the config sets cost display off
- **THEN** no USD amounts appear on any screen

#### Scenario: Custom dormant threshold
- **WHEN** the config sets `dormant_after` to 2 hours
- **THEN** a session waiting for input for 90 minutes still has a card, and one waiting for 3 hours is shown only in the dormant line
