use crate::online;
use serde::Deserialize;

const GITHUB: &str = "https://api.github.com/repos/ARS-Nova401/ngx-inspector";
const RELEASES: &str = "https://github.com/ARS-Nova401/ngx-inspector/releases/tag/";
pub const BRANCH: &str = "codex/native-windows-rewrite";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const TAG_PREFIX: &str = "native-v";

#[derive(Clone, Debug)]
pub enum Status {
    Current,
    Missing,
    Available { version: String, url: String },
}

#[derive(Deserialize)]
struct GitObject {
    sha: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct Reference {
    #[serde(rename = "ref")]
    name: String,
    object: GitObject,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    state: String,
    size: u64,
}

#[derive(Deserialize)]
struct Compare {
    status: String,
    merge_base_commit: Commit,
}

#[derive(Deserialize)]
struct Commit {
    sha: String,
}

fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split('.');
    let value = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    (parts.next().is_none() && text == format!("{}.{}.{}", value[0], value[1], value[2]))
        .then_some(value)
}

fn sha(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn get<T: serde::de::DeserializeOwned>(endpoint: &str) -> Result<T, String> {
    let bytes = online::get(&format!("{GITHUB}/{endpoint}"), 4_000_000)?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

pub fn check() -> Result<Status, String> {
    let current = version(VERSION).ok_or("Invalid application version.")?;
    let tags: Vec<Reference> = get("git/matching-refs/tags/native-v")?;
    let mut found = false;
    let mut tags: Vec<_> = tags
        .into_iter()
        .filter_map(|reference| {
            let tag = reference.name.strip_prefix("refs/tags/")?;
            let release = version(tag.strip_prefix(TAG_PREFIX)?)?;
            let commit = reference.object.sha;
            (reference.object.kind == "commit" && sha(&commit))
                .then(|| (release, tag.to_owned(), commit))
        })
        .collect();
    tags.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let branch: Reference = get(&format!("git/ref/heads/{BRANCH}"))?;
    if branch.name != format!("refs/heads/{BRANCH}") || !sha(&branch.object.sha) {
        return Err("GitHub did not return the native Windows branch.".into());
    }
    for (number, tag, commit) in tags {
        if number <= current {
            found = true;
            break;
        }
        let release: Release = match get(&format!("releases/tags/{tag}")) {
            Ok(release) => release,
            Err(error) if error.contains("404") => continue,
            Err(error) => return Err(error),
        };
        let label = tag.strip_prefix(TAG_PREFIX).unwrap_or_default();
        let portable = format!("ngx-inspector-v{label}-win64-portable.exe");
        let setup = format!("ngx-inspector-v{label}-win64-setup.exe");
        if release.tag_name != tag
            || release.draft
            || release.prerelease
            || ![portable.as_str(), setup.as_str(), "SHA256SUMS.txt"]
                .into_iter()
                .all(|name| {
                    release
                        .assets
                        .iter()
                        .any(|a| a.name == name && a.state == "uploaded" && a.size > 0)
                })
        {
            continue;
        }
        if commit != branch.object.sha {
            let compare: Compare = get(&format!(
                "compare/{commit}...{}?per_page=1",
                branch.object.sha,
            ))?;
            if !matches!(compare.status.as_str(), "ahead" | "identical")
                || compare.merge_base_commit.sha != commit
            {
                continue;
            }
        }
        return Ok(Status::Available {
            version: label.into(),
            url: format!("{RELEASES}{tag}"),
        });
    }
    Ok(if found {
        Status::Current
    } else {
        Status::Missing
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_numbers_use_strict_numeric_version_order() {
        assert!(version("0.12.0") > version("0.4.0"));
        for invalid in ["main-v0.5.0", "0.5.0-rc1", "0.5", "00.5.0", "+0.5.0"] {
            assert_eq!(version(invalid), None);
        }
    }
}
