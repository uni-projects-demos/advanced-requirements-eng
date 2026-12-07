use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fmt,
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TestStatus {
    Passed,
    Failed,
    Skipped,
    #[default]
    #[serde(other)]
    Unknown,
}
impl fmt::Display for TestStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Unknown => "unknown",
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Passed,
    Failed,
    Incomplete,
    ReportMissing,
    ReportEmpty,
    FailedNoReport,
    SetupError,
    ConfigurationError,
    Unavailable,
}
impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Incomplete => "incomplete",
            Self::ReportMissing => "report_missing",
            Self::ReportEmpty => "report_empty",
            Self::FailedNoReport => "failed_no_report",
            Self::SetupError => "setup_error",
            Self::ConfigurationError => "configuration_error",
            Self::Unavailable => "unavailable",
        })
    }
}
impl State {
    pub fn from_results(exit: i32, data: &[Scenario]) -> Self {
        let m = Metrics::new(data);
        if data.is_empty() {
            if exit == 0 {
                Self::ReportEmpty
            } else {
                Self::FailedNoReport
            }
        } else if exit != 0 || m.failed > 0 {
            Self::Failed
        } else if m.skipped > 0 || m.unknown > 0 {
            Self::Incomplete
        } else {
            Self::Passed
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Framework {
    Junit,
    Cucumber,
}
impl Framework {
    pub fn reports(self) -> &'static [ReportSpec] {
        match self {
            Self::Junit => &JUNIT_REPORTS,
            Self::Cucumber => &CUCUMBER_REPORTS,
        }
    }
    pub fn labels(self) -> FrameworkLabels {
        match self {
            Self::Junit => FrameworkLabels {
                subtitle: "JUnit · Mockito",
                case_key: "testCases",
                case_label: "Test cases",
                group_key: "testClasses",
                group_label: "Test classes",
                summary: "JUnit test report",
                language: "java",
                status_heading: "Test Status",
            },
            Self::Cucumber => FrameworkLabels {
                subtitle: "Cucumber · Gherkin · Selenium",
                case_key: "scenarios",
                case_label: "Scenarios",
                group_key: "features",
                group_label: "Features",
                summary: "Cucumber/Gherkin scenario report",
                language: "gherkin",
                status_heading: "Scenario Status",
            },
        }
    }
}

pub struct FrameworkLabels {
    pub subtitle: &'static str,
    pub case_key: &'static str,
    pub case_label: &'static str,
    pub group_key: &'static str,
    pub group_label: &'static str,
    pub summary: &'static str,
    pub language: &'static str,
    pub status_heading: &'static str,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReportId {
    Junit,
    Coverage,
    Cucumber,
    Pretty,
}
impl ReportId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Junit => "junit",
            Self::Coverage => "coverage",
            Self::Cucumber => "cucumber",
            Self::Pretty => "pretty",
        }
    }
}
pub struct ReportSpec {
    pub id: ReportId,
    pub directory: &'static str,
    pub entry: &'static str,
    pub label: &'static str,
    pub requires_coverage: bool,
}
const JUNIT_REPORTS: [ReportSpec; 2] = [
    ReportSpec {
        id: ReportId::Junit,
        directory: "build/reports/tests/test",
        entry: "index.html",
        label: "JUnit",
        requires_coverage: false,
    },
    ReportSpec {
        id: ReportId::Coverage,
        directory: "build/reports/jacoco/test/html",
        entry: "index.html",
        label: "JaCoCo",
        requires_coverage: true,
    },
];
const CUCUMBER_REPORTS: [ReportSpec; 3] = [
    ReportSpec {
        id: ReportId::Cucumber,
        directory: "target/cucumber-html",
        entry: "index.html",
        label: "HTML",
        requires_coverage: false,
    },
    ReportSpec {
        id: ReportId::Pretty,
        directory: "target/cucumber-report/cucumber-html-reports",
        entry: "overview-features.html",
        label: "PrettyReports",
        requires_coverage: false,
    },
    ReportSpec {
        id: ReportId::Coverage,
        directory: "build/reports/jacoco/bdd/html",
        entry: "index.html",
        label: "JaCoCo",
        requires_coverage: true,
    },
];
pub fn artifact_name(stage: &str) -> String {
    format!("report-{stage}")
}
pub fn percent(value: Option<f64>) -> String {
    value
        .map(|v| format!("{v:.1}%"))
        .unwrap_or_else(|| "—".into())
}
pub fn coverage_percent(c: &Coverage, kind: CoverageKind) -> String {
    percent(
        c.get(&kind)
            .filter(|c| c.total > 0 && c.covered <= c.total)
            .map(|c| 100.0 * c.covered as f64 / c.total as f64),
    )
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Scenario {
    pub feature: String,
    pub name: String,
    pub status: TestStatus,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub line: Option<usize>,
    #[serde(default)]
    pub steps: Vec<[String; 2]>,
    #[serde(default)]
    pub contributor: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub co_authors: Vec<String>,
}

impl Scenario {
    pub fn credited_contributors(&self) -> impl Iterator<Item = &str> {
        let mut seen = HashSet::new();
        self.contributor
            .iter()
            .chain(&self.co_authors)
            .map(String::as_str)
            .filter(move |handle| seen.insert(*handle))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Counter {
    pub covered: u64,
    pub total: u64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "UPPERCASE")]
pub enum CoverageKind {
    Line,
    Branch,
}
impl fmt::Display for CoverageKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Line => "LINE",
            Self::Branch => "BRANCH",
        })
    }
}
pub type Coverage = BTreeMap<CoverageKind, Counter>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ContributorCoverage {
    pub by_author: BTreeMap<String, Coverage>,
    pub unattributed: Coverage,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub stage: String,
    pub state: State,
    pub scenarios: Option<Vec<Scenario>>,
    #[serde(default)]
    pub reports: Vec<ReportId>,
    #[serde(default)]
    pub exit: Option<i32>,
    #[serde(default)]
    pub duration: Option<u64>,
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub collected: String,
    #[serde(default)]
    pub coverage: Coverage,
    #[serde(default)]
    pub contributor_coverage: ContributorCoverage,
    #[serde(default)]
    pub coverage_scope: String,
    #[serde(default)]
    pub test_type: Option<Framework>,
    #[serde(default)]
    pub attribution_available: bool,
}

