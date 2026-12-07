use crate::{
    artifacts::{copy_report, read_report},
    config::{Config, Mode, Stage},
    contributors, coverage, dashboard, metadata,
    model::{Framework, Metrics, Report, State, TestStatus, artifact_name},
    parsers,
};
use anyhow::{Context, Result, bail};
use std::{env, fs, io::Write, path::Path, process::Command};

struct Execution {
    mode: Mode,
    coverage_task: String,
    exit: Option<i32>,
    duration: Option<u64>,
}

impl Execution {
    fn from_env(stage: &Stage) -> Result<Self> {
        let mode = match env::var("COMPATIBILITY_MODE").unwrap_or_default().as_str() {
            "" => stage.mode,
            "junit" => Mode::Junit,
            "legacy" => Mode::Legacy,
            "native" => Mode::Native,
            value => bail!("Unsupported compatibility mode: {value}"),
        };
        Ok(Self {
            mode,
            coverage_task: env::var("COVERAGE_TASK").unwrap_or_else(|_| "auto".into()),
            exit: env::var("TEST_EXIT")
                .ok()
                .and_then(|value| value.parse().ok()),
            duration: env::var("TEST_DURATION")
                .ok()
                .and_then(|value| value.parse().ok()),
        })
    }
}

pub fn collect(config: &Config, stage: &Stage, project: &Path, out: &Path) -> Result<()> {
    fs::create_dir_all(out)?;
    let mut report = Report::empty(&stage.id, Framework::from(stage.mode), State::SetupError);
    if env::var("CONFIG_OUTCOME").ok().as_deref() != Some("success") {
        report.state = State::ConfigurationError;
    } else {
        let execution = Execution::from_env(stage)?;
        report.test_type = Some(Framework::from(execution.mode));
        if let Some(exit) = execution.exit {
            report.exit = Some(exit);
            report.duration = execution.duration;
            report.state = if exit == 0 {
                State::ReportMissing
            } else {
                State::FailedNoReport
            };
            if let Ok(output) = Command::new("git")
                .arg("-C")
                .arg(project)
                .args(["rev-parse", "HEAD"])
                .output()
            {
                if output.status.success() {
                    report.commit = String::from_utf8_lossy(&output.stdout).trim().into();
                }
            }
            let junit = report.is_junit();
            let scope = coverage::Scope::new(&execution.coverage_task, report.framework());
            let authors = contributors::commit_authors(project, config);
            (report.coverage, report.contributor_coverage) =
                coverage::coverage(project, scope, stage, &authors.primary);
            report.coverage_scope = scope.description().into();
            let data = if junit {
                parsers::junit_cases(&project.join("build/test-results/test"))
            } else {
                parsers::scenarios(&project.join("target/cucumber.json"))
            };
            match data {
                Ok(mut data) => {
                    report.attribution_available =
                        contributors::attribute(project, stage, &mut data, junit, &authors.tests);
                    report.state = State::from_results(exit, &data);
                    report.scenarios = Some(data);
                }
                Err(error) => eprintln!("Test report unavailable or invalid: {error:#}"),
            }
            for spec in report.framework().reports() {
                let source = project.join(spec.directory);
                let destination = out.join(spec.id.as_str());
                if (spec.requires_coverage && report.coverage.is_empty())
                    || !source.join(spec.entry).is_file()
                {
                    continue;
                }
                copy_report(&source, &destination)?;
                if spec.entry != "index.html" && destination.join(spec.entry).is_file() {
                    fs::copy(destination.join(spec.entry), destination.join("index.html"))?;
                }
                if destination.join("index.html").is_file() {
                    report.reports.push(spec.id);
                }
            }
        }
    }
    fs::write(
        out.join("result.json"),
        format!("{}\n", serde_json::to_string_pretty(&report)?),
    )?;
    println!("{}: {} (result.json)", report.stage, report.state);
    Ok(())
}

pub fn check(path: &Path) -> Result<()> {
    let report: Report = serde_json::from_str(
        &fs::read_to_string(path).with_context(|| format!("Read {}", path.display()))?,
    )?;
    println!(
        "{}: {}; Gradle exit: {:?}; duration: {:?}s",
        report.stage, report.state, report.exit, report.duration
    );
    if let Some(data) = &report.scenarios {
        let m = Metrics::new(data);
        println!(
            "Tests: {}; passed: {}; failed: {}; skipped: {}; unknown: {}",
            m.scenarios, m.passed, m.failed, m.skipped, m.unknown
        );
        for s in data.iter().filter(|s| s.status != TestStatus::Passed) {
            println!("{}: {} / {}", s.status, s.feature, s.name);
        }
    } else {
        println!("No usable test results");
    }
    if report.coverage.is_empty() {
        println!(
            "JaCoCo coverage unavailable or disabled (scope: {})",
            report.coverage_scope
        );
    }
    for (kind, c) in &report.coverage {
        println!(
            "{kind}: {}/{} ({:.1}%)",
            c.covered,
            c.total,
            100.0 * c.covered as f64 / c.total.max(1) as f64
        );
    }
    if !report.is_passed() {
        bail!("{} test validation failed: {}", report.stage, report.state);
    }
    Ok(())
}

pub fn build(config: &Config, root: &Path, out: &Path, assets: &Path) -> Result<()> {
    fs::create_dir_all(out)?;
    let mut results: Vec<_> = config
        .stages
        .iter()
        .map(|stage| read_report(root, &stage.id, Framework::from(stage.mode)))
        .collect();
    for report in &mut results {
        let mut valid = vec![];
        for spec in report.framework().reports() {
            let source = root
                .join(artifact_name(&report.stage))
                .join(spec.id.as_str());
            let destination = out.join(&report.stage).join(spec.id.as_str());
            if report.reports.contains(&spec.id) && source.join("index.html").is_file() {
                copy_report(&source, &destination)?;
                if destination.join("index.html").is_file() {
                    valid.push(spec.id);
                }
            }
        }
        report.reports = valid;
    }
    let (meta, source) = metadata::generate(&config.contributors)?;
    fs::write(
        out.join("index.html"),
        dashboard::render(config, &results, assets, &meta, &source)?,
    )?;
    dashboard::add_report_navigation(out, &results)?;
    fs::write(out.join(".nojekyll"), "")?;
    if let Ok(path) = env::var("GITHUB_OUTPUT") {
        writeln!(
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?,
            "all_passed={}",
            results.iter().all(Report::is_passed)
        )?;
    }
    Ok(())
}
