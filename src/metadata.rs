use crate::config::Person;
use anyhow::Result;
use serde::Serialize;
use std::env;
use url::Url;

pub const TITLE: &str = "Requirements Engineering JUnit/JaCoCo/Cucumber Test Reports";
pub const DESCRIPTION: &str = "University of Auckland SOFTENG754 Advanced Requirements Engineering: BDD seamless E-commerce Art Gallery web app using Spring Boot and JSP";
const SEO_TITLE: &str = "SOFTENG RE | BDD Test Reports";
const SEO_DESCRIPTION: &str = concat!(
    "University of Auckland SOFTENG754 Advanced Requirements Engineering BDD test reports: ",
    "JUnit, Cucumber/Gherkin acceptance tests and JaCoCo code coverage for a seamless ",
    "E-commerce Art Gallery web app using Spring Boot and JSP.",
);
const SEO_IMAGE: &str = "https://github.com/r055a.png";
const SEO_IMAGE_ALT: &str = "Adam Ross’s GitHub avatar";
pub const KEYWORDS: &str = concat!(
    "requirements-engineering, behaviour-driven-development, behavior-driven-development, ",
    "acceptance-testing, test, tests, testing, test-report, test-reports, report, reports, ",
    "unit-test, unit-tests, automated-testing, cucumber, gherkin, junit, mockito, selenium, ",
    "jacoco, typescript, scss, art-gallery, e-commerce, github-actions, gradle, java, ",
    "spring-boot, jsp, requirements-elicitation, software-engineering, test-driven-development, ",
    "web-app, web-application, website, site, web-ui, website-ui, ui, web-user-interface, ",
    "website-user-interface, user-interface, test-automation, workflow-automation, ",
    "software-quality, university-of-auckland, auckland, softeng, softeng754, new-zealand, nz, ",
    "bdd, tdd, javaserver-pages, code-coverage, code-cov, coverage, code-quality, ",
    "software-testing, agile, group-project, agile-development, agile-software-development, ",
    "agile-processes, agile-methodologies, group, software-development-group, ",
    "software-development-team, development-team, development-group, dev-team, dev-group, ",
    "agile-group, agile-team, scrum, scrum-team, user-story, university, university-project, ",
    "project, projects, education, postgraduate, multilingual, i18n",
);
pub const AUTHOR: &str = "Adam Ross";
pub const AUTHOR_URL: &str = "https://github.com/r055a";
pub const SITE_NAME: &str = "University Projects Demos";
pub const SITE_URL: &str = "https://uni-projects-demos.github.io/";
pub const THEME_COLOUR: &str = "#142c3e";
pub const LANGUAGE: &str = "en-NZ";
pub const OG_LOCALE: &str = "en_NZ";
pub const OG_TYPE: &str = "website";
pub const ROBOTS: &str = "index, follow, max-image-preview:large";
pub const TWITTER_CARD: &str = "summary_large_image";
pub const APPLICATION_CATEGORY: &str = "EducationalApplication";

pub fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

