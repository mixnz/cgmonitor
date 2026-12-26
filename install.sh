#!/bin/sh
# Installs a cgmonitor release binary.
#
#   sh install.sh              # latest release
#   sh install.sh v0.1.0       # a specific release
#
# CGMONITOR_INSTALL_DIR overrides the target directory (default /usr/local/bin).
# sudo is used only to write into a directory the current user cannot write to.
# CGMONITOR_CURRENT is set by `cgmonitor update`: nothing is done if it is already that version.
set -eu

REPO_URL="https://github.com/mixnz/cgmonitor"
RAW_URL="https://raw.githubusercontent.com/mixnz/cgmonitor/master"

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

# Whether files can be created in the directory, or in the parent that would hold it.
can_write() {
    dir=$1
    while [ ! -e "$dir" ]; do
        dir=$(dirname "$dir")
    done
    [ -w "$dir" ]
}

main() {
    [ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] ||
        fail "only Linux x86_64 is supported"

    version=${1:-$(latest_version)}
    version="v${version#v}"
    echo "$version" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$' || fail "invalid version: $version"

    if [ "v${CGMONITOR_CURRENT:-}" = "$version" ]; then
        echo "cgmonitor ${version#v} is already the latest"
        return
    fi

    name="cgmonitor-$version-x86_64-linux"
    install_dir=${CGMONITOR_INSTALL_DIR:-/usr/local/bin}
    tmp_dir=$(mktemp -d)
    trap 'rm -rf "$tmp_dir"' EXIT

    for file in "$name.tar.gz" "$name.tar.gz.sha256"; do
        curl -fsSL -o "$tmp_dir/$file" "$REPO_URL/releases/download/$version/$file" ||
            fail "cannot download $file (does release $version exist?)"
    done
    (cd "$tmp_dir" && sha256sum -c "$name.tar.gz.sha256" >/dev/null) ||
        fail "checksum mismatch for $name.tar.gz"
    tar -C "$tmp_dir" -xzf "$tmp_dir/$name.tar.gz"

    run_as=""
    if ! can_write "$install_dir"; then
        command -v sudo >/dev/null ||
            fail "cannot write to $install_dir and sudo is not installed. Install into ~/.local/bin:
  curl -fsSL $RAW_URL/install.sh | CGMONITOR_INSTALL_DIR=\"\$HOME/.local/bin\" sh"
        run_as=sudo
        echo "Writing to $install_dir needs sudo."
    fi

    # Copy next to the target, then rename, so a running cgmonitor can be replaced.
    {
        $run_as mkdir -p "$install_dir" &&
            $run_as cp "$tmp_dir/$name/cgmonitor" "$install_dir/.cgmonitor.new" &&
            $run_as chmod 755 "$install_dir/.cgmonitor.new" &&
            $run_as mv -f "$install_dir/.cgmonitor.new" "$install_dir/cgmonitor"
    } || fail "cannot install into $install_dir. Without sudo, install into ~/.local/bin:
  curl -fsSL $RAW_URL/install.sh | CGMONITOR_INSTALL_DIR=\"\$HOME/.local/bin\" sh"

    echo "Installed cgmonitor $version to $install_dir/cgmonitor"
    case ":$PATH:" in
        *":$install_dir:"*) ;;
        *) echo "Add $install_dir to your PATH to run it as 'cgmonitor'." ;;
    esac

    # Earlier installers used ~/.local/bin, which usually comes first in PATH.
    old_copy="${HOME:-}/.local/bin/cgmonitor"
    if [ "$install_dir/cgmonitor" != "$old_copy" ] && [ -x "$old_copy" ]; then
        echo "An older copy would run instead of this one. Remove it with: rm $old_copy"
    fi
}

# Everything runs from main, so a truncated download executes nothing.
main "$@"
