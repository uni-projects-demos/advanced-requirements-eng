use crate::{
    config::{Config, Stage},
    model::{Coverage, Metrics, Report, Scenario},
};
use regex::Regex;
use std::{collections::HashMap, fs, path::Path, process::Command};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum IdentityKey {
    Name(String),
    Email(String),
    Login(String),
    AccountId(String),
}

type IdentityIndex = HashMap<IdentityKey, std::collections::HashSet<String>>;
pub(crate) type CommitAuthors = HashMap<String, String>;

#[derive(Clone, Debug, Default)]
pub(crate) struct CommitCredit {
    primary: Option<String>,
    co_authors: Vec<String>,
}

pub(crate) type TestAuthors = HashMap<String, CommitCredit>;

#[derive(Default)]
pub(crate) struct Attribution {
    pub primary: CommitAuthors,
    pub tests: TestAuthors,
}

const INITIAL_IMPORT: &str = "d98007a00876bd59663a981200f1c7c662845070";

fn co_author_keys(value: &str) -> Option<Vec<IdentityKey>> {
    let (name, email) = value.trim().rsplit_once('<')?;
    let email = email.strip_suffix('>')?.trim();
    if !email.contains('@') || name.trim().is_empty() {
        return None;
    }
    let mut keys = email_keys(email);
    keys.extend(name_key(name));
    Some(keys)
}

fn test_credit(index: &IdentityIndex, commit: &CommitIdentity<'_>) -> CommitCredit {
    let primary = resolve(index, &commit.keys());
    let mut co_authors = Vec::new();
    if commit.hash != INITIAL_IMPORT {
        for trailer in commit.co_authors.split('\x1e') {
            if let Some(handle) = co_author_keys(trailer).and_then(|keys| resolve(index, &keys)) {
                if primary.as_ref() != Some(&handle) && !co_authors.contains(&handle) {
                    co_authors.push(handle);
                }
            }
        }
    }
    co_authors.sort_unstable();
    CommitCredit {
        primary,
        co_authors,
    }
}

fn normalize(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn email_keys(value: &str) -> Vec<IdentityKey> {
    let email = value.trim().trim_matches(['<', '>']).to_ascii_lowercase();
    if email.is_empty() {
        return Vec::new();
    }
    let mut keys = vec![IdentityKey::Email(email.clone())];
    if let Some(local) = email.strip_suffix("@users.noreply.github.com") {
        let login = if let Some((id, login)) = local.split_once('+') {
            if !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()) {
                keys.push(IdentityKey::AccountId(id.to_owned()));
                login
            } else {
                local
            }
        } else {
            local
        };
        if !login.is_empty() {
            keys.push(IdentityKey::Login(login.to_owned()));
        }
    }
    keys
}

fn add_keys(index: &mut IdentityIndex, keys: impl IntoIterator<Item = IdentityKey>, handle: &str) {
    for key in keys {
        index.entry(key).or_default().insert(handle.to_owned());
    }
}

fn name_key(value: &str) -> Option<IdentityKey> {
    let name = normalize(value);
    (!name.is_empty()).then_some(IdentityKey::Name(name))
}

fn resolve(index: &IdentityIndex, keys: &[IdentityKey]) -> Option<String> {
    let mut matches = keys.iter().filter_map(|key| index.get(key)).flatten();
    let first = matches.next()?;
    matches.all(|handle| handle == first).then(|| first.clone())
}

pub(crate) fn git(project: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(project)
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[derive(Debug)]
struct CommitIdentity<'a> {
    hash: &'a str,
    author: &'a str,
    email: &'a str,
    canonical_author: &'a str,
    canonical_email: &'a str,
    co_authors: &'a str,
}

impl CommitIdentity<'_> {
    fn strong_keys(&self) -> Vec<IdentityKey> {
        let mut keys = email_keys(self.email);
        keys.extend(email_keys(self.canonical_email));
        keys
    }

    fn keys(&self) -> Vec<IdentityKey> {
        let mut keys = self.strong_keys();
        keys.extend(name_key(self.author));
        keys.extend(name_key(self.canonical_author));
        keys
    }
}

