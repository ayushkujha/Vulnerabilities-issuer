//! Finds a package's source repository in its registry, for disclosure routing.
//!
//! Registry metadata is written by whoever published the package, so it is treated
//! as untrusted: one size-limited response is read from a fixed registry address,
//! only a github.com or gitlab.com repository path is taken from it, and that path
//! is validated like `--repository` before GitHub or GitLab is contacted. No other
//! URL from a registry is fetched.

use serde_json::Value;

use crate::{
    disclosure::gitlab_project,
    error::{Error, invalid},
    http,
    report::parse_repository,
};

/// PyPI's project document lists every release, so popular projects are large.
const MAX_REGISTRY_BYTES: u64 = 16 * 1024 * 1024;
/// npm's limit on package names; ample for the other registries.
const MAX_NAME_CHARS: usize = 214;
/// Shown back to the reviewer when nothing usable is found.
const MAX_SHOWN_CHARS: usize = 200;
/// First path segments of github.com URLs that are not repositories.
const GITHUB_PAGES: [&str; 8] = [
    "sponsors",
    "orgs",
    "users",
    "apps",
    "marketplace",
    "topics",
    "collections",
    "features",
];

#[derive(Debug, PartialEq)]
pub(crate) enum Forge {
    /// `OWNER/REPOSITORY` on github.com.
    GitHub(String),
    /// `GROUP/PROJECT` on gitlab.com.
    GitLab(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ecosystem {
    CratesIo,
    Npm,
    PyPI,
    RubyGems,
    Packagist,
    Go,
}

const ECOSYSTEMS: [(&str, Ecosystem); 6] = [
    ("crates.io", Ecosystem::CratesIo),
    ("npm", Ecosystem::Npm),
    ("PyPI", Ecosystem::PyPI),
    ("RubyGems", Ecosystem::RubyGems),
    ("Packagist", Ecosystem::Packagist),
    ("Go", Ecosystem::Go),
];

/// Looks up `ECOSYSTEM:NAME` and returns the repository its registry names, with
/// a note for the reviewer.
pub(crate) fn package_forge(package: &str) -> Result<(Forge, String), Error> {
    let (ecosystem, name) = parse_package(package)?;
    let (source, candidates) = match ecosystem {
        // A Go module path is where the code lives, except for a /vN major-version
        // suffix (N >= 2), which is not part of the repository. A repository can
        // itself be named vN, so the suffix is removed only when a host, owner, and
        // repository remain.
        Ecosystem::Go => {
            let path = match name.rsplit_once('/') {
                Some((base, last))
                    if base.split('/').count() >= 3
                        && last
                            .strip_prefix('v')
                            .and_then(|number| number.parse::<u32>().ok())
                            .is_some_and(|number| number >= 2) =>
                {
                    base
                }
                _ => &name,
            };
            ("the module path", vec![format!("https://{path}")])
        }
        _ => {
            let (registry, url) = registry_url(ecosystem, &name);
            let mut response = http::agent().get(&url).call()?;
            let status = response.status().as_u16();
            if status != 200 {
                return Err(invalid(format!(
                    "{registry} returned HTTP {status} for {name}"
                )));
            }
            let document: Value =
                serde_json::from_str(&http::read_body(&mut response, MAX_REGISTRY_BYTES)?)?;
            (registry, candidates(ecosystem, &name, &document))
        }
    };
    let Some(forge) = candidates.iter().find_map(|url| forge_from_url(url)) else {
        let listed = candidates
            .iter()
            .map(|url| url.chars().take(MAX_SHOWN_CHARS).collect::<String>())
            .collect::<Vec<_>>();
        return Err(invalid(format!(
            "{source} names no GitHub or GitLab repository for {name} (it lists: {}). Find the project's security contact by hand, then use --repository, --gitlab-project, or --site",
            if listed.is_empty() {
                "nothing".to_owned()
            } else {
                listed.join(", ")
            }
        )));
    };
    let location = match &forge {
        Forge::GitHub(path) => format!("github.com/{path}"),
        Forge::GitLab(path) => format!("gitlab.com/{path}"),
    };
    Ok((
        forge,
        format!(
            "{source} gives {location} as the source of {name}. Publishers write this themselves: check that the repository really belongs to the package before reporting."
        ),
    ))
}

/// Parses `ECOSYSTEM:NAME`, matching the ecosystem case-insensitively and
/// returning the name in the form its registry serves without a redirect.
fn parse_package(package: &str) -> Result<(Ecosystem, String), Error> {
    let (ecosystem, name) = package.split_once(':').ok_or_else(|| {
        invalid("packages are written as ECOSYSTEM:NAME, for example npm:left-pad")
    })?;
    let ecosystem = ECOSYSTEMS
        .iter()
        .find(|(label, _)| label.eq_ignore_ascii_case(ecosystem))
        .map(|(_, ecosystem)| *ecosystem)
        .ok_or_else(|| {
            invalid("supported ecosystems are crates.io, npm, PyPI, RubyGems, Packagist, and Go")
        })?;
    let segments = name.split('/').collect::<Vec<_>>();
    let allowed_segments = match ecosystem {
        Ecosystem::Npm if name.starts_with('@') => 2..=2,
        Ecosystem::Packagist => 2..=2,
        Ecosystem::Go => 3..=20,
        _ => 1..=1,
    };
    let valid = name.chars().count() <= MAX_NAME_CHARS
        && allowed_segments.contains(&segments.len())
        && segments.iter().enumerate().all(|(index, segment)| {
            let segment = match (ecosystem, index) {
                (Ecosystem::Npm, 0) => segment.strip_prefix('@').unwrap_or(segment),
                _ => segment,
            };
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte))
        });
    if !valid {
        return Err(invalid(format!(
            "{package} is not a valid package name for this ecosystem"
        )));
    }
    let name = match ecosystem {
        // PEP 503 normalization: lowercase, runs of -_. become one hyphen.
        Ecosystem::PyPI => name
            .to_ascii_lowercase()
            .split(['-', '_', '.'])
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-"),
        Ecosystem::Packagist => name.to_ascii_lowercase(),
        _ => name.to_owned(),
    };
    Ok((ecosystem, name))
}