pub fn https_url(value: &str) -> String {
    let value: &str = value.trim();
    if value
        .chars()
        .any(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\\'))
        || !value.starts_with("https://")
    {
        return String::new();
    }

    if Url::parse(value).is_ok_and(|url: Url| {
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    }) {
        value.into()
    } else {
        String::new()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WebApplication<'a> {
    #[serde(rename = "@context")]
    context: &'static str,
    #[serde(rename = "@type")]
    kind: &'static str,
    name: &'static str,
    description: &'static str,
    image: &'static str,
    keywords: &'static str,
    application_category: &'static str,
    operating_system: &'static str,
    browser_requirements: &'static str,
    in_language: &'static str,
    author: SchemaPerson<'a>,
    about: SoftwareSourceCode<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    has_part: Option<SoftwareSourceCode<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_part_of: Option<WebSite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SchemaPerson<'a> {
    #[serde(rename = "@type")]
    kind: &'static str,
    name: &'a str,
    same_as: String,
}

impl<'a> From<&'a Person> for SchemaPerson<'a> {
    fn from(person: &'a Person) -> Self {
        Self {
            kind: "Person",
            name: &person.name,
            same_as: format!("https://github.com/{}", person.handle),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SoftwareSourceCode<'a> {
    #[serde(rename = "@type")]
    kind: &'static str,
    name: &'static str,
    programming_language: &'a [&'static str],
    #[serde(skip_serializing_if = "Option::is_none")]
    code_repository: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    contributor: Vec<SchemaPerson<'a>>,
}

#[derive(Serialize)]
struct WebSite {
    #[serde(rename = "@type")]
    kind: &'static str,
    name: &'static str,
    url: &'static str,
}

fn canonical_url(value: &str) -> Option<String> {
    let mut url: Url = Url::parse(&https_url(value)).ok()?;
    if url.query().is_some() || url.fragment().is_some() {
        return None;
    }

    if !url.path().ends_with('/') {
        url.path_segments_mut().ok()?.push("");
    }

    Some(url.to_string())
}

fn parent_site(canonical: Option<&str>) -> Option<WebSite> {
    let page: Url = Url::parse(canonical?).ok()?;
    let parent: Url = Url::parse(SITE_URL).ok()?;

    (page.origin() == parent.origin()).then_some(WebSite {
        kind: "WebSite",
        name: SITE_NAME,
        url: SITE_URL,
    })
}

fn meta_tag(attribute: &str, name: &str, content: &str) -> String {
    format!(
        r#"<meta {attribute}="{}" content="{}">"#,
        escape(name),
        escape(content),
    )
}

fn analytics(measurement_id: &str) -> String {
    let id: &str = measurement_id.trim();
    if id.is_empty() {
        return String::new();
    }

    let valid: bool = id.strip_prefix("G-").is_some_and(|suffix: &str| {
        !suffix.is_empty()
            && suffix.len() <= 32
            && suffix
                .chars()
                .all(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit())
    });
    if !valid {
        eprintln!("Warning: invalid GOOGLE_ANALYTICS_ID; analytics omitted.");
        return String::new();
    }

    format!(
        r#"<script async src="https://www.googletagmanager.com/gtag/js?id={id}"></script>
<script>
window.dataLayer = window.dataLayer || [];
function gtag() {{ dataLayer.push(arguments); }}
gtag('js', new Date());
gtag('config', '{id}');
</script>"#,
    )
}

pub fn generate(contributors: &[Person]) -> Result<(String, String)> {
    let canonical: Option<String> = canonical_url(&env::var("PAGES_BASE_URL").unwrap_or_default());
    let source: String = https_url(&env::var("SOURCE_REPOSITORY").unwrap_or_default());
    let parent: Option<WebSite> = parent_site(canonical.as_deref());
    let schema: WebApplication<'_> = WebApplication {
        context: "https://schema.org",
        kind: "WebApplication",
        name: SEO_TITLE,
        description: SEO_DESCRIPTION,
        image: SEO_IMAGE,
        keywords: KEYWORDS,
        application_category: APPLICATION_CATEGORY,
        operating_system: "Any",
        browser_requirements: "Requires JavaScript",
        in_language: LANGUAGE,
        author: SchemaPerson {
            kind: "Person",
            name: AUTHOR,
            same_as: AUTHOR_URL.into(),
        },
        about: SoftwareSourceCode {
            kind: "SoftwareSourceCode",
            name: "Advanced Requirements Engineering BDD Project",
            programming_language: &["Java"],
            code_repository: None,
            contributor: contributors.iter().map(SchemaPerson::from).collect(),
        },
        has_part: (!source.is_empty()).then_some(SoftwareSourceCode {
            kind: "SoftwareSourceCode",
            name: "BDD comparative reporting workflow",
            programming_language: &["Rust", "TypeScript", "SCSS"],
            code_repository: Some(source.as_str()),
            contributor: Vec::new(),
        }),
        is_part_of: parent,
        url: canonical.as_deref(),
    };

    let mut tags: Vec<String> = vec![
        format!("<title>{}</title>", escape(SEO_TITLE)),
        format!(r#"<link rel="icon" href="{}">"#, escape(SEO_IMAGE)),
    ];
    let named = [
        ("theme-color", THEME_COLOUR),
        ("description", SEO_DESCRIPTION),
        ("keywords", KEYWORDS),
        ("author", AUTHOR),
        ("robots", ROBOTS),
        ("twitter:card", TWITTER_CARD),
        ("twitter:title", SEO_TITLE),
        ("twitter:description", SEO_DESCRIPTION),
        ("twitter:image", SEO_IMAGE),
        ("twitter:image:alt", SEO_IMAGE_ALT),
    ];
    tags.extend(
        named
            .iter()
            .map(|&(name, content)| meta_tag("name", name, content)),
    );

    let properties = [
        ("og:type", OG_TYPE),
        ("og:title", SEO_TITLE),
        ("og:description", SEO_DESCRIPTION),
        ("og:image", SEO_IMAGE),
        ("og:image:secure_url", SEO_IMAGE),
        ("og:image:alt", SEO_IMAGE_ALT),
        ("og:locale", OG_LOCALE),
    ];
    tags.extend(
        properties
            .iter()
            .map(|&(name, content)| meta_tag("property", name, content)),
    );
    if schema.is_part_of.is_some() {
        tags.push(meta_tag("property", "og:site_name", SITE_NAME));
    }

    if let Some(url) = canonical.as_deref() {
        tags.push(format!(r#"<link rel="canonical" href="{}">"#, escape(url)));
        tags.push(meta_tag("property", "og:url", url));
    }

    let json: String = serde_json::to_string_pretty(&schema)?.replace('<', "\\u003c");
    tags.push(format!(
        r#"<script type="application/ld+json">{json}</script>"#
    ));

    let tracking: String = analytics(&env::var("GOOGLE_ANALYTICS_ID").unwrap_or_default());
    if !tracking.is_empty() {
        tags.push(tracking);
    }

    Ok((tags.join("\n"), source))
}
