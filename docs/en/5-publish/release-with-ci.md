# Release with CI

This page is now part of [Publishing a plugin](../publishing.md).

This page is the reference for the shared workflow that `astra-plugin init-ci --reusable` calls.

## What CI does

This section describes `.github/workflows/plugin-release.yml` as it is written
in this repository, on `master`, at the commit `plugin-release/v1` points at —
which is the commit your `release.yml` calls.

Three jobs, and the split is the security property.

| Job | Runs your code | Holds a write token | What it does |
|---|---|---|---|
| **plan** | **no** | yes | Reads `plugin.toml` with Python's `tomllib` as *data*, checks tag == version, decides the build matrix, creates the draft Release |
| **build** (matrix) | yes | **no** | `astra-plugin check --strict`, `astra-plugin build`, verify, unpack, assert the glibc floor and the TypeScript bundle's self-containment |
| **publish** | no | yes | Re-derives every digest itself, writes `SHA256SUMS.txt`, attests, uploads, un-drafts the Release |
| **notify** | no | **no** — only `id-token: write` | Once the Release is public, sends the Astra registry one wake, never retried; never fails the run |

`plan` never executes anything out of the repository — no submodules, no
credentials persisted in `.git/config`. `build` runs your `build.rs` and your
lifecycle scripts and has no token to steal. `publish` downloads the artifacts,
hashes them itself, and attests what it hashed.

The matrix is decided from your plugin's language: `linux-x64`,
`windows-x64` and `macos-arm64` for Rust, a single `noarch` leg for TypeScript and Python.

For Rust, `[platform] os` in `plugin.toml` narrows that: `os = ["windows"]` builds only `windows-x64`, `os = ["linux", "macos"]` builds `linux-x64` and `macos-arm64`, and an absent or empty `os` builds all three. The values are `linux`, `windows` and `macos`; anything else stops the release in `plan`, before a build starts. A TypeScript or Python plugin gets its one `noarch` bundle, which every system is offered, unless `os` leaves a system out: then it gets one bundle for each system named, and nobody else is offered it.

### The registry wake: `notify`

Once your Release is public, `notify` sends one request to the Minice plugins
service: a GitHub OIDC token minted for the audience
`https://api.minice.ai/plugins/v1/author` and the fixed body
`{"schema":"astra.plugins.author-wake/1"}`. Nothing else — the tag, the
repository and the commit reach the service only as the token's own signed
claims. It tells the registry to start on your tag now, instead of when it next
looks.

- It **cannot fail your release.** Every refusal, outage and timeout ends the
  job green; the log shows the HTTP status and the answer's schema or refusal
  token, nothing more.
- It holds `id-token: write` and nothing else, checks out nothing, downloads
  nothing and runs none of your code. Your `release.yml` already grants
  `id-token: write` for the attestation, so nothing in it changes.
- It sends nothing from a fork, from a private or internal repository, or in a
  run a tag push did not start.
- `wake-registry: false` under `with:` turns the wake off; the registry still
  finds the tag on its own, later.

### What lands on the Release

| Asset | |
|---|---|
| `<id>-<version>-linux-x64.astraplugin` | one per platform key |
| `<id>-<version>-windows-x64.astraplugin` | |
| `<id>-<version>-macos-arm64.astraplugin` | built on `macos-15`; the build checks arm64 Mach-O and a valid code signature |
| `<id>-<version>.sigstore.jsonl` | the attestation bundle, so a user with no network to GitHub can still check |
| `SHA256SUMS.txt` | the same digests the registry records |

The Release becomes visible only once every asset is attached.

### Reproducibility

`astra-plugin build --reproducible` asserts deterministic packing: sorted
entries, a fixed mtime, a fixed compression level. Two builds from the same
inputs produce the same sha256. CI runs a reproducibility canary on every
release, which is what makes a third party's re-build meaningful.

## Things that go wrong

| Symptom | Cause |
|---|---|
| The workflow never starts | `on: push: tags:` and `tag-prefix:` disagree. A glob narrower than the prefix never fires |
| "tag does not match the manifest version" | Run `astra-plugin version <v>` and commit before tagging |
| The Linux build fails on a missing header | Set `linux-packages: "libasound2-dev pkg-config"` in the caller workflow |
| The bundle is unattested | The repository is private |
| `MODULE_NOT_FOUND` at first launch | A TypeScript dependency the bundler could not follow. CI asserts against this; check the bundler's externals |
| A glibc error on a user's machine | Something in the archive needs a symbol above `GLIBC_2.39`. CI asserts this too |
| `invalid value workflow reference` before any job starts | The pin names a commit that does not carry `plugin-release.yml`. Re-run `astra-plugin init-ci` to repin to `plugin-release/v1` |

More: [troubleshooting](../6-operate/troubleshooting.md).
