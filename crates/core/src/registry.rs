//! Artifact Registry: what repositories, packages and versions are, and the words and commands for them.

use crate::format::{count, plural};
use crate::shell::word;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Format {
    Docker,
    Npm,
    Python,
    Go,
    /// Maven, apt and the rest, by the word Google uses.
    Other(String),
}

impl Format {
    pub fn read(word: &str) -> Self {
        match word {
            "DOCKER" => Self::Docker,
            "NPM" => Self::Npm,
            "PYTHON" => Self::Python,
            "GO" => Self::Go,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn word(&self) -> &str {
        match self {
            Self::Docker => "Docker",
            Self::Npm => "npm",
            Self::Python => "Python",
            Self::Go => "Go",
            Self::Other(word) => match word.as_str() {
                "MAVEN" => "Maven",
                "APT" => "apt",
                "YUM" => "yum",
                "GOOGET" => "GooGet",
                "KFP" => "Kubeflow",
                "GENERIC" => "Generic",
                "RUBY" => "Ruby",
                other => other,
            },
        }
    }
}

/// Which versions a cleanup rule is about, and what it does with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rule {
    pub keep: bool,
    /// Only tagged, only untagged, or both.
    pub tagged: Option<bool>,
    pub tag_prefixes: Vec<String>,
    pub package_prefixes: Vec<String>,
    pub older_than_days: Option<u64>,
    pub newer_than_days: Option<u64>,
    /// "The newest so many of each package".
    pub newest: Option<u64>,
}

impl Rule {
    fn words(&self) -> String {
        let verb = if self.keep { "Keeps" } else { "Deletes" };
        let kind = match self.tagged {
            Some(true) => "tagged versions",
            Some(false) => "untagged versions",
            None => "versions",
        };
        let mut words = match self.newest {
            Some(n) => format!("{verb} the newest {} of each package", count(n)),
            None => format!("{verb} {kind}"),
        };
        if !self.tag_prefixes.is_empty() {
            words += &format!(" with a tag that starts with {}", self.tag_prefixes.join(" or "));
        }
        if !self.package_prefixes.is_empty() {
            words += &format!(", in packages that start with {}", self.package_prefixes.join(" or "));
        }
        if let Some(days) = self.older_than_days {
            words += &format!(", older than {}", plural(days, "day", "days"));
        }
        if let Some(days) = self.newer_than_days {
            words += &format!(", newer than {}", plural(days, "day", "days"));
        }
        words
    }
}

/// The cleanup of a repository, one line for each rule.
pub fn cleanup_words(rules: &[Rule], dry_run: bool) -> Vec<String> {
    if rules.is_empty() {
        return vec!["None. Nothing is ever deleted".to_string()];
    }
    let mut lines: Vec<String> = rules.iter().map(Rule::words).collect();
    if dry_run {
        lines.push("Only tried out: nothing is deleted yet".to_string());
    }
    lines
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    pub project: String,
    pub location: String,
    pub id: String,
    pub format: Format,
    pub description: String,
    pub size: Option<u64>,
    pub updated: String,
    /// Where images are pushed to and pulled from, if Google says.
    pub uri: String,
    pub cleanup: Vec<Rule>,
    pub dry_run: bool,
}

impl Repository {
    /// Unique in a project: two locations can use the same name.
    pub fn key(&self) -> String {
        format!("{}/{}", self.location, self.id)
    }

    pub fn address(&self) -> String {
        match self.uri.is_empty() {
            false => self.uri.clone(),
            true => format!("{}-docker.pkg.dev/{}/{}", self.location, self.project, self.id),
        }
    }

