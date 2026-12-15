//! `claude-turzx`: Claude Code activity on a TURZX 3.5" USB screen.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use claude_turzx::claude::events::EventTail;
use claude_turzx::claude::registry::read_registry;
use claude_turzx::config::{self, Config};
use claude_turzx::model::{ActivitySnapshot, Session};
use claude_turzx::render::demo::render_demo;
use claude_turzx::render::format::fmt_reset;
use claude_turzx::render::renderer::RenderOptions;
use claude_turzx::render::theme;
use claude_turzx::tracker::Tracker;
use claude_turzx::{close, daemon, hook, hooks_install, input, statusline};
use turzx::Sim;

#[derive(Parser)]
#[command(
    name = "claude-turzx",
    version,
    about = "Claude Code activity on a TURZX 3.5\" USB screen"
)]
struct Cli {
    /// Debug logging.
    #[arg(short, long, global = true)]
    verbose: bool,
    /// Config file [default: $XDG_CONFIG_HOME/claude-turzx/config.toml].
    #[arg(short, long, global = true, value_name = "FILE")]
    config: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the display daemon.
    Run {
        /// No hardware: write frames to this PNG.
        #[arg(long, value_name = "PNG")]
        simulate: Option<PathBuf>,
    },
    /// Print the current activity snapshot.
    Status {
        /// Machine-readable output.
        #[arg(long)]
        json: bool,
    },
    /// End a live session: SIGTERM to its Claude Code process.
    #[command(group(clap::ArgGroup::new("which").required(true).args(["target", "dormant"])))]
    Close {
        /// Pid, session-id prefix (4+ characters) or project name.
        target: Option<String>,
        /// Close every dormant session.
        #[arg(long)]
        dormant: bool,
        /// Also close a session that is working or waiting for permission.
        #[arg(long)]
        force: bool,
    },
    /// Render screens to PNG without hardware.
    Render {
        /// Render the demo scenarios (the Figma reference).
        #[arg(long, required = true)]
        demo: bool,
        /// Output directory.
        #[arg(short, long, default_value = "out")]
        out: PathBuf,
    },
    /// Add our hooks (and the status line wrapper) to ~/.claude/settings.json.
    InstallHooks {
        /// Hook command [default: this executable + " hook"].
        #[arg(long)]
        command: Option<String>,
        /// Do not wrap the status line (no plan usage on the screen).
        #[arg(long)]
        no_statusline: bool,
    },
    /// Remove our hooks and restore the original status line.
    UninstallHooks,
    /// Claude Code hook command: records one session event from stdin (always exits 0).
    Hook,
    /// Status line wrapper: records plan usage, then runs the wrapped command.
    Statusline {
        /// The original status line command.
        #[arg(long, value_name = "CMD")]
        wrap: Option<String>,
    },
}

fn main() -> ExitCode {
    // Hot paths first: Claude Code runs these on every event and status line refresh.
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("hook") => return ExitCode::from(hook::main() as u8),
        Some("statusline") if args.get(2).is_none_or(|a| a == "--wrap") => {
            return ExitCode::from(statusline::main(&args[2..]).clamp(0, 255) as u8);
        }
        _ => {}
    }

    let cli = Cli::parse();
    env_logger::Builder::new()
        .filter_level(if cli.verbose {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Info
        })
        .parse_env("RUST_LOG")
        .format(|buf, r| writeln!(buf, "{} {}: {}", r.level(), r.target(), r.args()))
        .init();
    let cfg = match config::load(cli.config.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let res = match cli.cmd {
        Cmd::Run { simulate } => run(&cfg, simulate),
        Cmd::Status { json } => status(&cfg, json),
        Cmd::Close {
            target,
            dormant,
            force,
        } => close(&cfg, target.as_deref(), force, dormant),
        Cmd::Render { out, .. } => render(&cfg, &out),
        Cmd::InstallHooks {
            command,
            no_statusline,
        } => install_hooks(&cfg, command, no_statusline),
        Cmd::UninstallHooks => uninstall_hooks(&cfg),
        Cmd::Hook | Cmd::Statusline { .. } => unreachable!("dispatched above"),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("claude-turzx: {e}");
            ExitCode::FAILURE
        }
    }
}

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn run(cfg: &Config, simulate: Option<PathBuf>) -> Result {
    match simulate {
        Some(png) => daemon::run(daemon::build(
            cfg,
            Sim::new(theme::WIDTH, theme::HEIGHT).saving_to(png),
        ))?,
        None => daemon::run(daemon::build(cfg, daemon::hardware(cfg)))?,
    }
    Ok(())
}

/// One snapshot of the current activity, built the way the daemon builds it.
fn snapshot(cfg: &Config, now: f64) -> ActivitySnapshot {
    let mut tracker = Tracker::new(
        cfg.sessions_dir(),
        cfg.projects_dir(),
        Box::new(read_registry),
    )
    .with_limits(&cfg.limits_file)
    .with_models(cfg.models_dir());
    tracker.idle_threshold = cfg.session_idle_threshold;
    tracker.dormant_after = cfg.dormant_after;
    tracker.recent_max = cfg.recent_max;
    tracker.apply_events(&EventTail::new(&cfg.events_file, true).read());
    tracker.snapshot(now)
}

