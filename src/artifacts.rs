use crate::model::{Framework, Report, State, artifact_name};
use anyhow::Result;
use std::{fs, path::Path};
use walkdir::WalkDir;

pub fn copy_report(source: &Path, destination: &Path) -> Result<()> {
    if !source.is_dir() || source.is_symlink() {
        return Ok(());
    }
    for item in WalkDir::new(source).follow_links(false) {
        let item = item?;
        let target = destination.join(item.path().strip_prefix(source)?);
        if item.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if item.file_type().is_file() {
            fs::copy(item.path(), target)?;
        }
    }
    Ok(())
}

pub fn read_report(root: &Path, stage: &str, framework: Framework) -> Report {
    let path = root.join(artifact_name(stage)).join("result.json");
    match fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Report>(&text).ok())
        .filter(|report| report.stage == stage)
    {
        Some(mut report) => {
            if report.test_type.is_none() {
                report.test_type = Some(framework);
            }
            report
        }
        None => {
            eprintln!("Report unavailable or invalid: {}", path.display());
            Report::empty(stage, framework, State::Unavailable)
        }
    }
}