pub(crate) fn commit_authors(project: &Path, config: &Config) -> Attribution {
    let mut seeds = IdentityIndex::new();
    for person in &config.contributors {
        add_keys(&mut seeds, name_key(&person.name), &person.handle);
        add_keys(&mut seeds, name_key(&person.handle), &person.handle);
        add_keys(
            &mut seeds,
            [IdentityKey::Login(person.handle.to_ascii_lowercase())],
            &person.handle,
        );
        for alias in &person.aliases {
            if alias.contains('@') {
                add_keys(&mut seeds, email_keys(alias), &person.handle);
            } else {
                add_keys(&mut seeds, name_key(alias), &person.handle);
                add_keys(
                    &mut seeds,
                    [IdentityKey::Login(alias.to_ascii_lowercase())],
                    &person.handle,
                );
            }
        }
    }

    let Some(log) = git(
        project,
        &[
            "log",
            "--all",
            "HEAD",
            "-z",
            "--format=%H%x1f%an%x1f%ae%x1f%aN%x1f%aE%x1f%(trailers:key=Co-authored-by,valueonly,separator=%x1e)",
        ],
    ) else {
        return Attribution::default();
    };
    let commits: Vec<_> = log
        .split('\0')
        .filter_map(|record| {
            let mut fields = record.splitn(6, '\x1f');
            let identity = CommitIdentity {
                hash: fields.next()?,
                author: fields.next()?,
                email: fields.next()?,
                canonical_author: fields.next()?,
                canonical_email: fields.next()?,
                co_authors: fields.next()?,
            };
            (fields.next().is_none() && !identity.hash.is_empty()).then_some(identity)
        })
        .collect();

    let mut index = seeds.clone();
    for commit in &commits {
        if let Some(handle) = resolve(&seeds, &commit.keys()) {
            add_keys(&mut index, commit.strong_keys(), &handle);
        }
    }

    let mut attribution = Attribution::default();
    for commit in &commits {
        let credit = test_credit(&index, commit);
        if let Some(handle) = &credit.primary {
            attribution
                .primary
                .insert(commit.hash.to_owned(), handle.clone());
        }
        if credit.primary.is_some() || !credit.co_authors.is_empty() {
            attribution.tests.insert(commit.hash.to_owned(), credit);
        }
    }
    attribution
}

