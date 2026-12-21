//! The release state machine against a real git with a bare repository for
//! `origin`, GitHub's answers scripted.

use std::collections::VecDeque;

use super::*;

const TAG: &str = "v1.0.0";

struct Repo {
    base: PathBuf,
    work: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

impl Repo {
    /// A pushed commit with a release workflow, and no tag anywhere.
    fn new(name: &str) -> Repo {
        let base =
            std::env::temp_dir().join(format!("astra-release-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let work = base.join("work");
        std::fs::create_dir_all(work.join(".github/workflows")).unwrap();
        let origin = base.join("origin.git");
        sh(&base, &["init", "-q", "--bare", origin.to_str().unwrap()]);
        sh(&work, &["init", "-q", "-b", "main"]);
        for (k, v) in [
            ("user.name", "t"),
            ("user.email", "t@example.invalid"),
            ("commit.gpgsign", "false"),
            // What an author who signs tags has set; the release tag must not
            // stop for an editor or a key.
            ("tag.gpgsign", "true"),
            ("push.followTags", "true"),
            ("core.hooksPath", "no-hooks"),
        ] {
            sh(&work, &["config", k, v]);
        }
        sh(
            &work,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        std::fs::write(
            work.join(".github/workflows/release.yml"),
            "on:\n  push:\n    tags: [\"v*\"]\n",
        )
        .unwrap();
        let repo = Repo { base, work };
        repo.commit("plugin");
        sh(&repo.work, &["push", "-q", "-u", "origin", "main"]);
        repo
    }

    fn commit(&self, what: &str) -> String {
        std::fs::write(self.work.join(what), what).unwrap();
        sh(&self.work, &["add", "-A"]);
        sh(&self.work, &["commit", "-q", "-m", what]);
        self.head()
    }

    fn head(&self) -> String {
        git_line(&self.work, &["rev-parse", "HEAD"]).unwrap()
    }

    fn origin_refs(&self) -> String {
        sh(
            &self.base.join("origin.git"),
            &["for-each-ref", "--format=%(refname) %(objectname)"],
        )
    }

    fn release(&self, opts: Options, answer: Answer, github: &mut Script) -> Result<Released> {
        run(
            &Target {
                root: &self.work,
                plugin_dir: &self.work,
                repo: "you/thing",
                tag: TAG,
            },
            opts,
            &mut || answer,
            &mut || {},
            github,
            &mut FakeClock::default(),
        )
    }
}

fn sh(dir: &Path, args: &[&str]) -> String {
    git(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e:#}"))
}

#[derive(Default)]
struct FakeClock(Duration);

impl Clock for FakeClock {
    fn elapsed(&self) -> Duration {
        self.0
    }
    fn sleep(&mut self, d: Duration) {
        assert!(!d.is_zero(), "a zero sleep is a busy loop");
        self.0 += d;
    }
}

/// Answers in order; the last one repeats.
struct Script {
    releases: VecDeque<Release>,
    runs: Runs,
    asked: u32,
}

impl Script {
    fn new(releases: &[Release]) -> Script {
        Script {
            releases: releases.iter().cloned().collect(),
            runs: Runs::NotFailed,
            asked: 0,
        }
    }
    fn ready() -> Script {
        Script::new(&[Release::Ready { url: "page".into() }])
    }
}

impl Github for Script {
    fn release(&mut self, tag: &str) -> Result<Release, ReadError> {
        assert_eq!(tag, TAG);
        self.asked += 1;
        assert!(self.asked < 1000, "the wait does not end");
        Ok(if self.releases.len() > 1 {
            self.releases.pop_front().unwrap()
        } else {
            self.releases[0].clone()
        })
    }
    fn runs(&mut self, _: &str, _: &str) -> Result<Runs, ReadError> {
        Ok(self.runs.clone())
    }
}

fn opts() -> Options {
    Options {
        yes: false,
        no_wait: false,
        timeout: Duration::from_secs(120),
    }
}

fn refusal(got: Result<Released>) -> String {
    format!("{:#}", got.expect_err("must refuse"))
}

#[test]
fn an_absent_tag_is_created_at_head_and_only_it_is_pushed() {
    let repo = Repo::new("absent");
    // An annotated tag that `push.followTags` would carry along.
    sh(
        &repo.work,
        &["tag", "--no-sign", "-a", "-m", "x", "unrelated"],
    );
    let branches = repo.origin_refs();
    let got = repo
        .release(opts(), Answer::Yes, &mut Script::ready())
        .unwrap();
    assert_eq!(
        got,
        Released {
            commit: repo.head(),
            pushed: true,
            release_url: Some("page".into())
        }
    );
    assert_eq!(
        repo.origin_refs(),
        format!("{branches}refs/tags/{TAG} {}\n", repo.head())
    );
}

#[test]
fn a_tag_already_at_head_goes_straight_to_the_wait() {
    let repo = Repo::new("resume");
    repo.release(
        Options {
            no_wait: true,
            ..opts()
        },
        Answer::Yes,
        &mut Script::ready(),
    )
    .unwrap();
    // Resuming asks nothing and needs neither a clean tree nor a workflow.
    std::fs::write(repo.work.join("scratch"), "x").unwrap();
    let got = repo
        .release(opts(), Answer::CannotAsk, &mut Script::ready())
        .unwrap();
    assert!(!got.pushed);
    assert_eq!(got.release_url.as_deref(), Some("page"));
}

#[test]
fn an_annotated_tag_on_origin_is_compared_by_its_commit() {
    let repo = Repo::new("annotated");
    sh(&repo.work, &["tag", "--no-sign", "-a", "-m", "x", TAG]);
    sh(&repo.work, &["push", "-q", "origin", TAG]);
    assert!(
        !repo
            .release(opts(), Answer::CannotAsk, &mut Script::ready())
            .unwrap()
            .pushed
    );
}

#[test]
fn a_tag_at_another_commit_is_never_moved() {
    let repo = Repo::new("elsewhere");
    repo.release(
        Options {
            no_wait: true,
            ..opts()
        },
        Answer::Yes,
        &mut Script::ready(),
    )
    .unwrap();
    let before = repo.origin_refs();
    repo.commit("more");
    sh(&repo.work, &["push", "-q", "--no-follow-tags"]);
    let got = repo.release(
        Options {
            yes: true,
            ..opts()
        },
        Answer::Yes,
        &mut Script::ready(),
    );
    let err = got.expect_err("must refuse");
    assert_eq!(crate::output::code_for(&err), 1);
    assert!(format!("{err}").contains("bump the version"), "{err}");
    assert!(
        repo.origin_refs()
            .ends_with(&before[before.find("refs/tags").unwrap()..])
    );
}

#[test]
fn a_local_tag_at_another_commit_is_not_pushed() {
    let repo = Repo::new("local-elsewhere");
    sh(&repo.work, &["tag", "--no-sign", TAG]);
    repo.commit("more");
    sh(&repo.work, &["push", "-q", "--no-follow-tags"]);
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("in this checkout"), "{msg}");
    assert!(!repo.origin_refs().contains("refs/tags"));
}

#[test]
fn a_dirty_tree_an_unpushed_head_and_a_missing_workflow_release_nothing() {
    let repo = Repo::new("dirty");
    std::fs::write(repo.work.join("untracked"), "x").unwrap();
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("uncommitted changes"), "{msg}");

    repo.commit("untracked");
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("is not pushed to origin/main"), "{msg}");

    std::fs::write(
        repo.work.join(".github/workflows/release.yml"),
        "on:\n  push:\n    tags: [\"other-v*\"]\n",
    )
    .unwrap();
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("astra-plugin init-ci"), "{msg}");
    assert!(!repo.origin_refs().contains("refs/tags"));
    assert!(sh(&repo.work, &["tag", "--list"]).is_empty());
}

#[test]
fn without_a_yes_nothing_changes() {
    let repo = Repo::new("no-tty");
    let msg = refusal(repo.release(opts(), Answer::CannotAsk, &mut Script::ready()));
    assert!(
        msg.contains(&format!("git tag {TAG} {}", repo.head())),
        "{msg}"
    );
    assert!(
        msg.contains(&format!("git push origin refs/tags/{TAG}")),
        "{msg}"
    );
    let msg = refusal(repo.release(opts(), Answer::No, &mut Script::ready()));
    assert!(msg.contains("Nothing was tagged"), "{msg}");
    assert!(sh(&repo.work, &["tag", "--list"]).is_empty());
    assert!(!repo.origin_refs().contains("refs/tags"));

    // `--yes` never asks.
    let got = repo.release(
        Options {
            yes: true,
            ..opts()
        },
        Answer::No,
        &mut Script::ready(),
    );
    assert!(got.unwrap().pushed);
}

#[test]
fn a_draft_and_a_release_without_its_bundle_are_waited_through() {
    let repo = Repo::new("draft");
    let mut github = Script::new(&[
        Release::Missing,
        Release::Draft,
        Release::NoBundle,
        Release::Ready { url: "page".into() },
    ]);
    repo.release(opts(), Answer::Yes, &mut github).unwrap();
    assert_eq!(github.asked, 4);
}

#[test]
fn a_release_that_never_gets_its_bundle_times_out_and_can_be_resumed() {
    let repo = Repo::new("timeout");
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::new(&[Release::NoBundle])));
    assert!(msg.contains("after 120s"), "{msg}");
    assert!(
        msg.contains("https://github.com/you/thing/actions"),
        "{msg}"
    );
    assert!(msg.contains("resumes"), "{msg}");
    assert!(
        !repo
            .release(opts(), Answer::CannotAsk, &mut Script::ready())
            .unwrap()
            .pushed
    );
}

#[test]
fn a_red_workflow_ends_the_wait_early() {
    let repo = Repo::new("red");
    let mut github = Script::new(&[Release::Missing]);
    github.runs = Runs::Failed {
        url: "the-run".into(),
    };
    let msg = refusal(repo.release(
        Options {
            timeout: Duration::from_secs(3600),
            ..opts()
        },
        Answer::Yes,
        &mut github,
    ));
    assert!(msg.contains("failed: the-run"), "{msg}");
    assert_eq!(github.asked, 4);
}

#[test]
fn a_tag_that_could_be_read_as_anything_else_is_refused() {
    let repo = Repo::new("names");
    for bad in [
        "-d",
        "v1;rm",
        "v1 0",
        "v1:refs/heads/main",
        "v1..2",
        "v1^{}",
    ] {
        assert!(valid_tag(&repo.work, bad).is_err(), "{bad}");
    }
    for good in ["v1.0.0", "my-plugin-v0.1.0+build.2"] {
        assert!(valid_tag(&repo.work, good).is_ok(), "{good}");
    }
}
