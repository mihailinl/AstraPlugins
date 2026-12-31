# Publishing a plugin

**The whole path, from an empty directory to a plugin users can install.** It is
written for a person or for their AI agent: run the commands in order.

A release is a tag in your public GitHub repository with the built
`.astraplugin` files attached to its GitHub Release. The registry reads those
files and nothing else: pushing source, or sending somebody a bundle, publishes
nothing. You also need a Minice account.

## 1 · Install the CLI

Linux x64 or macOS arm64:

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```bash
curl -fsSL https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.sh | sh
```

Windows x64, in PowerShell:

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```powershell
irm https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.ps1 | iex
```

Other platforms and building from source: [Install the CLI](install-cli.md).

`publish` creates the tag itself from 0.6.0. If
`astra-plugin publish --help` lists no `--yes`, your release is older: push the
tag yourself (`git tag v0.1.0 && git push origin v0.1.0`), wait for the
GitHub Release, then run `publish`.

## 2 · Create the plugin and its release workflow

<!-- doctest: cli -->
```bash
astra-plugin new dice-roller
cd dice-roller
astra-plugin test .
astra-plugin init-ci
```

Before you go on, set `author`, `description` (in English) and `license` in
`plugin.toml`. All three end up on your store card, and the licence must be on
the registry's open-source allowlist.

