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
        cp "$FAKE_RELEASES/${url#*/releases/download/}" "$out" 2>/dev/null || exit 22 ;;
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
    PATH="$work/fake:$PATH" FAKE_RELEASES="$work/releases" CGMONITOR_INSTALL_DIR="$dir" \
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

[ "$failures" -eq 0 ]
