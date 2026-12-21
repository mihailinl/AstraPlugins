//! The two things `publish` reads off GitHub while it waits for a release: the
//! release of a tag, and the workflow runs that tag started.
//!
//! **GET only, `api.github.com` only.** The CLI creates and changes nothing
//! through this file; the one thing `publish` writes to GitHub is a tag, and it
//! does that with `git`, as the author. Both reads work without any credential
//! on a public repository. When `GITHUB_TOKEN` or `GH_TOKEN` is already set it
//! is sent with them, for the higher rate limit and nothing else; it is never
//! printed. C26 (`tools/check-registry-mirrors.py`) holds this file to the
//! host, the method and the two variables.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

const API: &str = "https://api.github.com";
const TIMEOUT: Duration = Duration::from_secs(20);

/// The state of the release of one tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Release {
    /// No published release for the tag (a draft is invisible without a token
    /// that owns the repository).
    Missing,
    Draft,
    /// Published, with no uploaded `.astraplugin` asset yet.
    NoBundle,
    Ready {
        url: String,
    },
}

/// What the workflows the tag started are doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runs {
    /// None found, or all green.
    NotFailed,
    /// At least one has not finished.
    Running,
    /// Every one has finished and at least one did not succeed.
    Failed { url: String },
}

#[derive(Debug)]
pub enum ReadError {
    /// GitHub says to come back after this long.
    RateLimited(Duration),
    /// A network error or a 5xx: worth asking again.
    Transient(String),
    /// Asking again cannot help.
    Fatal(String),
}

pub trait Github {
    fn release(&mut self, tag: &str) -> Result<Release, ReadError>;
    fn runs(&mut self, tag: &str, commit: &str) -> Result<Runs, ReadError>;
}

pub struct Api {
    repo: String,
    token: Option<String>,
    agent: ureq::Agent,
}