fn close(cfg: &Config, target: Option<&str>, force: bool, dormant: bool) -> Result {
    let snap = snapshot(cfg, input::wall_clock());
    let starts: HashMap<String, Option<String>> = read_registry(&cfg.sessions_dir())
        .into_iter()
        .map(|e| (e.session_id, e.proc_start))
        .collect();
    let is_dormant = |s: &Session| snap.dormant.iter().any(|d| d.session_id == s.session_id);
    let list = |sessions: &[&Session]| {
        for s in sessions {
            eprintln!("{}", close::describe(s, is_dormant(s)));
        }
    };
    let targets: Vec<&Session> = if dormant {
        if snap.dormant.is_empty() {
            println!("no dormant sessions");
            return Ok(());
        }
        snap.dormant.iter().collect()
    } else {
        let target = target.expect("clap requires a target without --dormant");
        let all: Vec<&Session> = snap.live.iter().chain(&snap.dormant).collect();
        match close::pick(&all, target) {
            close::Pick::One(s) => {
                if let Some(why) = close::refusal(s, force) {
                    return Err(why.into());
                }
                vec![s]
            }
            close::Pick::Ambiguous(found) => {
                eprintln!("{target:?} matches {} sessions:", found.len());
                list(&found);
                return Err("give a pid or a session-id prefix instead".into());
            }
            close::Pick::NotFound => {
                eprintln!("no live session matches {target:?}; live sessions:");
                list(&all);
                return Err("nothing closed".into());
            }
        }
    };
    let mut failed = 0;
    for s in targets {
        let start = starts.get(&s.session_id).cloned().flatten();
        let what = format!("{} (pid {}, {})", s.project, s.pid, s.title);
        match close::terminate(s.pid, start.as_deref(), close::EXIT_WAIT) {
            close::Outcome::Closed => println!("closed {what}"),
            outcome => {
                failed += 1;
                let why = match outcome {
                    close::Outcome::StillRunning => format!(
                        "still running {}s after SIGTERM",
                        close::EXIT_WAIT.as_secs()
                    ),
                    close::Outcome::NotRegistered => {
                        "not signalled: the pid no longer belongs to this session".into()
                    }
                    close::Outcome::NoStartTime => {
                        "not signalled: the registry has no process start time to check".into()
                    }
                    close::Outcome::Failed(e) => format!("SIGTERM failed: {e}"),
                    close::Outcome::Closed => unreachable!(),
                };
                eprintln!("{what}: {why}");
            }
        }
    }
    if failed > 0 {
        return Err(format!("{failed} session(s) not closed").into());
    }
    Ok(())
}

fn status(cfg: &Config, json: bool) -> Result {
    let now = input::wall_clock();
    let snap = snapshot(cfg, now);
    if json {
        println!("{}", serde_json::to_string_pretty(&snap)?);
        return Ok(());
    }
    let rows = snap.live.iter().map(|s| (s.state.as_str(), s));
    for (state, s) in rows.chain(snap.dormant.iter().map(|s| ("dormant", s))) {
        println!(
            "{:17} {:7.0}s  {:20} {}",
            state,
            s.elapsed(now),
            s.project,
            s.title
        );
    }
    let t = &snap.totals;
    println!(
        "today: {} sessions, {} tok, ${:.2}, +{} -{}",
        t.sessions,
        t.tokens(),
        t.cost_usd,
        t.lines_added,
        t.lines_removed
    );
    if let Some(l) = &snap.limits {
        for (label, w) in [("5h", &l.session), ("week", &l.week)] {
            if let Some(w) = w {
                let reset = fmt_reset(w.resets_at, now);
                println!(
                    "limit {label}: {:.0}% (resets {})",
                    w.used,
                    if reset.is_empty() { "?" } else { &reset }
                );
            }
        }
    }
    for r in &snap.recent {
        println!("recent: {:20} {}", r.project, r.title);
    }
    Ok(())
}

fn render(cfg: &Config, out: &std::path::Path) -> Result {
    for p in render_demo(
        out,
        RenderOptions {
            show_cost: cfg.show_cost,
            privacy: cfg.privacy,
        },
    )? {
        println!("{}", p.display());
    }
    Ok(())
}

fn settings_path(cfg: &Config) -> PathBuf {
    cfg.claude_dir.join("settings.json")
}

fn install_hooks(cfg: &Config, command: Option<String>, no_statusline: bool) -> Result {
    let command = command.unwrap_or_else(|| hooks_install::self_command("hook"));
    let wrapper = (!no_statusline).then(|| hooks_install::self_command("statusline"));
    let out = hooks_install::install(&settings_path(cfg), &command, wrapper.as_deref())?;
    if out.hooks > 0 {
        println!("updated {} hook entries -> {command}", out.hooks);
    } else {
        println!("hooks already installed");
    }
    if out.statusline {
        println!(
            "status line now records plan usage via {}",
            wrapper.unwrap_or_default()
        );
    }
    if let Some(b) = out.backup {
        println!("backup: {}", b.display());
    }
    Ok(())
}

fn uninstall_hooks(cfg: &Config) -> Result {
    let out = hooks_install::uninstall(&settings_path(cfg))?;
    println!(
        "removed {} hook entries{}",
        out.hooks,
        if out.statusline {
            ", restored status line"
        } else {
            ""
        }
    );
    if let Some(b) = out.backup {
        println!("backup: {}", b.display());
    }
    Ok(())
}
