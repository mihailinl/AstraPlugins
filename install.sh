#!/bin/sh
# Install the released `astra-plugin` CLI on Linux x64 or macOS arm64:
#
#   curl -fsSL https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.sh | sh
#
# It takes the highest stable `cli-v*` release (this repository releases other
# things too, so GitHub's "Latest" is not the CLI), checks the archive against
# that release's SHA256SUMS.txt, and installs to ~/.local/bin. No sudo.
# ASTRA_PLUGIN_VERSION=0.5.2 installs that version instead.
#
# Everything runs from `main`, called on the last line: a download cut short
# defines half a function and runs nothing.
set -eu

main() {
    repo=mihailinl/AstraPlugins
    # The two overrides are for tools/test_install.py.
    api=${ASTRA_INSTALL_API:-"https://api.github.com/repos/$repo/releases?per_page=100&page="}
    downloads=${ASTRA_INSTALL_DOWNLOADS:-"https://github.com/$repo/releases/download"}

    os=$(uname -s)
    arch=$(uname -m)
    case "$os/$arch" in
        Linux/x86_64 | Linux/amd64) target=linux-x64-musl ;;
        Darwin/arm64) target=macos-arm64 ;;
        # A Rosetta shell on Apple Silicon says x86_64.
        Darwin/x86_64)
            [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] || unsupported
            target=macos-arm64
            ;;
        *) unsupported ;;
    esac
    command -v tar >/dev/null 2>&1 || die "tar is needed"

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 1' HUP INT TERM

    version=${ASTRA_PLUGIN_VERSION:-}
    version=${version#cli-v}
    [ -n "$version" ] || version=$(latest_version)
    case "$version" in
        *[!0-9A-Za-z.+-]* | "") die "'$version' is not a version" ;;
    esac

    name="astra-plugin-$version-$target"
    asset="$name.tar.gz"
    base="$downloads/cli-v$version"
    fetch "$base/SHA256SUMS.txt" "$tmp/SHA256SUMS.txt" ||
        die "could not download the checksums of cli-v$version ($base/SHA256SUMS.txt)"
    want=$(awk -v f="$asset" '$2 == f || $2 == "*" f { print $1 }' "$tmp/SHA256SUMS.txt")
    [ -n "$want" ] || die "cli-v$version lists no $asset in SHA256SUMS.txt, so it has no build for
this platform. Pick another with ASTRA_PLUGIN_VERSION, or: cargo install astra-plugin-cli --locked"
    fetch "$base/$asset" "$tmp/$asset" || die "could not download $base/$asset"
    got=$(sha256 "$tmp/$asset")
    [ "$got" = "$want" ] || die "checksum mismatch for $asset: SHA256SUMS.txt says $want,
the download is $got. Nothing was installed."

    tar -xzf "$tmp/$asset" -C "$tmp" "$name/astra-plugin"
    bin="$HOME/.local/bin"
    mkdir -p "$bin"
    # Through a second name, so replacing a running binary cannot half-write it.
    cp "$tmp/$name/astra-plugin" "$bin/.astra-plugin.new"
    chmod 0755 "$bin/.astra-plugin.new"
    mv -f "$bin/.astra-plugin.new" "$bin/astra-plugin"
    echo "Installed astra-plugin $version to $bin/astra-plugin"
    case ":$PATH:" in
        *":$bin:"*) ;;
        *) echo "$bin is not on your PATH. Add this to your shell's profile:
    export PATH=\"\$HOME/.local/bin:\$PATH\"" ;;
    esac
}

unsupported() {
    die "there is no released binary for $os $arch. With Rust and protoc installed:
    cargo install astra-plugin-cli --locked"
}

die() {
    echo "install.sh: $*" >&2
    exit 1
}

fetch() { # url file
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL --retry 2 -o "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q -O "$2" "$1"
    else
        die "curl or wget is needed"
    fi
}

sha256() { # file
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d' ' -f1
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | cut -d' ' -f1
    else
        die "sha256sum or shasum is needed to check the download"
    fi
}

# The highest X.Y.Z among the `cli-vX.Y.Z` releases that are not drafts or
# marked as prereleases. A tag with a suffix does not match either.
latest_version() {
    : >"$tmp/versions"
    page=1
    while [ "$page" -le 10 ]; do
        fetch "$api$page" "$tmp/releases.json" ||
            die "could not list releases ($api$page). GitHub limits anonymous requests; wait, or
set ASTRA_PLUGIN_VERSION=<version>."
        # GitHub writes a release's `draft` and `prerelease` after its tag.
        grep -oE '"(tag_name|draft|prerelease)": *("[^"]*"|true|false)' "$tmp/releases.json" \
            >"$tmp/fields" || break
        awk -F'"' '
            $2 == "tag_name" { if (tag != "") print tag; tag = $4; next }
            /true$/ { tag = "" }
            END { if (tag != "") print tag }
        ' "$tmp/fields" |
            sed -n 's/^cli-v\([0-9]*\.[0-9]*\.[0-9]*\)$/\1/p' >>"$tmp/versions"
        page=$((page + 1))
    done
    [ -s "$tmp/versions" ] || die "found no cli-v release"
    sort -t. -k1,1n -k2,2n -k3,3n "$tmp/versions" | tail -n 1
}

main "$@"
