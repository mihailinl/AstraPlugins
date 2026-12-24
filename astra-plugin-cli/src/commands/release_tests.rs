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
        // `origin` is a GitHub address that ssh serves from the bare repository,
        // so what `publish` reads of the remote is what an author's would say.
        let shim = base.join("ssh.sh");
        std::fs::write(
            &shim,
            format!(
                // `drop` in the directory makes a push report failure after it
                // landed; `deaf` as well makes every later read fail.
                "cmd=${{2%% *}}\nb='{}'\n[ -e \"$b/deaf-now\" ] && exit 1\n\
                 git \"${{cmd#git-}}\" '{}'\ns=$?\n\
                 if [ \"$cmd\" = git-receive-pack ] && [ -e \"$b/drop\" ]; then\n\
                 [ -e \"$b/deaf\" ] && : > \"$b/deaf-now\"\nexit 1\nfi\nexit $s\n",
                slashes(&base),
                slashes(&origin)
            ),
        )
        .unwrap();
        let ssh = format!("sh '{}'", slashes(&shim));
        sh(&work, &["config", "core.sshCommand", &ssh]);
        sh(&work, &["config", "ssh.variant", "simple"]);
        sh(
            &work,
            &["remote", "add", "origin", "git@github.com:you/thing.git"],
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
        self.release_tag(TAG, opts, answer, github)
    }

    fn release_tag(
        &self,
        tag: &str,
        opts: Options,
        answer: Answer,
        github: &mut Script,
    ) -> Result<Released> {
        run(
            &Target {
                root: &self.work,
                plugin_dir: &self.work,
                repo: "you/thing",
                tag,
                version_tag: TAG,
            },
            opts,
            &mut || answer,
            &mut || {},
            github,
            &mut FakeClock::default(),
        )
    }
}

fn slashes(path: &Path) -> String {
    path.to_str().unwrap().replace('\\', "/")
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
    /// Answers in order; `Runs::NotFailed` once they run out.
    runs: VecDeque<Runs>,
    asked: u32,
}

