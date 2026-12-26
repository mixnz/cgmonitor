#!/bin/sh
# Tests install.sh against fake releases served by a fake curl.
set -u

repo_dir=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

# Creates a release fixture whose binary prints its own version.
make_release() {
    name="cgmonitor-$1-x86_64-linux"
    mkdir -p "$work/releases/$1" "$work/build/$name"
    printf '#!/bin/sh\necho %s\n' "$1" >"$work/build/$name/cgmonitor"
    chmod +x "$work/build/$name/cgmonitor"
    tar -C "$work/build" -czf "$work/releases/$1/$name.tar.gz" "$name"
    (cd "$work/releases/$1" && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
}

make_release v0.1.0
make_release v0.2.0
make_release v0.3.0
echo "0000000000000000000000000000000000000000000000000000000000000000  cgmonitor-v0.3.0-x86_64-linux.tar.gz" \
    >"$work/releases/v0.3.0/cgmonitor-v0.3.0-x86_64-linux.tar.gz.sha256"

mkdir -p "$work/fake"
cat >"$work/fake/curl" <<'EOF'
#!/bin/sh
out="" url="" format=""
while [ $# -gt 0 ]; do
    case "$1" in
        -o) out=$2; shift ;;
        -w) format=$2; shift ;;
        -*) ;;
        *) url=$1 ;;
    esac
    shift
done
case "$url" in
    */releases/latest)
        [ -n "$format" ] && printf '%s' "${url%/latest}/tag/v0.2.0" ;;
    */releases/download/*)
        cat "$FAKE_RELEASES/${url#*/releases/download/}" >"$out" 2>/dev/null || exit 22 ;;
    *) exit 22 ;;
esac
EOF
cat >"$work/fake/uname" <<'EOF'
#!/bin/sh
case "$1" in
    -s) echo "${FAKE_OS:-Linux}" ;;
    -m) echo "${FAKE_ARCH:-x86_64}" ;;
esac
EOF
chmod +x "$work/fake/curl" "$work/fake/uname"

# Runs the installer the way the README does: piped into sh.
install_into() {
    dir=$1
    shift
    PATH="$work/fake:$PATH" FAKE_RELEASES="$work/releases" CGMONITOR_INSTALL_DIR="$dir" HOME="$work/home" \
        sh -s -- "$@" <"$repo_dir/install.sh" >"$work/log" 2>&1
}

check() {
    if [ "$2" = "$3" ]; then
        echo "ok   $1"
    else
        echo "FAIL $1: expected '$3', got '$2'"
        sed 's/^/     /' "$work/log"
        failures=$((failures + 1))
    fi
}

installed_version() {
    if [ -x "$1/cgmonitor" ]; then "$1/cgmonitor"; else echo none; fi
}

install_into "$work/latest"
check "installs the latest release by default" "$(installed_version "$work/latest")" v0.2.0

install_into "$work/pinned" v0.1.0
check "installs the requested version" "$(installed_version "$work/pinned")" v0.1.0

install_into "$work/bare" 0.1.0
check "accepts a version without the v prefix" "$(installed_version "$work/bare")" v0.1.0

install_into "$work/latest" v0.1.0
check "replaces an existing install" "$(installed_version "$work/latest")" v0.1.0

install_into "$work/corrupt" v0.3.0
check "fails on a checksum mismatch" "$?" 1
check "installs nothing on a checksum mismatch" "$(installed_version "$work/corrupt")" none

install_into "$work/absent" v9.9.9
check "fails on an unknown version" "$?" 1

install_into "$work/bad" "../../etc"
check "rejects a malformed version" "$?" 1
check "explains the malformed version" "$(grep -c 'invalid version' "$work/log")" 1

FAKE_ARCH=aarch64 install_into "$work/arm"
check "refuses an unsupported machine" "$?" 1
check "installs nothing on an unsupported machine" "$(installed_version "$work/arm")" none

# The default directory is checked with commands that only record what they would do,
# so nothing is written to the real system.
mkdir -p "$work/dry"
for tool in sudo mkdir cp chmod mv; do
    printf '#!/bin/sh\necho "%s $*" >>"$FAKE_CALLS"\n' "$tool" >"$work/dry/$tool"
    chmod +x "$work/dry/$tool"
done
: >"$work/calls"
PATH="$work/dry:$work/fake:$PATH" FAKE_RELEASES="$work/releases" FAKE_CALLS="$work/calls" HOME="$work/home" \
    sh <"$repo_dir/install.sh" >"$work/log" 2>&1
check "installs to /usr/local/bin by default" \
    "$(grep -c 'mv -f /usr/local/bin/.cgmonitor.new /usr/local/bin/cgmonitor$' "$work/calls")" 1

# A fake sudo that unlocks the directory for the one command it runs.
cat >"$work/fake/sudo" <<'EOF'
#!/bin/sh
[ -n "${FAKE_SUDO_DENIES:-}" ] && exit 1
echo "$*" >>"$FAKE_LOCKED.calls"
chmod u+w "$FAKE_LOCKED"
"$@"
status=$?
chmod u-w "$FAKE_LOCKED"
exit $status
EOF
chmod +x "$work/fake/sudo"

# Root can write anywhere, so these cases only make sense as a normal user.
if [ "$(id -u)" -ne 0 ]; then
    mkdir -p "$work/locked"
    chmod 555 "$work/locked"
    export FAKE_LOCKED="$work/locked"

    FAKE_SUDO_DENIES=1 install_into "$work/locked"
    check "fails when sudo is refused" "$?" 1
    check "installs nothing when sudo is refused" "$(installed_version "$work/locked")" none
    check "shows how to install without sudo" \
        "$(grep -c 'CGMONITOR_INSTALL_DIR="$HOME/.local/bin" sh' "$work/log")" 1

    install_into "$work/locked"
    check "uses sudo for a protected directory" "$(installed_version "$work/locked")" v0.2.0

    rm -f "$work/locked.calls"
    install_into "$work/unprotected"
    check "does not use sudo for a writable directory" \
        "$([ -e "$work/locked.calls" ] && echo used || echo unused)" unused
    chmod 755 "$work/locked"
fi

mkdir -p "$work/home/.local/bin"
: >"$work/home/.local/bin/cgmonitor"
chmod +x "$work/home/.local/bin/cgmonitor"
install_into "$work/shadowed"
check "warns about an older copy in ~/.local/bin" \
    "$(grep -c "rm $work/home/.local/bin/cgmonitor" "$work/log")" 1
install_into "$work/home/.local/bin"
check "does not warn when installing over that copy" \
    "$(grep -c "rm $work/home/.local/bin/cgmonitor" "$work/log")" 0

# `cgmonitor update` tells the installer which version is running.
CGMONITOR_CURRENT=0.2.0 install_into "$work/current"
check "succeeds when already up to date" "$?" 0
check "downloads nothing when already up to date" "$(installed_version "$work/current")" none
check "says it is up to date" "$(grep -c '^cgmonitor 0.2.0 is already the latest$' "$work/log")" 1

CGMONITOR_CURRENT=0.1.0 install_into "$work/outdated"
check "updates an older version" "$(installed_version "$work/outdated")" v0.2.0

[ "$failures" -eq 0 ]