impl Api {
    /// `repo` is `owner/name`, already validated by the caller.
    pub fn new(repo: &str) -> Self {
        let set = |t: Result<String, std::env::VarError>| {
            t.ok()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
        };
        let token = set(std::env::var("GITHUB_TOKEN")).or_else(|| set(std::env::var("GH_TOKEN")));
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            // A redirect means the repository moved; following it would report
            // on a repository the author did not name.
            .max_redirects(0)
            .user_agent(concat!("astra-plugin/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Api {
            repo: repo.to_string(),
            token,
            agent,
        }
    }

    /// `Ok(None)` is 404.
    fn get(&self, path: &str) -> Result<Option<Value>, ReadError> {
        let url = format!("{API}/repos/{}/{path}", self.repo);
        let mut req = self
            .agent
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = &self.token {
            req = req.header("Authorization", &format!("Bearer {token}"));
        }
        let mut resp = req
            .call()
            .map_err(|e| ReadError::Transient(format!("{url}: {e}")))?;
        let status = resp.status().as_u16();
        let header = |name: &str| {
            resp.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if let Some(wait) = rate_limit_wait(
            status,
            header("retry-after"),
            header("x-ratelimit-remaining"),
            header("x-ratelimit-reset"),
            now,
        ) {
            return Err(ReadError::RateLimited(wait));
        }
        match status {
            200 => resp
                .body_mut()
                .read_json::<Value>()
                .map(Some)
                .map_err(|e| ReadError::Transient(format!("{url}: {e}"))),
            404 => Ok(None),
            401 => Err(ReadError::Fatal(
                "GitHub refused the token in GITHUB_TOKEN/GH_TOKEN; unset it or set a valid one"
                    .to_string(),
            )),
            301 | 302 | 307 => Err(ReadError::Fatal(format!(
                "GitHub says {} has moved; update `origin` to its new address",
                self.repo
            ))),
            s if s >= 500 => Err(ReadError::Transient(format!("{url}: HTTP {s}"))),
            s => Err(ReadError::Fatal(format!("{url}: HTTP {s}"))),
        }
    }
}

impl Github for Api {
    fn release(&mut self, tag: &str) -> Result<Release, ReadError> {
        let path = format!("releases/tags/{}", crate::panel::encode_value(tag));
        Ok(self
            .get(&path)?
            .map_or(Release::Missing, |v| release_state(&v)))
    }

    fn runs(&mut self, tag: &str, commit: &str) -> Result<Runs, ReadError> {
        let path = format!("actions/runs?head_sha={commit}&per_page=50");
        Ok(self
            .get(&path)?
            .map_or(Runs::NotFailed, |v| runs_state(&v, tag)))
    }
}

/// GitHub spends two shapes on «slow down»: `Retry-After`, and a 403/429 with
/// nothing remaining and the reset time. A 403 that is neither is a refusal.
fn rate_limit_wait(
    status: u16,
    retry_after: Option<u64>,
    remaining: Option<u64>,
    reset: Option<u64>,
    now: u64,
) -> Option<Duration> {
    if status != 403 && status != 429 {
        return None;
    }
    let secs = match (retry_after, remaining) {
        (Some(s), _) => s,
        (None, Some(0)) => reset.map_or(60, |r| r.saturating_sub(now) + 1),
        _ if status == 429 => 60,
        _ => return None,
    };
    Some(Duration::from_secs(secs.max(1)))
}

fn release_state(v: &Value) -> Release {
    if v["draft"].as_bool() != Some(false) {
        return Release::Draft;
    }
    let bundle = v["assets"].as_array().is_some_and(|assets| {
        assets.iter().any(|a| {
            a["name"]
                .as_str()
                .is_some_and(|n| n.ends_with(".astraplugin"))
                && a["state"].as_str() == Some("uploaded")
        })
    });
    if !bundle {
        return Release::NoBundle;
    }
    Release::Ready {
        url: v["html_url"].as_str().unwrap_or_default().to_string(),
    }
}

fn runs_state(v: &Value, tag: &str) -> Runs {
    let mine: Vec<&Value> = v["workflow_runs"]
        .as_array()
        .into_iter()
        .flatten()
        // A run a tag push started carries the tag as its `head_branch`; a
        // branch's CI on the same commit does not.
        .filter(|r| r["head_branch"].as_str() == Some(tag))
        .collect();
    if mine
        .iter()
        .any(|r| r["status"].as_str() != Some("completed"))
    {
        return Runs::Running;
    }
    mine.iter()
        .find(|r| {
            !matches!(
                r["conclusion"].as_str(),
                Some("success" | "skipped" | "neutral")
            )
        })
        .map_or(Runs::NotFailed, |r| Runs::Failed {
            url: r["html_url"].as_str().unwrap_or_default().to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_release_is_ready_only_published_with_an_uploaded_bundle() {
        let ready = json!({"draft": false, "html_url": "u",
            "assets": [{"name": "a-1.0.0-noarch.astraplugin", "state": "uploaded"}]});
        assert_eq!(release_state(&ready), Release::Ready { url: "u".into() });
        let mut draft = ready.clone();
        draft["draft"] = json!(true);
        assert_eq!(release_state(&draft), Release::Draft);
        for assets in [
            json!([]),
            json!([{"name": "SHA256SUMS.txt", "state": "uploaded"}]),
            json!([{"name": "a-1.0.0-noarch.astraplugin", "state": "starter"}]),
        ] {
            let v = json!({"draft": false, "assets": assets});
            assert_eq!(release_state(&v), Release::NoBundle, "{v}");
        }
    }

    #[test]
    fn a_failure_is_reported_only_when_every_run_of_the_tag_has_finished() {
        let run = |branch: &str, status: &str, conclusion: &str| json!({"head_branch": branch, "status": status, "conclusion": conclusion, "html_url": "r"});
        let state = |runs: Vec<Value>| runs_state(&json!({ "workflow_runs": runs }), "v1.0.0");
        assert_eq!(state(vec![]), Runs::NotFailed);
        assert_eq!(
            state(vec![run("master", "completed", "failure")]),
            Runs::NotFailed,
            "a branch's CI on the same commit is not the release"
        );
        assert_eq!(
            state(vec![
                run("v1.0.0", "completed", "failure"),
                run("v1.0.0", "in_progress", "")
            ]),
            Runs::Running
        );
        assert_eq!(
            state(vec![run("v1.0.0", "completed", "success")]),
            Runs::NotFailed
        );
        assert_eq!(
            state(vec![run("v1.0.0", "completed", "failure")]),
            Runs::Failed { url: "r".into() }
        );
    }

    #[test]
    fn only_a_rate_limit_is_worth_waiting_out() {
        let s = Duration::from_secs;
        assert_eq!(rate_limit_wait(429, Some(30), None, None, 0), Some(s(30)));
        assert_eq!(
            rate_limit_wait(403, None, Some(0), Some(100), 40),
            Some(s(61))
        );
        assert_eq!(rate_limit_wait(403, None, Some(12), Some(100), 40), None);
        assert_eq!(rate_limit_wait(200, None, Some(0), Some(100), 40), None);
    }
}