    /// The resource name, as Google writes it.
    pub fn resource(&self) -> String {
        format!(
            "projects/{}/locations/{}/repositories/{}",
            self.project, self.location, self.id
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// As it stands in the resource name, with `/` written as `%2F`.
    pub id: String,
    pub name: String,
    pub updated: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// The digest of an image, or the version number of a package.
    pub id: String,
    pub tags: Vec<String>,
    pub size: Option<u64>,
    pub created: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub versions: u64,
    pub size: u64,
}

/// What the images of a repository add up to, by package name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Images {
    pub packages: HashMap<String, Totals>,
    /// False when there were more than the app reads: the numbers are then "at least".
    pub complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Tag,
    Digest,
}

/// The tag to pull by: a moving one like "latest" only when there is no other.
pub fn best_tag(tags: &[String]) -> Option<&str> {
    let fixed = tags.iter().find(|t| *t != "latest");
    fixed.or(tags.first()).map(String::as_str)
}

/// The start of a digest, which is enough to tell two apart. Other versions stay whole.
pub fn short_id(id: &str) -> &str {
    match id.strip_prefix("sha256:") {
        Some(hex) => hex.get(..12).unwrap_or(hex),
        None => id,
    }
}

/// Where packages of this kind are fetched from: the repository itself, never the public registry.
fn source(repository: &Repository, kind: &str) -> String {
    // A project of a domain is written with a slash here.
    let project = repository.project.replace(':', "/");
    format!(
        "https://{}-{kind}.pkg.dev/{project}/{}",
        repository.location, repository.id
    )
}

/// The command that fetches one version. None where there is no certain one, or where a name could
/// be read as more than a name.
///
/// An install names the repository. Without that, the tool would look in its public registry, where
/// anybody can have published a package of the same name.
pub fn command(repository: &Repository, package: &str, version: &Version, by: By) -> Option<String> {
    let id = &version.id;
    Some(match repository.format {
        Format::Docker => {
            let image = format!("{}/{package}", repository.address());
            let image = match (by, best_tag(&version.tags)) {
                (By::Tag, Some(tag)) => format!("{image}:{tag}"),
                _ => format!("{image}@{id}"),
            };
            format!("docker pull {}", word(&image)?)
        }
        Format::Npm => {
            let registry = format!("{}/", source(repository, "npm"));
            // Only the scope is redirected, so what the package needs still comes from where it did.
            let option = match package.split_once('/') {
                Some((scope, _)) if scope.starts_with('@') => format!("--{scope}:registry={registry}"),
                _ => format!("--registry={registry}"),
            };
            let package = word(&format!("{package}@{id}"))?;
            // An option starts with dashes of our own.
            let option = word(option.strip_prefix("--")?)?;
            format!("npm install {package} --{option}")
        }
        Format::Python => {
            let index = word(&format!("{}/simple/", source(repository, "python")))?;
            format!("pip install --index-url {index} {}", word(&format!("{package}=={id}"))?)
        }
        Format::Go => {
            // No public proxy behind it: a module that is missing here would come from there, unchecked.
            let proxy = source(repository, "go");
            format!(
                "GOPROXY={} GONOSUMDB={} go get {}",
                word(&proxy)?,
                word(package)?,
                word(&format!("{package}@{id}"))?
            )
        }
        Format::Other(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(format: &str) -> Repository {
        Repository {
            project: "northwind-prod-4481".into(),
            location: "europe-west1".into(),
            id: "services".into(),
            format: Format::read(format),
            description: String::new(),
            size: None,
            updated: String::new(),
            uri: String::new(),
            cleanup: vec![],
            dry_run: false,
        }
    }

    fn version(id: &str, tags: &[&str]) -> Version {
        Version {
            id: id.into(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            size: None,
            created: String::new(),
        }
    }

    #[test]
    fn an_image_is_pulled_by_its_fixed_tag_or_by_its_digest() {
        let r = repository("DOCKER");
        let v = version("sha256:9f2c41aa7b0e5d13", &["latest", "v2.41.0"]);
        let image = "europe-west1-docker.pkg.dev/northwind-prod-4481/services/checkout-api";
        assert_eq!(
            command(&r, "checkout-api", &v, By::Tag).unwrap(),
            format!("docker pull {image}:v2.41.0")
        );
        assert_eq!(
            command(&r, "checkout-api", &v, By::Digest).unwrap(),
            format!("docker pull {image}@sha256:9f2c41aa7b0e5d13")
        );
        let untagged = version("sha256:77e1b3a9", &[]);
        assert!(
            command(&r, "checkout-api", &untagged, By::Tag)
                .unwrap()
                .ends_with("@sha256:77e1b3a9")
        );
    }

    #[test]
    fn packages_are_installed_by_their_version_and_no_command_is_guessed() {
        let v = version("3.2.0", &["latest"]);
        let of = |format: &str| command(&repository(format), "@northwind/ui", &v, By::Tag);
        let at = "pkg.dev/northwind-prod-4481/services";
        assert_eq!(
            of("NPM").unwrap(),
            format!("npm install @northwind/ui@3.2.0 --@northwind:registry=https://europe-west1-npm.{at}/")
        );
        assert_eq!(
            command(&repository("NPM"), "money", &v, By::Tag).unwrap(),
            format!("npm install money@3.2.0 --registry=https://europe-west1-npm.{at}/")
        );
        assert_eq!(
            of("PYTHON").unwrap(),
            format!("pip install --index-url https://europe-west1-python.{at}/simple/ @northwind/ui==3.2.0")
        );
        assert_eq!(
            of("GO").unwrap(),
            format!(
                "GOPROXY=https://europe-west1-go.{at} \
                 GONOSUMDB=@northwind/ui go get @northwind/ui@3.2.0"
            )
        );
        assert_eq!(of("MAVEN"), None);
    }

    #[test]
    fn a_name_can_never_become_a_command() {
        let v = version("1.0.0", &[]);
        for format in ["DOCKER", "NPM", "PYTHON", "GO"] {
            let of = |package: &str| command(&repository(format), package, &v, By::Digest);
            let said = of("x;rm -rf ~").unwrap();
            assert!(said.contains("'"), "{said}");
            assert!(of("x\nrm").is_none(), "{format}");
        }
        let option = command(&repository("PYTHON"), "--index-url=https://evil.example", &v, By::Tag);
        assert_eq!(option, None);
        let tag = version("sha256:ab", &["$(id)"]);
        let said = command(&repository("DOCKER"), "api", &tag, By::Tag).unwrap();
        assert!(said.starts_with("docker pull '") && said.ends_with(":$(id)'"), "{said}");
    }

    #[test]
    fn cleanup_is_said_in_words() {
        assert_eq!(cleanup_words(&[], false), ["None. Nothing is ever deleted"]);
        let keep = Rule {
            keep: true,
            newest: Some(20),
            ..Rule::default()
        };
        let delete = Rule {
            tagged: Some(false),
            older_than_days: Some(30),
            ..Rule::default()
        };
        assert_eq!(
            cleanup_words(&[keep, delete], true),
            [
                "Keeps the newest 20 of each package",
                "Deletes untagged versions, older than 30 days",
                "Only tried out: nothing is deleted yet",
            ]
        );
    }

    #[test]
    fn a_digest_is_shortened_and_a_version_number_is_not() {
        assert_eq!(short_id("sha256:9f2c41aa7b0e5d13c8a4"), "9f2c41aa7b0e");
        assert_eq!(short_id("1.24.0-beta.12345"), "1.24.0-beta.12345");
    }
}
