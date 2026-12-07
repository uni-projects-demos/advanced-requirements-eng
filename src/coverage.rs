use anyhow::{Context, Result, bail};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};
use walkdir::WalkDir;

use crate::{
    config::Stage,
    contributors::{self, CommitAuthors},
    model::{ContributorCoverage, Counter, Coverage, CoverageKind, Framework},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Off,
    Automatic(Framework),
    SourceDefined,
}

impl Scope {
    pub fn new(task: &str, framework: Framework) -> Self {
        match task {
            "off" => Self::Off,
            "auto" => Self::Automatic(framework),
            _ => Self::SourceDefined,
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Off => "",
            Self::Automatic(Framework::Junit) => "JUnit suite; Java main source set",
            Self::Automatic(Framework::Cucumber) => {
                "Cucumber execution and inherited Java child processes; Java main source set"
            }
            Self::SourceDefined => "Source-defined test scope",
        }
    }
}

fn count(node: roxmltree::Node<'_, '_>, name: &str) -> Result<u64> {
    Ok(node
        .attribute(name)
        .with_context(|| format!("Missing {name}"))?
        .parse()?)
}

fn accumulate(
    coverage: &mut Coverage,
    kind: CoverageKind,
    covered: u64,
    missed: u64,
) -> Result<()> {
    let total = covered
        .checked_add(missed)
        .context("Coverage total overflow")?;
    if total == 0 {
        return Ok(());
    }
    let counter = coverage.entry(kind).or_insert(Counter {
        covered: 0,
        total: 0,
    });
    counter.covered = counter
        .covered
        .checked_add(covered)
        .context("Covered count overflow")?;
    counter.total = counter
        .total
        .checked_add(total)
        .context("Coverage total overflow")?;
    Ok(())
}

fn suite_coverage(root: roxmltree::Node<'_, '_>) -> Result<Coverage> {
    let mut result = Coverage::new();
    for node in root.children().filter(|node| node.has_tag_name("counter")) {
        let kind = match node.attribute("type") {
            Some("LINE") => CoverageKind::Line,
            Some("BRANCH") => CoverageKind::Branch,
            _ => continue,
        };
        accumulate(
            &mut result,
            kind,
            count(node, "covered")?,
            count(node, "missed")?,
        )?;
    }
    Ok(result)
}

fn source_path(node: roxmltree::Node<'_, '_>) -> Option<String> {
    let package = node
        .parent()
        .filter(|parent| parent.has_tag_name("package"))?;
    let package = package.attribute("name")?;
    let name = node.attribute("name")?;
    let prefix = "src/main/java";
    if package.is_empty() {
        Some(format!("{prefix}/{name}"))
    } else {
        Some(format!("{prefix}/{package}/{name}"))
    }
}

fn source_coverage(
    root: roxmltree::Node<'_, '_>,
    mut author: impl FnMut(&str) -> HashMap<usize, Option<String>>,
) -> Result<ContributorCoverage> {
    let sources: Vec<_> = root
        .descendants()
        .filter(|node| node.has_tag_name("sourcefile"))
        .collect();
    let mut occurrences = HashMap::new();
    for source in &sources {
        if let Some(path) = source_path(*source) {
            *occurrences.entry(path).or_insert(0usize) += 1;
        }
    }

    let mut result = ContributorCoverage::default();
    for source in sources {
        let owners = source_path(source)
            .filter(|path| occurrences.get(path) == Some(&1))
            .map(|path| author(&path))
            .unwrap_or_default();
        let mut seen = HashSet::new();
        for line in source.children().filter(|node| node.has_tag_name("line")) {
            let number: usize = line
                .attribute("nr")
                .context("Missing source line number")?
                .parse()?;
            if number == 0 || !seen.insert(number) {
                bail!("Invalid or duplicate JaCoCo source line: {number}");
            }
            let coverage = match owners.get(&number).and_then(Option::as_ref) {
                Some(handle) => result.by_author.entry(handle.clone()).or_default(),
                None => &mut result.unattributed,
            };
            let covered = count(line, "ci")?;
            let missed = count(line, "mi")?;
            accumulate(
                coverage,
                CoverageKind::Line,
                if covered > 0 { 1 } else { 0 },
                if covered == 0 && missed > 0 { 1 } else { 0 },
            )?;
            accumulate(
                coverage,
                CoverageKind::Branch,
                count(line, "cb")?,
                count(line, "mb")?,
            )?;
        }
    }
    Ok(result)
}