pub(crate) fn blame<T: Clone>(
    project: &Path,
    path: &str,
    commits: &HashMap<String, T>,
) -> HashMap<usize, Option<T>> {
    let mut authors = HashMap::new();
    let Some(text) = git(project, &["blame", "-w", "--line-porcelain", "--", path]) else {
        return authors;
    };
    let header = Regex::new(r"^([0-9a-f]{40,64}) \d+ (\d+)(?: \d+)?$").unwrap();
    let (mut line, mut hash) = (0, "");
    for row in text.lines() {
        if let Some(captures) = header.captures(row) {
            hash = captures.get(1).map_or("", |capture| capture.as_str());
            line = captures[2].parse().unwrap_or(0);
        } else if row.starts_with('\t') && line > 0 {
            authors.insert(line, commits.get(hash).cloned());
        }
    }
    authors
}
pub fn attribute(
    project: &Path,
    stage: &Stage,
    data: &mut [Scenario],
    junit: bool,
    commits: &TestAuthors,
) -> bool {
    let Some(paths) = git(
        project,
        &[
            "ls-files",
            "-z",
            if junit {
                "src/test/java/*.java"
            } else {
                "*.feature"
            },
        ],
    ) else {
        return false;
    };
    let paths: Vec<&str> = paths.split('\0').filter(|s| !s.is_empty()).collect();
    let scenario = Regex::new(r"(?i)^\s*(Scenario(?: Outline| Template)?|Example)\s*:").unwrap();
    let boundary = Regex::new(r"(?i)^\s*(Feature|Rule|Background)\s*:").unwrap();
    let method_name = Regex::new(r"^[A-Za-z_$][\w$]*$").unwrap();
    if commits.is_empty() {
        return false;
    }
    let mut cache = HashMap::new();
    for s in data {
        s.contributor = None;
        s.co_authors.clear();
        let uri = if junit {
            format!("{}.java", s.feature.replace('.', "/"))
        } else {
            s.uri
                .replace('\\', "/")
                .trim_start_matches("classpath:")
                .trim_start_matches("file:")
                .trim_start_matches('/')
                .to_owned()
        };
        if uri.is_empty() {
            continue;
        }
        let matches: Vec<_> = paths
            .iter()
            .copied()
            .filter(|p| {
                *p == uri.as_str()
                    || p.ends_with(&format!("/{uri}"))
                    || (!junit && uri.ends_with(&format!("/{p}")))
            })
            .collect();
        if matches.len() != 1 {
            continue;
        }
        let path = matches[0];
        let (text, authors) = cache.entry(path).or_insert_with(|| {
            (
                fs::read_to_string(project.join(path)).unwrap_or_default(),
                blame(project, path, commits),
            )
        });
        let lines: Vec<_> = text.lines().collect();
        let line = if junit {
            let method = s.name.split('(').next().unwrap_or("");
            if !method_name.is_match(method) {
                continue;
            }
            let pattern = Regex::new(&format!(r"\bvoid\s+{}\s*\(", regex::escape(method))).unwrap();
            let hits: Vec<_> = lines
                .iter()
                .enumerate()
                .filter(|(_, l)| pattern.is_match(l))
                .map(|(i, _)| i + 1)
                .collect();
            if hits.len() != 1 {
                continue;
            }
            hits[0]
        } else {
            let Some(line) = s.line.filter(|n| *n > 0 && *n <= lines.len()) else {
                continue;
            };
            let mut found = 0;
            for n in (1..=line).rev() {
                if scenario.is_match(lines[n - 1]) {
                    found = n;
                    break;
                }
                if boundary.is_match(lines[n - 1]) {
                    break;
                }
            }
            found
        };
        if let Some(credit) = authors.get(&line).and_then(Option::as_ref) {
            s.contributor = credit
                .primary
                .clone()
                .filter(|handle| stage.contributors.contains(handle));
            s.co_authors = credit
                .co_authors
                .iter()
                .filter(|handle| stage.contributors.contains(handle))
                .cloned()
                .collect();
        }
    }
    true
}