fn registry_url(ecosystem: Ecosystem, name: &str) -> (&'static str, String) {
    match ecosystem {
        Ecosystem::CratesIo => (
            "crates.io",
            format!("https://crates.io/api/v1/crates/{name}"),
        ),
        Ecosystem::Npm => (
            "the npm registry",
            format!(
                "https://registry.npmjs.org/{}/latest",
                name.replace('/', "%2F")
            ),
        ),
        Ecosystem::PyPI => ("PyPI", format!("https://pypi.org/pypi/{name}/json")),
        Ecosystem::RubyGems => (
            "RubyGems",
            format!("https://rubygems.org/api/v1/gems/{name}.json"),
        ),
        Ecosystem::Packagist => (
            "Packagist",
            format!("https://repo.packagist.org/p2/{name}.json"),
        ),
        Ecosystem::Go => unreachable!("Go modules are not looked up in a registry"),
    }
}

/// The URLs a registry document gives for the source, most specific first.
fn candidates(ecosystem: Ecosystem, name: &str, document: &Value) -> Vec<String> {
    let text = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
    match ecosystem {
        Ecosystem::CratesIo => ["/crate/repository", "/crate/homepage"]
            .iter()
            .filter_map(|pointer| text(document.pointer(pointer)))
            .collect(),
        Ecosystem::Npm => {
            let repository = document.get("repository");
            // npm accepts "owner/repo" as shorthand for a GitHub repository.
            let shorthand = text(repository).map(|value| {
                if value.contains(':') {
                    value
                } else {
                    format!("github:{value}")
                }
            });
            [
                shorthand,
                text(repository.and_then(|value| value.get("url"))),
                text(document.pointer("/bugs/url")),
                text(document.get("homepage")),
            ]
            .into_iter()
            .flatten()
            .collect()
        }
        Ecosystem::PyPI => {
            let urls = document
                .pointer("/info/project_urls")
                .and_then(Value::as_object);
            let preferred = [
                "source",
                "source code",
                "repository",
                "code",
                "github",
                "gitlab",
                "homepage",
                "home",
                "bug tracker",
                "issues",
            ];
            preferred
                .iter()
                .filter_map(|key| {
                    urls?
                        .iter()
                        .find(|(label, _)| label.trim().eq_ignore_ascii_case(key))
                        .and_then(|(_, url)| text(Some(url)))
                })
                .chain(text(document.pointer("/info/home_page")))
                .collect()
        }
        Ecosystem::RubyGems => ["/source_code_uri", "/bug_tracker_uri", "/homepage_uri"]
            .iter()
            .filter_map(|pointer| text(document.pointer(pointer)))
            .collect(),
        Ecosystem::Packagist => {
            let latest = document
                .get("packages")
                .and_then(|packages| packages.get(name))
                .and_then(|versions| versions.get(0));
            [
                "/source/url",
                "/support/source",
                "/support/issues",
                "/homepage",
            ]
            .iter()
            .filter_map(|pointer| text(latest.and_then(|value| value.pointer(pointer))))
            .collect()
        }
        Ecosystem::Go => Vec::new(),
    }
}

