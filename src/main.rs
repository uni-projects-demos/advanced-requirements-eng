mod artifacts;
mod comparison;
mod compatibility;
mod config;
mod contributors;
mod coverage;
mod dashboard;
mod metadata;
mod model;
mod parsers;
mod readme;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "Comparative JUnit and Cucumber test reports.")]
struct Cli {
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Patch {
    Update,
    Fix,
    Config,
}
impl Patch {
    fn name(self) -> &'static str {
        match self {
            Self::Update => "update",
            Self::Fix => "fix",
            Self::Config => "config",
        }
    }
}

#[derive(Subcommand)]
enum Command {
    Plan,
    Collect {
        stage: String,
        out: PathBuf,
        #[arg(long, default_value = "project")]
        project: PathBuf,
    },
    Check {
        path: PathBuf,
    },
    Build {
        root: PathBuf,
        out: PathBuf,
        #[arg(long)]
        assets: Option<PathBuf>,
    },
    Readme {
        root: PathBuf,
        out: PathBuf,
    },
    Patch {
        #[arg(value_enum)]
        kind: Patch,
        project: PathBuf,
    },
}

fn main() -> Result<()> {
    let Cli {
        config: config_file,
        command,
    } = Cli::parse();
    let config_file =
        config_file.unwrap_or_else(|| config::path("REPORT_CONFIG", "config/sprints.json"));
    let load = || config::Config::load(&config_file);
    match command {
        Command::Plan => {
            println!("{}", serde_json::to_string(&load()?.matrix())?);
            Ok(())
        }
        Command::Collect {
            stage,
            out,
            project,
        } => {
            let config = load()?;
            comparison::collect(&config, config.stage(&stage)?, &project, &out)
        }
        Command::Check { path } => comparison::check(&path),
        Command::Build { root, out, assets } => comparison::build(
            &load()?,
            &root,
            &out,
            &assets.unwrap_or_else(|| config::path("REPORT_ASSETS", ".github/site")),
        ),
        Command::Readme { root, out } => readme::generate(&load()?, &root, &out),
        Command::Patch { kind, project } => compatibility::apply(kind.name(), &project),
    }
}