impl Report {
    pub fn empty(stage: &str, framework: Framework, state: State) -> Self {
        Self {
            stage: stage.into(),
            state,
            scenarios: None,
            reports: vec![],
            exit: None,
            duration: None,
            commit: String::new(),
            collected: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
            coverage: Coverage::new(),
            contributor_coverage: ContributorCoverage::default(),
            coverage_scope: String::new(),
            test_type: Some(framework),
            attribution_available: false,
        }
    }
    pub fn framework(&self) -> Framework {
        self.test_type.unwrap_or(Framework::Cucumber)
    }
    pub fn is_junit(&self) -> bool {
        self.framework() == Framework::Junit
    }
    pub fn is_passed(&self) -> bool {
        self.state == State::Passed
            && self
                .exit
                .zip(self.scenarios.as_deref())
                .is_some_and(|(exit, data)| State::from_results(exit, data) == State::Passed)
    }
}

#[derive(Default, Debug)]
pub struct Metrics {
    pub features: usize,
    pub scenarios: usize,
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
    pub unknown: usize,
}
impl Metrics {
    pub fn new(data: &[Scenario]) -> Self {
        Self::from_cases(data.iter())
    }
    pub fn from_cases<'a>(data: impl IntoIterator<Item = &'a Scenario>) -> Self {
        let mut m = Self::default();
        let mut features = HashSet::new();
        for s in data {
            features.insert(&s.feature);
            m.scenarios += 1;
            match s.status {
                TestStatus::Passed => m.passed += 1,
                TestStatus::Failed => m.failed += 1,
                TestStatus::Skipped => m.skipped += 1,
                TestStatus::Unknown => m.unknown += 1,
            }
        }
        m.features = features.len();
        m
    }
    pub fn rate(&self) -> Option<f64> {
        (self.scenarios > 0).then(|| 100.0 * self.passed as f64 / self.scenarios as f64)
    }
}
