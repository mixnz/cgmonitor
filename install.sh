#!/bin/sh
# Installs a cgmonitor release binary.
#
#   sh install.sh              # latest release
#   sh install.sh v0.1.0       # a specific release
#
# CGMONITOR_INSTALL_DIR overrides the target directory (default ~/.local/bin).
set -eu

REPO_URL="https://github.com/mixnz/cgmonitor"

fail() {
    echo "cgmonitor install: $*" >&2
    exit 1
}

latest_version() {
    # The "latest" page redirects to the tag of the newest release.
    url=$(curl -fsSL -o /dev/null -w '%{url_effective}' "$REPO_URL/releases/latest") ||
        fail "cannot reach $REPO_URL"
    echo "${url##*/}"
}

main() {
    [ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] ||
        fail "only Linux x86_64 is supported"

    version=${1:-$(latest_version)}
    version="v${version#v}"
    echo "$version" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$' || fail "invalid version: $version"

    name="cgmonitor-$version-x86_64-linux"
    install_dir=${CGMONITOR_INSTALL_DIR:-$HOME/.local/bin}
    tmp_dir=$(mktemp -d)
    trap 'rm -rf "$tmp_dir"' EXIT

    for file in "$name.tar.gz" "$name.tar.gz.sha256"; do
        curl -fsSL -o "$tmp_dir/$file" "$REPO_URL/releases/download/$version/$file" ||
            fail "cannot download $file (does release $version exist?)"
    done
    (cd "$tmp_dir" && sha256sum -c "$name.tar.gz.sha256" >/dev/null) ||
        fail "checksum mismatch for $name.tar.gz"
    tar -C "$tmp_dir" -xzf "$tmp_dir/$name.tar.gz"

    # Copy next to the target, then rename, so a running cgmonitor can be replaced.
    mkdir -p "$install_dir"
    cp "$tmp_dir/$name/cgmonitor" "$install_dir/.cgmonitor.new"
    chmod 755 "$install_dir/.cgmonitor.new"
    mv -f "$install_dir/.cgmonitor.new" "$install_dir/cgmonitor"

    echo "Installed cgmonitor $version to $install_dir/cgmonitor"
    case ":$PATH:" in
        *":$install_dir:"*) ;;
        *) echo "Add $install_dir to your PATH to run it as 'cgmonitor'." ;;
    esac
}

# Everything runs from main, so a truncated download executes nothing.
main "$@"
