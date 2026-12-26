#!/bin/sh
# Waits for a GitHub Actions run of one commit, using the GitHub CLI.
#
#   sh scripts/wait_ci.sh                  # CI of HEAD
#   sh scripts/wait_ci.sh v1.2.3 Release   # commit or tag, and workflow
#
# The commit must be pushed. Prints one line. Exit code: 0 success, 1 failed run,
# 2 could not tell. Needs `gh auth login` once.
set -u

fail() {
    echo "$*"
    exit 2
}

commit=$(git rev-parse --verify --quiet "${1:-HEAD}^{commit}") || fail "unknown commit: $1"
workflow=${2:-CI}
command -v gh >/dev/null || fail "gh is not installed"
gh auth status >/dev/null 2>&1 || fail "not logged in: run gh auth login"

# A run appears a few seconds after the push.
tries=0
while :; do
    id=$(gh run list --commit "$commit" --workflow "$workflow" --limit 1 \
        --json databaseId --jq '.[0].databaseId // empty') || fail "cannot list runs"
    [ -n "$id" ] && break
    tries=$((tries + 1))
    [ "$tries" -lt 12 ] || fail "no $workflow run for this commit (is it pushed?)"
    sleep 5
done

gh run watch "$id" --interval 15 >/dev/null || fail "lost track of run $id"
result=$(gh run view "$id" --json conclusion,url --jq '.conclusion + " " + .url') ||
    fail "cannot read run $id"
echo "$workflow: ${result%% *} $(echo "$commit" | cut -c1-7) ${result#* }"
[ "${result%% *}" = success ]
