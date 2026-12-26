#!/bin/sh
# Tests scripts/wait_ci.sh against a fake gh; no network access, no waiting.
set -u

repo_dir=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

cat >"$work/gh" <<'EOF'
#!/bin/sh
echo "$*" >>"$FAKE_CALLS"
case "$1 $2" in
    "auth status") exit "${FAKE_AUTH:-0}" ;;
    "run list") echo "${FAKE_ID-42}" ;;
    "run watch") exit "${FAKE_WATCH:-0}" ;;
    "run view") echo "${FAKE_RESULT:-success https://example.invalid/run}" ;;
esac
EOF
# Waiting for a run to appear must not slow the test down.
printf '#!/bin/sh\n' >"$work/sleep"
chmod +x "$work/gh" "$work/sleep"

run() {
    : >"$work/calls"
    (cd "$repo_dir" && PATH="$work:$PATH" FAKE_CALLS="$work/calls" sh scripts/wait_ci.sh "$@") >"$work/log" 2>&1
    status=$?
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

head=$(git -C "$repo_dir" rev-parse HEAD)

run
check "succeeds for a green run" "$status" 0
check "prints the result in one line" "$(cat "$work/log")" \
    "CI: success ${head%"${head#???????}"} https://example.invalid/run"
check "asks for HEAD and the CI workflow" \
    "$(grep -c "^run list --commit $head --workflow CI " "$work/calls")" 1

run HEAD Release
check "takes another workflow" "$(grep -c -- '--workflow Release ' "$work/calls")" 1

FAKE_RESULT="failure https://example.invalid/run" run
check "fails for a red run" "$status" 1

FAKE_ID="" run
check "gives up when there is no run" "$status" 2

FAKE_WATCH=1 run
check "cannot tell when watching breaks" "$status" 2

FAKE_AUTH=1 run
check "needs a login" "$status" 2
check "says how to log in" "$(grep -c 'gh auth login' "$work/log")" 1

run no-such-commit
check "rejects an unknown commit" "$status" 2

[ "$failures" -eq 0 ]