impl Script {
    fn new(releases: &[Release]) -> Script {
        Script {
            releases: releases.iter().cloned().collect(),
            runs: VecDeque::new(),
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
        Ok(self.runs.pop_front().unwrap_or(Runs::NotFailed))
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
            release_url: Some("page".into()),
            failed_run: None,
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
        format!("{err}").contains("git fetch origin tag v1.0.0 && git checkout v1.0.0"),
        "{err}"
    );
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
    assert!(msg.contains("git tag -d v1.0.0"), "{msg}");
    assert!(!msg.contains("git fetch"), "{msg}");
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
    assert!(msg.contains("not pushed to any branch of origin"), "{msg}");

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
    assert!(msg.contains("--no-wait"), "{msg}");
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
    github.runs = VecDeque::from([Runs::Failed {
        url: "the-run".into(),
    }]);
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

#[test]
fn a_commit_that_is_only_somewhere_else_is_never_tagged() {
    let repo = Repo::new("elsewhere-upstream");
    let private = repo.base.join("private.git");
    sh(
        &repo.base,
        &["init", "-q", "--bare", private.to_str().unwrap()],
    );
    sh(
        &repo.work,
        &["remote", "add", "private", private.to_str().unwrap()],
    );
    repo.commit("secret");
    let refuses = || {
        let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
        assert!(msg.contains("not pushed to any branch of origin"), "{msg}");
        assert!(!repo.origin_refs().contains("refs/tags"));
    };
    // HEAD tracks another remote, which has it.
    sh(
        &repo.work,
        &["push", "-q", "--no-follow-tags", "-u", "private", "main"],
    );
    refuses();
    // The upstream is a local branch that has it.
    sh(&repo.work, &["branch", "base"]);
    sh(&repo.work, &["branch", "-q", "--set-upstream-to=base"]);
    refuses();
}

#[test]
fn a_branch_rewritten_on_origin_no_longer_counts_as_pushed() {
    let repo = Repo::new("rewritten");
    let first = repo.head();
    repo.commit("withdrawn");
    sh(&repo.work, &["push", "-q", "--no-follow-tags"]);
    // Rewritten behind this checkout's back: its tracking ref still has HEAD.
    sh(
        &repo.base.join("origin.git"),
        &["update-ref", "refs/heads/main", &first],
    );
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("not pushed to any branch of origin"), "{msg}");
}

#[test]
fn a_commit_origin_has_under_a_branch_that_moved_on_is_released() {
    let repo = Repo::new("behind");
    let old = repo.head();
    let other = repo.base.join("other");
    sh(&repo.base, &["clone", "-q", "origin.git", "other"]);
    sh(&other, &["checkout", "-q", "main"]);
    for (k, v) in [
        ("user.name", "o"),
        ("user.email", "o@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        sh(&other, &["config", k, v]);
    }
    sh(&other, &["commit", "-q", "--allow-empty", "-m", "theirs"]);
    sh(
        &other,
        &["push", "-q", "--no-follow-tags", "origin", "main"],
    );
    let got = repo
        .release(opts(), Answer::Yes, &mut Script::ready())
        .unwrap();
    assert_eq!(got.commit, old);
}

#[test]
fn a_push_that_goes_somewhere_else_is_refused_or_shown() {
    let repo = Repo::new("destination");
    let fork = repo.base.join("fork.git");
    sh(
        &repo.base,
        &["init", "-q", "--bare", fork.to_str().unwrap()],
    );
    let set = |args: &[&str]| {
        sh(&repo.work, args);
    };
    let yes = Options {
        yes: true,
        ..opts()
    };
    let refused = |want: &str| {
        let msg = refusal(repo.release(yes, Answer::Yes, &mut Script::ready()));
        assert!(msg.contains(want), "{want}: {msg}");
        assert!(!msg.contains("Drop --repo"), "{msg}");
        assert!(!msg.contains("git@github.com"), "{msg}");
        assert!(sh(&repo.work, &["tag", "--list"]).is_empty(), "{msg}");
    };
    let push_url = "remote.origin.pushurl";

    set(&["config", push_url, "git@github.com:someone/else.git"]);
    refused("pushes to github.com:someone/else.git");
    set(&["config", "--unset-all", push_url]);

    let rewrite = "url.git@github.com:someone/else.git.pushInsteadOf";
    set(&["config", rewrite, "git@github.com:you/thing.git"]);
    refused("pushes to github.com:someone/else.git");
    set(&["config", "--unset-all", rewrite]);

    set(&["config", "--add", push_url, "git@github.com:you/thing.git"]);
    set(&["config", "--add", push_url, fork.to_str().unwrap()]);
    refused("2 push URLs");

    // Not GitHub: never under `--yes`, and on a question it is named.
    set(&["config", "--unset-all", push_url]);
    set(&["config", push_url, fork.to_str().unwrap()]);
    refused("not recognisably github.com/you/thing");
    let msg = refusal(repo.release(opts(), Answer::CannotAsk, &mut Script::ready()));
    assert!(msg.contains("fork.git") && !msg.contains("--yes"), "{msg}");
    let got = repo.release(opts(), Answer::Yes, &mut Script::ready());
    assert!(got.unwrap().pushed);
}

#[test]
fn a_tag_of_another_version_is_never_made() {
    let repo = Repo::new("version-tag");
    let msg = refusal(repo.release_tag("v9.9.9", opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("only makes `v1.0.0`"), "{msg}");
    assert!(sh(&repo.work, &["tag", "--list"]).is_empty());
}

#[test]
fn a_release_is_not_done_while_its_workflow_runs() {
    let repo = Repo::new("running");
    let mut github = Script::ready();
    github.runs = VecDeque::from([Runs::Running, Runs::Running]);
    repo.release(opts(), Answer::Yes, &mut github).unwrap();
    assert_eq!(github.asked, 3);
}

#[test]
fn a_push_that_fails_leaves_no_tag_this_run_made() {
    let repo = Repo::new("rejected");
    let hook = repo.base.join("origin.git/hooks/pre-receive");
    std::fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("removed again"), "{msg}");
    assert!(sh(&repo.work, &["tag", "--list"]).is_empty());

    // One the author made is theirs, and stays.
    sh(&repo.work, &["tag", "--no-sign", TAG]);
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("still in this checkout"), "{msg}");
    assert_eq!(sh(&repo.work, &["tag", "--list"]).trim(), TAG);
}

#[test]
fn a_push_that_landed_and_reported_an_error_counts_as_pushed() {
    let repo = Repo::new("dropped");
    std::fs::write(repo.base.join("drop"), "").unwrap();
    let got = repo
        .release(opts(), Answer::Yes, &mut Script::ready())
        .unwrap();
    assert!(got.pushed);
    assert!(repo.origin_refs().contains("refs/tags/v1.0.0"));
    assert_eq!(sh(&repo.work, &["tag", "--list"]).trim(), TAG);
}

#[test]
fn a_push_whose_result_cannot_be_read_keeps_the_tag() {
    let repo = Repo::new("deaf");
    std::fs::write(repo.base.join("drop"), "").unwrap();
    std::fs::write(repo.base.join("deaf"), "").unwrap();
    let msg = refusal(repo.release(opts(), Answer::Yes, &mut Script::ready()));
    assert!(msg.contains("result is unknown"), "{msg}");
    assert!(msg.contains("again is safe"), "{msg}");
    assert_eq!(sh(&repo.work, &["tag", "--list"]).trim(), TAG);
}

#[test]
fn a_release_with_a_failed_workflow_goes_on_and_says_so() {
    let repo = Repo::new("half-failed");
    let mut github = Script::ready();
    // Still running until the look that also polls for a red workflow.
    github.runs = std::iter::repeat_n(Runs::Running, 4)
        .chain([Runs::Failed {
            url: "the-run".into(),
        }])
        .collect();
    let long = Options {
        timeout: Duration::from_secs(600),
        ..opts()
    };
    let got = repo.release(long, Answer::Yes, &mut github).unwrap();
    assert_eq!(got.release_url.as_deref(), Some("page"));
    assert_eq!(got.failed_run.as_deref(), Some("the-run"));
}