pub struct Row {
    pub name: String,
    pub handle: String,
    pub metrics: Option<Metrics>,
    pub coverage: Coverage,
}
pub fn stats(config: &Config, stage: &Stage, report: &Report) -> Vec<Row> {
    let mut groups: HashMap<&str, Vec<&Scenario>> = HashMap::new();
    let mut unknown = vec![];
    let roster: std::collections::HashSet<&str> =
        stage.contributors.iter().map(String::as_str).collect();
    for case in report.scenarios.as_deref().unwrap_or(&[]) {
        let mut credited = false;
        for handle in case
            .credited_contributors()
            .filter(|handle| roster.contains(handle))
        {
            groups.entry(handle).or_default().push(case);
            credited = true;
        }
        if !credited {
            unknown.push(case);
        }
    }
    let attributed =
        report.scenarios.is_some() && (report.attribution_available || !groups.is_empty());
    let mut rows: Vec<_> = config
        .people(stage)
        .map(|person| Row {
            name: person.name.clone(),
            handle: person.handle.clone(),
            metrics: attributed.then(|| {
                Metrics::from_cases(
                    groups
                        .get(person.handle.as_str())
                        .into_iter()
                        .flatten()
                        .copied(),
                )
            }),
            coverage: report
                .contributor_coverage
                .by_author
                .get(&person.handle)
                .cloned()
                .unwrap_or_default(),
        })
        .collect();
    if !unknown.is_empty() || !report.contributor_coverage.unattributed.is_empty() {
        rows.push(Row {
            name: "Unattributed".into(),
            handle: String::new(),
            metrics: (attributed || !unknown.is_empty()).then(|| Metrics::from_cases(unknown)),
            coverage: report.contributor_coverage.unattributed.clone(),
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Framework, State, TestStatus};

    fn identity(hash: &str) -> CommitIdentity<'_> {
        CommitIdentity {
            hash,
            author: "Primary",
            email: "primary@example.invalid",
            canonical_author: "Primary",
            canonical_email: "primary@example.invalid",
            co_authors: concat!(
                "Partner <partner@example.invalid>\x1e",
                "Partner <partner@example.invalid>\x1e",
                "Third <third@example.invalid>\x1e",
                "Primary <primary@example.invalid>\x1e",
                "Unknown <unknown@example.invalid>\x1e",
                "Malformed trailer",
            ),
        }
    }

    fn index() -> IdentityIndex {
        let mut index = IdentityIndex::new();
        for (name, handle) in [
            ("Primary", "primary"),
            ("Partner", "partner"),
            ("Third", "third"),
        ] {
            add_keys(&mut index, name_key(name), handle);
        }
        index
    }

    #[test]
    fn credits_all_distinct_known_co_authors() {
        let credit = test_credit(&index(), &identity("ordinary-commit"));
        assert_eq!(credit.primary.as_deref(), Some("primary"));
        assert_eq!(credit.co_authors, vec!["partner", "third"]);
    }

    #[test]
    fn import_keeps_primary_attribution_only() {
        let credit = test_credit(&index(), &identity(INITIAL_IMPORT));
        assert_eq!(credit.primary.as_deref(), Some("primary"));
        assert!(credit.co_authors.is_empty());
    }

    #[test]
    fn co_authors_can_be_credited_without_a_known_primary() {
        let mut commit = identity("ordinary-commit");
        commit.author = "Unknown";
        commit.canonical_author = "Unknown";
        let credit = test_credit(&index(), &commit);
        assert!(credit.primary.is_none());
        assert_eq!(credit.co_authors, vec!["partner", "primary", "third"]);
    }

    #[test]
    fn shared_cases_count_once_per_person_and_once_for_the_project() {
        let config: Config = serde_json::from_str(include_str!("../config/sprints.json")).unwrap();
        let stage = config.stage("later").unwrap();
        let mut report = Report::empty("later", Framework::Cucumber, State::Passed);
        report.attribution_available = true;
        report.scenarios = Some(vec![
            Scenario {
                feature: "Shared feature".into(),
                name: "First case".into(),
                status: TestStatus::Passed,
                contributor: Some("beverleysun".into()),
                co_authors: vec![
                    "FukiBabasaki".into(),
                    "FukiBabasaki".into(),
                    "beverleysun".into(),
                ],
                ..Default::default()
            },
            Scenario {
                feature: "Shared feature".into(),
                name: "Second case".into(),
                status: TestStatus::Failed,
                contributor: Some("beverleysun".into()),
                co_authors: vec!["FukiBabasaki".into()],
                ..Default::default()
            },
        ]);
        let rows = stats(&config, stage, &report);
        for handle in ["beverleysun", "FukiBabasaki"] {
            let row = rows.iter().find(|row| row.handle == handle).unwrap();
            let metrics = row.metrics.as_ref().unwrap();
            assert_eq!(
                (
                    metrics.scenarios,
                    metrics.features,
                    metrics.passed,
                    metrics.failed
                ),
                (2, 1, 1, 1)
            );
        }
        assert!(rows.iter().all(|row| !row.handle.is_empty()));
        let total = Metrics::new(report.scenarios.as_deref().unwrap());
        assert_eq!((total.scenarios, total.features), (2, 1));
    }

    #[test]
    fn older_reports_without_co_authors_remain_readable() {
        let case: Scenario = serde_json::from_str(
            r#"{"feature":"Feature","name":"Case","status":"passed","contributor":"nzbasic"}"#,
        )
        .unwrap();
        assert_eq!(
            case.credited_contributors().collect::<Vec<_>>(),
            vec!["nzbasic"]
        );
    }
}