**If your plugin sells something,** a subscription for example, say so in
`description` or at the top of the README, and leave the offer out in the Steam
version of Astra: [how a plugin tells](3-reference/environment.md#where-the-plugin-runs).

`init-ci` writes `.github/workflows/release.yml`, a workflow that is yours to
edit: on a version tag it builds the bundles and creates the GitHub Release.
**Any other CI, or a release by hand, works just as well**, as long as each
asset is named `<id>-<version>-<target>.astraplugin`, which is what
`astra-plugin build` writes. `init-ci --reusable` writes a short caller of
Astra's shared workflow instead.

A build attestation is optional. The workflow adds one, and the listing shows
it as a badge; a release without one publishes all the same.

In a repository with several plugins, run `init-ci` in each plugin's directory.
Each gets its own tag prefix, `<id>-v`.

## Bind your repository

A listing belongs to a Minice account, and one line in your repository says
which. Push the repository to GitHub, public. Then sign in at
https://astra.minice.ai/plugins with the account that will publish, mint a
binding token for the repository, and:

<!-- doctest: cli -->
```bash
astra-plugin init-ci --binding <token>
git add .well-known .github && git commit -m "Bind and add the release workflow" && git push
```

The token is written as the first line of `.well-known/astra-plugin-owner` at
the repository root, and must be in the commit you tag. It is public and
authenticates no release, so **never merge a binding line you did not mint**.
A minted token
expires 30 days after its mint unless a live submission names it or its line is
on the repository's default branch when the rule is applied; one without the
line on the default branch mints again.

Renaming or transferring the repository strands installed copies: they stop
receiving updates until reinstalled.

## 3 · Publish

<!-- doctest: cli -->
```bash
astra-plugin publish
```

One command, in this order:

1. runs every check that can run locally (`--dry-run` runs only these);
2. if `origin` has no tag for this version, asks, then tags `HEAD` and pushes
   that one tag. The tree must be clean and `HEAD` pushed to `origin`;
3. waits for the GitHub Release and its bundles (`--timeout <minutes>`, or
   `--no-wait`);
4. opens the panel's submission page, for example
   https://astra.minice.ai/plugins/_/submit?repo=you/dice-roller&tag=v0.1.0.

You press **Submit** there, signed in to the account the repository is bound to.

It never commits, never pushes a branch and never moves a tag. Run it again to
resume. Without a terminal it changes nothing unless you pass `--yes`.
`--print-url` only prints the link. `astra-plugin check --tag v0.1.0` reads the
binding line back from the tag, as the registry will.

**Every release after the first:**

<!-- doctest: cli -->
```bash
astra-plugin version 0.2.0
git commit -am "release 0.2.0" && git push
astra-plugin publish
```

A listed plugin needs no submission: the registry finds the new tag within about
half an hour, so you can close the page.

## What happens next

A release that passes every automatic check is **published at once**, a first
listing included, and marked *not reviewed by Astra moderators*. From the Astra
release that shows the mark, users see a warning until a moderator reviews that
version. Reviewed means a moderator read it, nothing more.

Three things wait for a moderator: a release from another repository or account
than the listing's, a binding line with a different token, and a plugin asking
for `dom_access`.

Problems in translations or card text, a third party's trademark in the name,
and a bundle for an unsupported platform are warnings, and the release still
publishes.

The panel shows the state, and notices reach your Minice account's e-mail:

| State | Means |
|---|---|
| `received` | Accepted, not read yet |
| `checking` | The bot is verifying the release |
| `held` | A moderator has to decide |
| `approved` | A moderator approved it; it publishes next |
| `delayed` | Publishes at the time shown. Nothing new waits here |
| `published` | Committed to the registry |
| `served` | In the signed catalogue Astra installs from |
| `refused` | A check failed; the panel names the code |
| `stopped` | You stopped it before it published |

Stop, yank, appeal and report are in the panel too. A yank cannot be undone.

## When it is refused

From `publish` itself:

| Message | Fix |
|---|---|
| no workflow in .github/workflows starts on the tag | `astra-plugin init-ci`, commit, push |
| uncommitted changes, or HEAD is not pushed | Commit and `git push` |
| the tag already exists at another commit | `astra-plugin version <next>`, commit, push |
| there is no terminal to ask on | Add `--yes` |
| the workflow failed | Re-run it on GitHub if it was flaky; otherwise fix, bump the version |
| no release after the timeout | Look at the Actions tab, then run `publish` again |

From the registry, shown in the panel with a code. **Recheck** reads the same
tag again, for a fix outside it such as a missing asset. A fix to anything
inside the tagged commit or its bundles needs a new version.

| Code | Fix |
|---|---|
| `B_UNBOUND` | No binding line in the tagged commit: [bind](#bind-your-repository), tag a new version |
| `B_BINDING_MALFORMED` | `init-ci --binding <token>` rewrites the line; new version |
| `B_BINDING_UNUSABLE` | Mint a new token for this repository; new version |
| `B_BINDING_INVALID` | The token is unknown, revoked, expired or for another repository: mint a new one |
| `B_ACCOUNT_INELIGIBLE` | The account may not publish; fix it, then Recheck |
| `B_OWNER_CHANGED` | The repository changed owner; a moderator decides |
| `B_REPOSITORY_RECYCLED` | The name now points at another repository; only a moderator can reset the listing |
| `E_RELEASE_NOT_FOUND` | Publish the draft release, make the repository public, Recheck |
| `E_NO_BUNDLE_ASSETS` | Attach the `.astraplugin` files, Recheck |
| `E_ASSET_FILENAME` | Name the assets as `astra-plugin build` does; new version |
| `E_VERSION_NOT_NEW` | Bump the version |
| `E_LICENSE_NOT_ALLOWED` | Use a licence from the allowlist; new version |
| `E_METADATA_MISSING` | Fill in `description` and `author`; new version |
| `E_ID_RESERVED` / `E_TYPOSQUAT_COLLISION` | Choose another id |
| `E_HOST_RPC_UNDECLARED` | Declare the capability the call needs; new version |
| `E_ATTESTATION_INVALID` | An attached attestation does not verify: rebuild in CI, new version |

Every code is in the registry's
[BOT-CHECKS.md](https://github.com/mihailinl/astra-registry/blob/main/docs/BOT-CHECKS.md),
and the rules are in its
[POLICY.md](https://github.com/mihailinl/astra-registry/blob/main/docs/POLICY.md).

## Give an agent access

With an **agent key** an agent can also do the two panel steps: mint the binding
and submit. Create the key on the Minice site's key list, signed in to the
account that owns the listing, and choose its repositories: a list is safer than
a whole GitHub owner, which lets every writer there publish under your name.
Put it in the agent's environment as `ASTRA_AGENT_KEY`:

<!-- doctest: cli -->
```bash
astra-plugin init-ci --agent-key
astra-plugin publish --agent-key --yes
```

Commit and push the binding line between the two. Only `--agent-key` uses the
key; `--dry-run` never does. It can do nothing else: no yank, stop, appeal or
reading.

The CLI reads the key from the variable or from one line of standard input,
keeps it for one run and writes it nowhere. **Never commit it or put it on a
command line.** Revoke a leaked one on the key list; that also withdraws what it
submitted and the unused tokens it minted. `not_owner` means the key's scope
does not cover the repository, and `429` means wait a minute.

## What establishes trust

The registry countersigns the SHA-256 of each file, and Astra installs what
matches. No key you hold is involved: `astra-plugin keygen` and `sign` are not
needed to publish. **None of this says the code is safe.** A plugin is a native
program with the user's full privileges. See
[the security model](1-orientation/security.md).

## See also

- [Sideload a source directory](5-publish/sideload.md), the authoring loop
- [Install a local `.astraplugin` file](5-publish/local-install.md)
- [`spec/bundle-v2.md`](spec/bundle-v2.md), the bundle format
