use crate::model::{Scenario, TestStatus};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Debug, Deserialize)]
struct CucumberFeature {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    uri: Option<String>,
    #[serde(default)]
    elements: Vec<CucumberElement>,
}

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ElementKind {
    Background,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
struct CucumberElement {
    #[serde(default, rename = "type")]
    kind: ElementKind,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    line: Option<usize>,
    #[serde(default)]
    before: Vec<CucumberStep>,
    #[serde(default)]
    steps: Vec<CucumberStep>,
    #[serde(default)]
    after: Vec<CucumberStep>,
}

#[derive(Debug, Deserialize)]
struct CucumberStep {
    #[serde(default)]
    keyword: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    result: Option<CucumberResult>,
}

#[derive(Debug, Deserialize)]
struct CucumberResult {
    #[serde(default)]
    status: Option<String>,
}

impl CucumberStep {
    fn status(&self) -> TestStatus {
        match self
            .result
            .as_ref()
            .and_then(|result| result.status.as_deref())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "passed" => TestStatus::Passed,
            "failed" | "ambiguous" => TestStatus::Failed,
            "skipped" | "pending" | "undefined" => TestStatus::Skipped,
            _ => TestStatus::Unknown,
        }
    }
}

fn string(value: Option<&str>, fallback: &str) -> String {
    value
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

impl CucumberElement {
    fn status(&self) -> TestStatus {
        let statuses: Vec<TestStatus> = self
            .before
            .iter()
            .chain(&self.steps)
            .chain(&self.after)
            .map(CucumberStep::status)
            .collect();
        if statuses.contains(&TestStatus::Failed) {
            TestStatus::Failed
        } else if statuses.contains(&TestStatus::Skipped) {
            TestStatus::Skipped
        } else if !self.steps.is_empty()
            && statuses.iter().all(|status| *status == TestStatus::Passed)
        {
            TestStatus::Passed
        } else {
            TestStatus::Unknown
        }
    }
}

pub fn scenarios(path: &Path) -> Result<Vec<Scenario>> {
    let features: Vec<CucumberFeature> = serde_json::from_str(&fs::read_to_string(path)?)
        .context("Invalid Cucumber feature array")?;
    let mut results: Vec<Scenario> = Vec::new();
    for feature in &features {
        for scenario in &feature.elements {
            if scenario.kind == ElementKind::Background {
                continue;
            }
            results.push(Scenario {
                feature: string(feature.name.as_deref(), "Unnamed feature"),
                name: string(scenario.name.as_deref(), "Unnamed scenario"),
                status: scenario.status(),
                uri: string(feature.uri.as_deref(), ""),
                line: scenario.line,
                steps: scenario
                    .steps
                    .iter()
                    .map(|step| {
                        [
                            string(step.keyword.as_deref(), "").trim().into(),
                            string(step.name.as_deref(), ""),
                        ]
                    })
                    .collect(),
                contributor: None,
                co_authors: Vec::new(),
            });
        }
    }
    Ok(results)
}

pub fn junit_cases(dir: &Path) -> Result<Vec<Scenario>> {
    let mut files = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(|f| f.path());
    let mut results = vec![];
    for entry in files {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !entry.file_type()?.is_file() || !name.starts_with("TEST-") || !name.ends_with(".xml") {
            continue;
        }
        let text = fs::read_to_string(entry.path())?;
        let xml = roxmltree::Document::parse(&text)?;
        let root = xml.root_element();
        if !root.has_tag_name("testsuite") {
            bail!("Expected a JUnit testsuite");
        }
        let start = results.len();
        for test in root.children().filter(|n| n.has_tag_name("testcase")) {
            let status = if test
                .children()
                .any(|n| n.has_tag_name("failure") || n.has_tag_name("error"))
            {
                TestStatus::Failed
            } else if test.children().any(|n| n.has_tag_name("skipped")) {
                TestStatus::Skipped
            } else {
                TestStatus::Passed
            };
            results.push(Scenario {
                feature: test
                    .attribute("classname")
                    .or(root.attribute("name"))
                    .unwrap_or("Unknown class")
                    .into(),
                name: test.attribute("name").unwrap_or("Unnamed test").into(),
                status,
                ..Default::default()
            });
        }
        let cases = &results[start..];
        for (attribute, count) in [
            ("tests", cases.len()),
            (
                "failures",
                root.children()
                    .filter(|test| {
                        test.has_tag_name("testcase")
                            && test.children().any(|node| node.has_tag_name("failure"))
                    })
                    .count(),
            ),
            (
                "errors",
                root.children()
                    .filter(|test| {
                        test.has_tag_name("testcase")
                            && test.children().any(|node| node.has_tag_name("error"))
                    })
                    .count(),
            ),
            (
                "skipped",
                cases
                    .iter()
                    .filter(|test| test.status == TestStatus::Skipped)
                    .count(),
            ),
        ] {
            if let Some(expected) = root.attribute(attribute) {
                if expected.parse::<usize>()? != count {
                    bail!(
                        "JUnit suite count mismatch for {attribute} in {}",
                        entry.path().display()
                    );
                }
            }
        }
    }
    if results.is_empty() {
        bail!("No JUnit test cases found");
    }
    Ok(results)
}
