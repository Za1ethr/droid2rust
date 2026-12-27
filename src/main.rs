use clap::{Parser, Subcommand};
use droid2rust::*;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "droid2rust",
    version,
    about = "AI-assisted Android (Java/Kotlin) to Rust migration toolkit"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Discover an Android project and print an inventory JSON.
    Scan {
        path: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Analyze sources and write plan.json + report.md.
    Plan {
        path: PathBuf,
        #[arg(long, default_value = "droid2rust-out")]
        out: PathBuf,
    },
    /// Generate the AI context pack (tasks, rules, symbols).
    Context {
        path: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Generate a Rust workspace skeleton.
    Emit {
        path: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Run scan + plan + context + emit.
    All {
        path: PathBuf,
        #[arg(long, default_value = "droid2rust-out")]
        out: PathBuf,
    },
    /// Run `cargo check` on the generated Rust workspace and map errors to sources.
    Check {
        #[arg(long, default_value = "droid2rust-out")]
        out: PathBuf,
        #[arg(long, default_value = "cargo")]
        cargo: String,
        #[arg(long)]
        no_fail: bool,
    },
    /// Report translation progress from generated files.
    Status {
        #[arg(long, default_value = "droid2rust-out")]
        out: PathBuf,
    },
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {:#}", e);
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Scan { path, out } => {
            let inv = run_scan(&path)?;
            let json = serde_json::to_string_pretty(&inv)?;
            match out {
                Some(p) => std::fs::write(p, json)?,
                None => println!("{}", json),
            }
        }
        Command::Plan { path, out } => {
            let plan = run_plan(&path)?;
            write_plan_files(&plan, &out)?;
            println!(
                "plan: {} files (pure {} / logic {} / ui {} / platform {} / native {} / unsupported {}) -> {}",
                plan.stats.total,
                plan.stats.pure,
                plan.stats.logic,
                plan.stats.ui,
                plan.stats.platform,
                plan.stats.native,
                plan.stats.unsupported,
                out.display()
            );
        }
        Command::Context { path, out } => {
            let plan = run_plan(&path)?;
            context::write_context(&path, &plan, &out)?;
            println!("context -> {}", out.display());
        }
        Command::Emit { path, out } => {
            let plan = run_plan(&path)?;
            emit::write_rust_workspace(&path, &plan, &out)?;
            println!("rust workspace -> {}", out.display());
        }
        Command::All { path, out } => {
            let plan = run_all(&path, &out)?;
            println!(
                "done: {} files, pure {} / logic {} / ui {} / platform {} / native {} / unsupported {} -> {}",
                plan.stats.total,
                plan.stats.pure,
                plan.stats.logic,
                plan.stats.ui,
                plan.stats.platform,
                plan.stats.native,
                plan.stats.unsupported,
                out.display()
            );
        }
        Command::Check {
            out,
            cargo,
            no_fail,
        } => {
            let report = run_check(&out, &cargo)?;
            if report.success {
                println!("check ok: {}", report.workspace);
            } else {
                println!(
                    "check failed: {} error(s), see {}/check.md",
                    report.errors.len(),
                    out.display()
                );
                for e in report.errors.iter().take(10) {
                    println!(
                        "  {}:{} {}",
                        e.file.as_deref().unwrap_or("?"),
                        e.line.map(|n| n.to_string()).unwrap_or_else(|| "?".into()),
                        e.message
                    );
                }
                if !no_fail {
                    std::process::exit(1);
                }
            }
        }
        Command::Status { out } => {
            let report = run_status(&out)?;
            println!(
                "status: total {} / done {} / partial {} / todo {} / bridge {} / missing {}",
                report.total,
                report.done,
                report.partial,
                report.todo,
                report.bridge,
                report.missing
            );
            println!("wrote {}/progress.md", out.display());
        }
    }
    Ok(())
}