fn reconcile(result: &mut ContributorCoverage, suite: &Coverage) -> Result<()> {
    for kind in [CoverageKind::Line, CoverageKind::Branch] {
        let mut observed = Coverage::new();
        for coverage in result
            .by_author
            .values()
            .chain(std::iter::once(&result.unattributed))
        {
            if let Some(counter) = coverage.get(&kind) {
                accumulate(
                    &mut observed,
                    kind,
                    counter.covered,
                    counter.total - counter.covered,
                )?;
            }
        }
        let Some(total) = suite.get(&kind) else {
            result.by_author.values_mut().for_each(|coverage| {
                coverage.remove(&kind);
            });
            result.unattributed.remove(&kind);
            continue;
        };
        let observed = observed.get(&kind);
        let covered = observed.map_or(0, |counter| counter.covered);
        let missed = observed.map_or(0, |counter| counter.total - counter.covered);
        let total_missed = total.total - total.covered;
        if covered > total.covered || missed > total_missed {
            eprintln!(
                "JaCoCo {kind} source counts exceed suite totals; attribution unavailable for this counter"
            );
            result.by_author.values_mut().for_each(|coverage| {
                coverage.remove(&kind);
            });
            result.unattributed.insert(kind, total.clone());
        } else {
            accumulate(
                &mut result.unattributed,
                kind,
                total.covered - covered,
                total_missed - missed,
            )?;
        }
    }
    result.by_author.retain(|_, coverage| !coverage.is_empty());
    Ok(())
}

fn parse_coverage(
    path: &Path,
    project: &Path,
    scope: Scope,
    stage: &Stage,
    commits: &CommitAuthors,
) -> Result<(Coverage, ContributorCoverage)> {
    let text = fs::read_to_string(path)?;
    let xml = roxmltree::Document::parse_with_options(
        &text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )?;
    let root = xml.root_element();
    if !root.has_tag_name("report") {
        bail!("Expected JaCoCo report");
    }
    let suite = suite_coverage(root)?;
    let tracked = if matches!(scope, Scope::Automatic(_)) && !commits.is_empty() {
        contributors::git(project, &["ls-files", "-z", "--", "src/main/java"]).unwrap_or_default()
    } else {
        String::new()
    };
    let tracked: HashSet<_> = tracked
        .split('\0')
        .filter(|path| !path.is_empty())
        .collect();
    let attributed = source_coverage(root, |path| {
        if !tracked.contains(path) {
            return HashMap::new();
        }
        let mut owners = contributors::blame(project, path, commits);
        owners.retain(|_, handle| {
            handle
                .as_ref()
                .is_some_and(|handle| stage.contributors.contains(handle))
        });
        owners
    })
    .and_then(|mut attributed| {
        reconcile(&mut attributed, &suite)?;
        Ok(attributed)
    });
    let attributed = attributed.unwrap_or_else(|error| {
        eprintln!("JaCoCo source attribution unavailable: {error:#}");
        ContributorCoverage {
            unattributed: suite.clone(),
            ..Default::default()
        }
    });
    Ok((suite, attributed))
}

pub fn coverage(
    project: &Path,
    scope: Scope,
    stage: &Stage,
    commits: &CommitAuthors,
) -> (Coverage, ContributorCoverage) {
    let empty = || (Coverage::new(), ContributorCoverage::default());
    let mut paths = match scope {
        Scope::Off => return empty(),
        Scope::Automatic(Framework::Cucumber) => {
            vec![project.join("build/reports/jacoco/bdd/bddCucumberCoverage.xml")]
        }
        Scope::Automatic(Framework::Junit) => {
            vec![project.join("build/reports/jacoco/test/jacocoTestReport.xml")]
        }
        Scope::SourceDefined => vec![
            project.join("build/reports/jacoco/test/jacocoTestReport.xml"),
            project.join("target/site/jacoco/jacoco.xml"),
        ],
    };
    paths.retain(|path| path.is_file() && !path.is_symlink());
    if paths.is_empty() && scope == Scope::SourceDefined {
        paths = WalkDir::new(project.join("build/reports/jacoco"))
            .follow_links(false)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry.file_type().is_file()
                    && entry
                        .path()
                        .extension()
                        .is_some_and(|extension| extension == "xml")
            })
            .map(|entry| entry.into_path())
            .collect();
        if paths.len() != 1 {
            eprintln!(
                "Expected one custom JaCoCo XML report, found {}",
                paths.len()
            );
            return empty();
        }
    }
    if paths.is_empty() {
        eprintln!("JaCoCo report not found for scope: {}", scope.description());
    }
    for path in paths {
        match parse_coverage(&path, project, scope, stage, commits) {
            Ok((suite, _))
                if scope == Scope::Automatic(Framework::Cucumber)
                    && !suite
                        .get(&CoverageKind::Line)
                        .is_some_and(|counter| counter.covered > 0) =>
            {
                eprintln!(
                    "JaCoCo did not observe application lines in {}; coverage unavailable",
                    path.display()
                );
                return empty();
            }
            Ok((suite, attributed)) if !suite.is_empty() => {
                println!(
                    "JaCoCo coverage collected from {}; {} attributed contributors",
                    path.display(),
                    attributed.by_author.len()
                );
                return (suite, attributed);
            }
            Ok(_) => eprintln!(
                "JaCoCo report contains no usable counters: {}",
                path.display()
            ),
            Err(error) => eprintln!("Invalid JaCoCo report {}: {error:#}", path.display()),
        }
    }
    empty()
}
