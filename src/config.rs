use crate::model::Framework;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Junit,
    Legacy,
    Native,
}

impl From<Mode> for Framework {
    fn from(mode: Mode) -> Self {
        if mode == Mode::Junit {
            Self::Junit
        } else {
            Self::Cucumber
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub name: String,
    pub handle: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub id: String,
    pub sprint: usize,
    pub mode: Mode,
    pub repository_secret: String,
    #[serde(default)]
    pub distinct_from_secret: String,
    pub ref_variable: String,
    pub mode_variable: String,
    pub coverage_variable: String,
    pub contributors: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub contributors: Vec<Person>,
    pub stages: Vec<Stage>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let config: Self = serde_json::from_str(
            &fs::read_to_string(path).with_context(|| format!("Read {}", path.display()))?,
        )?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<()> {
        let id_pattern = regex::Regex::new(r"^[a-z][a-z0-9_-]{0,39}$")?;
        let key_pattern = regex::Regex::new(r"^[A-Z_][A-Z0-9_]*$")?;
        let handle_pattern = regex::Regex::new(r"^[A-Za-z0-9][A-Za-z0-9-]{0,38}$")?;
        let mut handles = HashSet::new();
        for person in &self.contributors {
            if !handle_pattern.is_match(&person.handle)
                || person.name.trim().is_empty()
                || !handles.insert(person.handle.to_ascii_lowercase())
            {
                bail!("Invalid or duplicate contributor: {}", person.handle);
            }
        }
        let (mut ids, mut numbers, mut repositories) =
            (HashSet::new(), HashSet::new(), HashSet::new());
        if self.stages.is_empty() || self.stages.len() > 256 {
            bail!("Expected 1–256 sprint definitions");
        }
        for stage in &self.stages {
            if !id_pattern.is_match(&stage.id)
                || !ids.insert(&stage.id)
                || stage.sprint == 0
                || !numbers.insert(stage.sprint)
                || !repositories.insert(&stage.repository_secret)
            {
                bail!("Invalid or duplicate sprint definition: {}", stage.id);
            }
            for key in [
                &stage.repository_secret,
                &stage.ref_variable,
                &stage.mode_variable,
                &stage.coverage_variable,
            ] {
                if !key_pattern.is_match(key) {
                    bail!("Invalid Actions configuration key: {key}");
                }
            }
            if !stage.distinct_from_secret.is_empty()
                && (!key_pattern.is_match(&stage.distinct_from_secret)
                    || stage.distinct_from_secret == stage.repository_secret)
            {
                bail!("Invalid distinct repository key for {}", stage.id);
            }
            let mut members = HashSet::new();
            for handle in &stage.contributors {
                if !self.contributors.iter().any(|p| p.handle == *handle) || !members.insert(handle)
                {
                    bail!("Invalid or duplicate contributor {handle} for {}", stage.id);
                }
            }
        }
        Ok(())
    }

    pub fn stage(&self, id: &str) -> Result<&Stage> {
        self.stages
            .iter()
            .find(|stage| stage.id == id)
            .with_context(|| format!("Unknown sprint: {id}"))
    }

    pub fn people<'a>(&'a self, stage: &'a Stage) -> impl Iterator<Item = &'a Person> + 'a {
        stage.contributors.iter().filter_map(move |handle| {
            self.contributors
                .iter()
                .find(|person| &person.handle == handle)
        })
    }

    pub fn matrix(&self) -> Matrix<'_> {
        Matrix {
            include: self.stages.iter().map(MatrixStage::from).collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Matrix<'a> {
    include: Vec<MatrixStage<'a>>,
}

#[derive(Debug, Serialize)]
struct MatrixStage<'a> {
    id: &'a str,
    sprint: usize,
    mode: Mode,
    repository_secret: &'a str,
    distinct_from_secret: &'a str,
    ref_variable: &'a str,
    mode_variable: &'a str,
    coverage_variable: &'a str,
}

impl<'a> From<&'a Stage> for MatrixStage<'a> {
    fn from(stage: &'a Stage) -> Self {
        Self {
            id: &stage.id,
            sprint: stage.sprint,
            mode: stage.mode,
            repository_secret: &stage.repository_secret,
            distinct_from_secret: &stage.distinct_from_secret,
            ref_variable: &stage.ref_variable,
            mode_variable: &stage.mode_variable,
            coverage_variable: &stage.coverage_variable,
        }
    }
}

pub fn path(variable: &str, default: &str) -> PathBuf {
    env::var_os(variable)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default))
}