/// Reads a GitHub or GitLab repository path from a repository or project URL in
/// any of the forms registries use; anything else is `None`.
fn forge_from_url(url: &str) -> Option<Forge> {
    let url = url.trim().split(['#', '?']).next()?;
    let url = url.strip_prefix("git+").unwrap_or(url);
    let (host, path) = [
        ("github:", "github.com"),
        ("gitlab:", "gitlab.com"),
        ("git@github.com:", "github.com"),
        ("git@gitlab.com:", "gitlab.com"),
    ]
    .iter()
    .find_map(|(prefix, host)| url.strip_prefix(prefix).map(|path| (*host, path)))
    .or_else(|| {
        let rest = ["https://", "http://", "git://", "ssh://git@"]
            .iter()
            .find_map(|scheme| url.strip_prefix(scheme))?;
        let (host, path) = rest.split_once('/')?;
        let host = host.strip_prefix("www.").unwrap_or(host);
        ["github.com", "gitlab.com"]
            .into_iter()
            .find(|known| host.eq_ignore_ascii_case(known))
            .map(|known| (known, path))
    })?;
    let path = path.trim_end_matches('/');
    if host == "github.com" {
        let mut segments = path.split('/');
        let (owner, repository) = (segments.next()?, segments.next()?);
        let repository = repository.strip_suffix(".git").unwrap_or(repository);
        if GITHUB_PAGES.contains(&owner.to_ascii_lowercase().as_str()) {
            return None;
        }
        let path = format!("{owner}/{repository}");
        parse_repository(&path).ok()?;
        Some(Forge::GitHub(path))
    } else {
        let path = path.split("/-/").next()?;
        let path = path.strip_suffix(".git").unwrap_or(path);
        gitlab_project(path).ok()?;
        Some(Forge::GitLab(path.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn github(path: &str) -> Option<Forge> {
        Some(Forge::GitHub(path.to_owned()))
    }

    #[test]
    fn reads_repositories_from_the_url_forms_registries_use() {
        for url in [
            "git+https://github.com/expressjs/express.git",
            "https://github.com/expressjs/express/tree/main/lib#readme",
            "https://www.github.com/expressjs/express/",
            "git@github.com:expressjs/express.git",
            "ssh://git@github.com/expressjs/express.git",
            "git://github.com/expressjs/express.git",
            "github:expressjs/express",
            "https://github.com/expressjs/express/issues?q=is%3Aopen",
        ] {
            assert_eq!(forge_from_url(url), github("expressjs/express"), "{url}");
        }
        assert_eq!(
            forge_from_url("https://gitlab.com/group/sub/project/-/issues"),
            Some(Forge::GitLab("group/sub/project".to_owned()))
        );
        assert_eq!(
            forge_from_url("gitlab:group/project.git"),
            Some(Forge::GitLab("group/project".to_owned()))
        );
    }

    #[test]
    fn rejects_other_hosts_pages_and_malformed_paths() {
        for url in [
            "https://github.com.evil.example/owner/repo",
            "https://evil.example/github.com/owner/repo",
            "https://user@github.com/owner/repo",
            "https://github.com:8443/owner/repo",
            "https://github.com/owner",
            "https://github.com/sponsors/owner",
            "https://github.com/owner/repo\u{1b}[2J",
            "https://github.com/../repo",
            "https://gitlab.com/project",
            "https://docs.rs/serde",
            "",
        ] {
            assert_eq!(forge_from_url(url), None, "{url}");
        }
    }

    #[test]
    fn parses_and_normalizes_package_names() {
        assert_eq!(
            parse_package("npm:@types/node").unwrap(),
            (Ecosystem::Npm, "@types/node".to_owned())
        );
        assert_eq!(
            parse_package("pypi:Zope.Interface").unwrap(),
            (Ecosystem::PyPI, "zope-interface".to_owned())
        );
        assert_eq!(
            parse_package("Packagist:Monolog/Monolog").unwrap(),
            (Ecosystem::Packagist, "monolog/monolog".to_owned())
        );
        assert_eq!(
            parse_package("go:github.com/gin-gonic/gin").unwrap().0,
            Ecosystem::Go
        );
        for invalid in [
            "left-pad",
            "NuGet:Newtonsoft.Json",
            "npm:",
            "npm:../etc",
            "npm:a/b",
            "npm:left pad",
            "crates.io:serde/derive",
            "Packagist:monolog",
            "PyPI:requests%2F..",
            "Go:github.com/owner",
        ] {
            assert!(parse_package(invalid).is_err(), "{invalid}");
        }
        let too_long = format!("npm:{}", "a".repeat(MAX_NAME_CHARS + 1));
        assert!(parse_package(&too_long).is_err());
    }

    #[test]
    fn go_major_version_suffixes_are_not_part_of_the_repository() {
        let forge = |module: &str| package_forge(&format!("Go:{module}")).unwrap().0;
        assert_eq!(
            forge("gitlab.com/group/project/v2"),
            Forge::GitLab("group/project".to_owned())
        );
        assert_eq!(
            forge("github.com/owner/repo/v3"),
            Forge::GitHub("owner/repo".to_owned())
        );
        assert_eq!(
            forge("gitlab.com/group/sub/project"),
            Forge::GitLab("group/sub/project".to_owned())
        );
        assert_eq!(
            forge("gitlab.com/group/project/v1"),
            Forge::GitLab("group/project/v1".to_owned())
        );
        // Repositories that are themselves named like a version suffix.
        assert_eq!(
            forge("github.com/owner/v2"),
            Forge::GitHub("owner/v2".to_owned())
        );
        assert_eq!(
            forge("gitlab.com/group/v2"),
            Forge::GitLab("group/v2".to_owned())
        );
    }

    #[test]
    fn registry_addresses_are_fixed_and_encode_scoped_names() {
        assert_eq!(
            registry_url(Ecosystem::Npm, "@types/node").1,
            "https://registry.npmjs.org/@types%2Fnode/latest"
        );
        assert_eq!(
            registry_url(Ecosystem::PyPI, "zope-interface").1,
            "https://pypi.org/pypi/zope-interface/json"
        );
    }

    #[test]
    fn finds_the_source_in_each_registry_document() {
        let first = |ecosystem, name, document: Value| {
            candidates(ecosystem, name, &document)
                .iter()
                .find_map(|url| forge_from_url(url))
        };
        assert_eq!(
            first(
                Ecosystem::Npm,
                "left-pad",
                json!({"repository": "stevemao/left-pad", "homepage": "https://example.com"})
            ),
            github("stevemao/left-pad")
        );
        assert_eq!(
            first(
                Ecosystem::Npm,
                "express",
                json!({"repository": {"type": "git", "url": "git+https://github.com/expressjs/express.git"}})
            ),
            github("expressjs/express")
        );
        assert_eq!(
            first(
                Ecosystem::PyPI,
                "requests",
                json!({"info": {"home_page": "https://requests.readthedocs.io", "project_urls": {
                    "Funding": "https://github.com/sponsors/psf",
                    "Documentation": "https://requests.readthedocs.io",
                    "Source": "https://github.com/psf/requests"
                }}})
            ),
            github("psf/requests")
        );
        assert_eq!(
            first(
                Ecosystem::CratesIo,
                "serde",
                json!({"crate": {"homepage": "https://serde.rs", "repository": "https://github.com/serde-rs/serde"}})
            ),
            github("serde-rs/serde")
        );
        assert_eq!(
            first(
                Ecosystem::RubyGems,
                "rails",
                json!({"homepage_uri": "https://rubyonrails.org", "source_code_uri": "https://github.com/rails/rails/tree/v7.1.0"})
            ),
            github("rails/rails")
        );
        assert_eq!(
            first(
                Ecosystem::Packagist,
                "monolog/monolog",
                json!({"packages": {"monolog/monolog": [{"source": {"url": "https://github.com/Seldaek/monolog.git"}}]}})
            ),
            github("Seldaek/monolog")
        );
        assert_eq!(
            first(
                Ecosystem::Npm,
                "x",
                json!({"homepage": "https://example.com"})
            ),
            None
        );
    }
}
