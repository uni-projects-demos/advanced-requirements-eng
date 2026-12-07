use crate::{
    artifacts::read_report,
    config::{Config, Stage},
    model::{CoverageKind, Framework, Metrics, Report, TestStatus, coverage_percent},
};
use anyhow::Result;
use std::{fs, path::Path};

fn header(config: &Config) -> String {
    let mut text = String::from(
        "# Advanced Requirements Engineering BDD Spring Boot Demo\n\nRE BDD acceptance-test scenario results for seamless E-commerce art gallery web app using Spring Boot.\n\nTest results are generated from a workflow run on an advanced University of Auckland project.\n\nAdvanced Requirements Engineering project, Group 1 members:\n",
    );
    for person in &config.contributors {
        text.push_str(&format!("* {}\n", person.name));
    }
    text.push_str("\n> Note: course/project is completed before ChatGPT and other Gen-AI models have been publicly available.\n\n## Test Results\n");
    text
}

fn section(stage: &Stage, r: &Report) -> String {
    let junit = r.is_junit();
    let labels = r.framework().labels();
    let heading = labels.status_heading;
    let mut text = format!(
        "\n### Sprint {}\n\n| {heading} | Count | Coverage (%) |\n|---|---:|---:|\n",
        stage.sprint
    );
    let metrics = r.scenarios.as_ref().map(|s| Metrics::new(s));
    let cov = coverage_percent(&r.coverage, CoverageKind::Line);
    for (label, count) in [
        ("Passed", metrics.as_ref().map(|m| m.passed)),
        ("Failed", metrics.as_ref().map(|m| m.failed)),
        ("Skipped", metrics.as_ref().map(|m| m.skipped)),
        ("Unknown", metrics.as_ref().map(|m| m.unknown)),
    ] {
        if label == "Unknown" && count.unwrap_or(0) == 0 {
            continue;
        }
        let cell = if label == "Passed" && cov != "—" {
            format!("{cov} (suite)")
        } else {
            "—".into()
        };
        text.push_str(&format!(
            "| {label} | {} | {cell} |\n",
            count.map(|v| v.to_string()).unwrap_or_else(|| "—".into())
        ));
    }
    let mut report = String::new();
    let mut feature = "";
    for s in r.scenarios.as_deref().unwrap_or(&[]) {
        if junit {
            report.push_str(&format!(
                "[{}] {}.{}\n",
                s.status.to_string().to_uppercase(),
                s.feature,
                s.name
            ));
            continue;
        }
        if feature != s.feature {
            feature = &s.feature;
            report.push_str(&format!("\nFeature: {feature}\n------------------\n\n"));
        }
        let status = match s.status {
            TestStatus::Passed => "PASS",
            TestStatus::Failed => "FAIL",
            TestStatus::Skipped => "SKIP",
            TestStatus::Unknown => "UNKNOWN",
        };
        report.push_str(&format!("Scenario: [{status}] {}\n\n", s.name));
        for [kw, value] in &s.steps {
            report.push_str(&format!("  {kw} {value}\n"));
        }
        report.push('\n');
    }
    let summary = labels.summary;
    let language = labels.language;
    let fence = "`".repeat(
        3.max(
            regex::Regex::new(r"`+")
                .unwrap()
                .find_iter(&report)
                .map(|m| m.as_str().len() + 1)
                .max()
                .unwrap_or(0),
        ),
    );
    text.push_str(&format!("\n<details>\n<summary>{summary}</summary>\n\n"));
    if report.trim().is_empty() {
        text.push_str("—\n");
    } else {
        text.push_str(&format!("{fence}{language}\n{}\n{fence}\n", report.trim()));
    }
    text.push_str("\n</details>\n");
    text
}
pub fn generate(config: &Config, root: &Path, path: &Path) -> Result<()> {
    let mut text = header(config);
    for stage in &config.stages {
        text.push_str(&section(
            stage,
            &read_report(root, &stage.id, Framework::from(stage.mode)),
        ));
    }
    fs::write(path, text)?;
    Ok(())
}
