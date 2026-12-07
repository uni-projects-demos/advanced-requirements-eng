use crate::{
    config::{Config, Stage},
    contributors,
    metadata::{DESCRIPTION, LANGUAGE, SITE_NAME, SITE_URL, TITLE, escape},
    model::{Coverage, CoverageKind, Metrics, Report, coverage_percent as coverage, percent},
};
use anyhow::Result;
use std::{cmp::Reverse, collections::BTreeMap, fs, path::Path};
use walkdir::WalkDir;

fn icon(name: &str) -> String {
    let path = match name {
        "university" => r##"<path d="m3 10 9-6 9 6H3Zm2 0v8m5-8v8m4-8v8m5-8v8M3 18h18M2 21h20"/>"##,
        "search" => r##"<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4 4"/>"##,
        "home" => r##"<path d="m3 10 9-7 9 7v10a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1z"/>"##,
        "moon" => r##"<path d="M20.9 13.4A9 9 0 0 1 10.6 3.1 9 9 0 1 0 20.9 13.4Z"/>"##,
        "sun" => {
            r##"<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/>"##
        }
        "globe" => {
            r##"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18 14 14 0 0 1 0-18Z"/>"##
        }
        "close" => r##"<path d="m6 6 12 12M18 6 6 18"/>"##,
        "github" => {
            r##"<path fill="currentColor" stroke="none" d="M12 .8a11.2 11.2 0 0 0-3.54 21.82c.56.1.76-.24.76-.54v-2.1c-3.12.68-3.78-1.33-3.78-1.33-.51-1.3-1.24-1.65-1.24-1.65-1.02-.7.08-.68.08-.68 1.12.08 1.71 1.15 1.71 1.15 1 1.7 2.62 1.21 3.26.93.1-.72.39-1.21.71-1.49-2.49-.28-5.11-1.24-5.11-5.54 0-1.22.44-2.22 1.15-3-.12-.28-.5-1.42.11-2.96 0 0 .94-.3 3.08 1.15a10.72 10.72 0 0 1 5.6 0c2.14-1.45 3.08-1.15 3.08-1.15.61 1.54.23 2.68.11 2.96.72.78 1.15 1.78 1.15 3 0 4.31-2.63 5.25-5.13 5.53.4.35.76 1.03.76 2.08v3.1c0 .3.2.65.77.54A11.2 11.2 0 0 0 12 .8Z"/>"##
        }
        _ => "",
    };
    format!(
        r#"<svg class="{name}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{path}</svg>"#
    )
}
fn label(key: &str, text: &str) -> String {
    format!(r#"<span data-i18n="{key}">{}</span>"#, escape(text))
}
fn number(n: Option<usize>) -> String {
    n.map(|v| v.to_string()).unwrap_or_else(|| "—".into())
}
fn dialog_head(id: &str, title: &str) -> String {
    format!(
        r#"<header class="dialog-head"><h2 id="title-{id}">{title}</h2><form method="dialog"><button type="submit" class="icon-button" data-label="close" aria-label="Close" title="Close">{}</button></form></header>"#,
        icon("close")
    )
}
fn card(r: &Report, sprint: usize) -> String {
    let metrics = r
        .scenarios
        .as_ref()
        .filter(|s| !s.is_empty())
        .map(|s| Metrics::new(s));
    let m = metrics.as_ref();
    let rate = m.and_then(Metrics::rate);
    let line_coverage = coverage(&r.coverage, CoverageKind::Line);
    let labels = r.framework().labels();
    let framework = escape(labels.subtitle);
    let chips = labels
        .subtitle
        .split('·')
        .map(|name| {
            format!(
                r#"<span class="framework-chip">{}</span>"#,
                escape(name.trim())
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let mut rows = vec![
        (
            labels.case_key,
            labels.case_label,
            number(m.map(|m| m.scenarios)),
        ),
        (
            labels.group_key,
            labels.group_label,
            number(m.map(|m| m.features)),
        ),
        ("passed", "Passed", number(m.map(|m| m.passed))),
        ("failed", "Failed", number(m.map(|m| m.failed))),
    ];
    if let Some(m) = m {
        if m.skipped > 0 {
            rows.push(("skipped", "Skipped", m.skipped.to_string()));
        }
        if m.unknown > 0 {
            rows.push(("unknown", "Unknown", m.unknown.to_string()));
        }
    }
    let cells = rows
        .iter()
        .map(|(key, text, value)| {
            format!(
                r#"<div class="metric"><dt data-i18n="{key}">{}</dt><dd>{}</dd></div>"#,
                escape(text),
                escape(value)
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let links = r.framework().reports().iter().map(|spec| {
        let (name, text) = (spec.id.as_str(), spec.label);
        if r.reports.contains(&spec.id) { format!(r#"<a class="action" href="./{}/{name}/">{text}</a>"#, r.stage) }
        else { format!(r#"<span class="action disabled" aria-disabled="true" data-label="unavailable" title="Report unavailable">{text}</span>"#) }
    }).collect::<Vec<_>>().join("");
    let rate_class = if rate.is_none() { "muted" } else { "" };
    let coverage_class = if line_coverage == "—" { "muted" } else { "" };
    let pass_rate = percent(rate);
    format!(
        concat!(
            r#"<article class="iteration"><header class="iteration-head"><h2>{} {sprint}</h2>"#,
            r#"<div class="sprint-framework" role="group" aria-label="{framework}">{chips}</div></header>"#,
            r#"<dl class="hero"><div class="hero-stat"><dt data-i18n="rate">Pass rate</dt>"#,
            r#"<dd><strong dir="ltr" class="{rate_class}">{pass_rate}</strong></dd></div>"#,
            r#"<div class="hero-stat"><dt><span data-i18n="coverage" data-label="lineJacoco" title="Line coverage (JaCoCo)">Coverage</span></dt>"#,
            r#"<dd><strong dir="ltr" class="{coverage_class}">{line_coverage}</strong></dd></div></dl>"#,
            r#"<dl class="metrics">{cells}</dl><div class="actions">{links}"#,
            r#"<button type="button" class="action" data-dialog="contributors-{sprint}" data-i18n="contributors">Contributors</button></div></article>"#,
        ),
        label("sprint", "Sprint"),
        sprint = sprint,
        framework = framework,
        chips = chips,
        rate_class = rate_class,
        pass_rate = pass_rate,
        coverage_class = coverage_class,
        line_coverage = line_coverage,
        cells = cells,
        links = links
    )
}
fn row(name: &str, metrics: Option<&Metrics>, cov: &Coverage) -> String {
    let vals = [
        number(metrics.map(|m| m.features)),
        number(metrics.map(|m| m.scenarios)),
        number(metrics.map(|m| m.passed)),
        number(metrics.map(|m| m.failed)),
        percent(metrics.and_then(Metrics::rate)),
    ];
    let mut cells = vals
        .iter()
        .map(|v| format!("<td>{}</td>", escape(v)))
        .collect::<Vec<_>>();
    for kind in [CoverageKind::Line, CoverageKind::Branch] {
        let value = coverage(cov, kind);
        let title = cov
            .get(&kind)
            .filter(|counter| counter.total > 0 && counter.covered <= counter.total)
            .map(|counter| format!(r#" title="{} / {}""#, counter.covered, counter.total))
            .unwrap_or_default();
        cells.push(format!("<td{title}>{}</td>", escape(&value)));
    }
    format!(r#"<tr><th scope="row">{name}</th>{}</tr>"#, cells.join(""))
}
fn contributor_dialog(config: &Config, stage: &Stage, r: &Report) -> String {
    let sprint = stage.sprint;
    let labels = r.framework().labels();
    let columns = [
        ("contributor", "Contributor"),
        (labels.group_key, labels.group_label),
        (labels.case_key, labels.case_label),
        ("passed", "Passed"),
        ("failed", "Failed"),
        ("rate", "Pass rate"),
        ("line", "Line coverage"),
        ("branch", "Branch coverage"),
    ];
    let headings = columns
        .iter()
        .map(|(k, t)| format!(r#"<th scope="col" data-i18n="{k}">{t}</th>"#))
        .collect::<Vec<_>>()
        .join("");
    let mut contributors = contributors::stats(config, stage, r);
    contributors.retain(|item| {
        !item.handle.is_empty() || item.metrics.as_ref().is_some_and(|m| m.scenarios > 0)
    });
    contributors.sort_by_key(|item| {
        let (cases, groups) = item
            .metrics
            .as_ref()
            .map_or((0, 0), |m| (m.scenarios, m.features));
        (
            Reverse(cases),
            Reverse(groups),
            item.name.to_lowercase(),
            item.handle.clone(),
        )
    });
    let empty_coverage = Coverage::new();
    let rows = contributors
        .iter()
        .map(|item| {
            let name = if item.handle.is_empty() {
                label("unattributed", &item.name)
            } else {
                format!(
                    r#"<a href="https://github.com/{}">{}</a>"#,
                    escape(&item.handle),
                    escape(&item.name)
                )
            };
            let coverage = if item.metrics.as_ref().is_some_and(|m| m.scenarios > 0) {
                &item.coverage
            } else {
                &empty_coverage
            };
            row(&name, item.metrics.as_ref(), coverage)
        })
        .collect::<Vec<_>>()
        .join("");
    let total = r.scenarios.as_ref().map(|s| Metrics::new(s));
    let footer = row(&label("total", "Total"), total.as_ref(), &r.coverage);
    let id = format!("contributors-{sprint}");
    let head = dialog_head(
        &id,
        &format!(
            "{} {sprint} · {}",
            label("sprint", "Sprint"),
            label("contributors", "Contributors")
        ),
    );
    format!(
        r#"<dialog id="{id}" aria-labelledby="title-{id}">{head}<div class="contributor-scroll" tabindex="0" role="region" data-label="contributors" aria-label="Contributors"><table class="contributor-table"><thead><tr>{headings}</tr></thead><tbody>{rows}</tbody><tfoot>{footer}</tfoot></table></div></dialog>"#
    )
}
fn project_group(config: &Config, results: &[Report]) -> String {
    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    for report in results {
        let Some(stage) = config.stages.iter().find(|stage| stage.id == report.stage) else {
            continue;
        };
        for scenario in report.scenarios.as_deref().unwrap_or_default() {
            for handle in scenario.credited_contributors().filter(|handle| {
                stage
                    .contributors
                    .iter()
                    .any(|member| member.as_str() == *handle)
            }) {
                *totals.entry(handle).or_default() += 1;
            }
        }
    }
    let mut people: Vec<_> = config.contributors.iter().collect();
    people.sort_by_key(|person| {
        (
            Reverse(
                totals
                    .get(person.handle.as_str())
                    .copied()
                    .unwrap_or_default(),
            ),
            person.name.to_lowercase(),
            person.handle.to_lowercase(),
        )
    });
    if people.is_empty() {
        return String::new();
    }
    let members = people
        .iter()
        .map(|person| {
            let initials: String = person
                .name
                .split_whitespace()
                .filter_map(|word| word.chars().next())
                .take(2)
                .flat_map(char::to_uppercase)
                .collect();
            let (name, handle, initials) = (
                escape(&person.name),
                escape(&person.handle),
                escape(&initials),
            );
            format!(
                concat!(
                    r#"<a class="project-member" href="https://github.com/{handle}">"#,
                    r#"<span class="project-avatar" aria-hidden="true">{initials}</span>"#,
                    r#"<span class="project-identity"><strong dir="auto">{name}</strong>"#,
                    r#"<small dir="ltr">@{handle}</small></span></a>"#,
                ),
                handle = handle,
                initials = initials,
                name = name
            )
        })
        .collect::<Vec<_>>()
        .join("");
    format!(
        concat!(
            r#"<section class="project-group" aria-labelledby="project-group-title">"#,
            r#"<h2 id="project-group-title" data-i18n="projectGroup">Project Group</h2>"#,
            r#"<div class="project-members">{members}</div></section>"#,
        ),
        members = members
    )
}
pub fn render(
    config: &Config,
    results: &[Report],
    assets: &Path,
    meta: &str,
    source: &str,
) -> Result<String> {
    let css = fs::read_to_string(assets.join("dist/style.css"))?;
    let script = fs::read_to_string(assets.join("dist/app.js"))?;
    let mut locales: BTreeMap<String, BTreeMap<String, String>> =
        serde_json::from_str(&fs::read_to_string(assets.join("locales.json"))?)?;
    let english = locales.entry("en".into()).or_default();
    english.insert("title".into(), TITLE.into());
    english.insert("subtitle".into(), DESCRIPTION.into());
    english
        .entry("coverage".into())
        .or_insert_with(|| "Coverage".into());
    let mut options = String::new();
    let codes = std::iter::once("en").chain(
        locales
            .keys()
            .map(String::as_str)
            .filter(|code| *code != "en"),
    );
    for code in codes {
        if let Some(data) = locales.get(code) {
            let name = escape(data.get("name").map(String::as_str).unwrap_or(code));
            let code = escape(code);
            options.push_str(&format!(r#"<button type="button" class="locale-option" data-locale="{code}" aria-pressed="false"><span class="locale-text"><span class="locale-name" lang="{code}" dir="auto">{name}</span><span class="locale-code" dir="ltr">{code}</span></span><span class="check" aria-hidden="true">✓</span></button>"#));
        }
    }
    let github = if source.is_empty() {
        format!(
            r#"<span class="icon-button repo-link" aria-disabled="true" data-label="github" title="GitHub repository">{}</span>"#,
            icon("github")
        )
    } else {
        format!(
            r#"<a class="icon-button repo-link" href="{}" data-label="github" aria-label="GitHub repository" title="GitHub repository">{}</a>"#,
            escape(source),
            icon("github")
        )
    };
    let site_link = format!(
        r#"<a class="icon-button site-link" href="{}" lang="en" aria-label="{}" title="{}">{}</a>"#,
        escape(SITE_URL),
        escape(SITE_NAME),
        escape(SITE_NAME),
        icon("university")
    );
    let toolbar = format!(
        r#"<nav class="toolbar" data-label="controls" aria-label="Site controls">{site_link}<div class="toolbar-actions"><button type="button" class="icon-button" id="theme" data-label="theme" aria-label="Toggle theme" title="Toggle theme">{}{}</button><button type="button" class="icon-button" data-dialog="locale" data-label="language" aria-label="Language" title="Language">{}</button>{github}</div></nav>"#,
        icon("sun"),
        icon("moon"),
        icon("globe")
    );
    let locale = format!(
        r#"<dialog id="locale" class="locale-modal" aria-labelledby="title-locale"><div class="locale-header">{}<div class="locale-search">{}<input id="locale-search" type="search" data-label="searchLanguages" data-placeholder="searchLanguages" placeholder="Search languages" aria-label="Search languages" aria-controls="locale-options" autocomplete="off" spellcheck="false" autofocus></div></div><div id="locale-options" class="locale-options">{options}</div></dialog>"#,
        dialog_head("locale", &label("language", "Language")),
        icon("search")
    );
    let (title, description, language) = (escape(TITLE), escape(DESCRIPTION), escape(LANGUAGE));
    let data = serde_json::to_string(&locales)?.replace('<', "\\u003c");
    let cards = config
        .stages
        .iter()
        .zip(results)
        .map(|(stage, report)| card(report, stage.sprint))
        .collect::<Vec<_>>()
        .join("");
    let group = project_group(config, results);
    let dialogs = config
        .stages
        .iter()
        .zip(results)
        .map(|(stage, report)| contributor_dialog(config, stage, report))
        .collect::<Vec<_>>()
        .join("");
    Ok(format!(
        r#"<!doctype html><html lang="{language}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light dark">{meta}<style>{css}</style></head><body><main class="page">{toolbar}<header class="intro"><h1 data-i18n="title">{title}</h1><p data-i18n="subtitle">{description}</p></header><section class="cards" data-label="comparison" aria-label="Acceptance test comparison">{cards}</section>{group}</main>{dialogs}{locale}<script type="application/json" id="locales">{data}</script><script>{script}</script></body></html>"#
    ))
}
pub fn add_report_navigation(out: &Path, results: &[Report]) -> Result<()> {
    let body = regex::Regex::new(r"(?i)<body\b[^>]*>")?;
    for report in results {
        for spec in report.framework().reports() {
            let root = out.join(&report.stage).join(spec.id.as_str());
            if !root.is_dir() {
                continue;
            }
            for entry in WalkDir::new(&root).follow_links(false) {
                let entry = entry?;
                let path = entry.path();
                if !entry.file_type().is_file() || path.extension().is_none_or(|e| e != "html") {
                    continue;
                }
                let bytes = fs::read(path)?;
                let mut text = String::from_utf8_lossy(&bytes).into_owned();
                if text.contains("id=\"bdd-report-home\"") {
                    continue;
                }
                let depth = path
                    .parent()
                    .unwrap()
                    .strip_prefix(out)?
                    .components()
                    .count();
                let home = format!("{}index.html", "../".repeat(depth));
                let control = format!(
                    r#"<a id="bdd-report-home" href="{home}" aria-label="Home" title="Home" style="position:fixed;top:8px;left:8px;z-index:2147483647;display:inline-flex;align-items:center;justify-content:center;width:34px;height:34px;box-sizing:border-box;background:#fff;color:#245c9d;border:1px solid #e0e5ec;border-radius:8px;box-shadow:0 2px 8px #0002;text-decoration:none">{}</a>"#,
                    icon("home").replace("<svg ", "<svg width=\"18\" height=\"18\" ")
                );
                let position = body.find(&text).map(|m| m.end()).unwrap_or(0);
                text.insert_str(position, &control);
                fs::write(path, text)?;
            }
        }
    }
    Ok(())
}
