#!/usr/bin/env bash
# Pushes pictures to the branch pr-assets/<name> and prints the Markdown that shows them.
# The working tree, the index and the current branch stay as they are.
set -euo pipefail

if (($# < 3)); then
    echo "usage: publish.sh <name> <commit message> <file>..." >&2
    exit 2
fi
name=$1 message=$2
shift 2

branch="pr-assets/$name"
url=$(git remote get-url origin)
url=${url%.git}
url="https://github.com/${url##*github.com[:/]}"

GIT_INDEX_FILE=$(mktemp -u)
export GIT_INDEX_FILE
trap 'rm -f "$GIT_INDEX_FILE"' EXIT

parent=()
if git fetch --quiet origin "$branch" 2>/dev/null; then
    parent=(-p "$(git rev-parse FETCH_HEAD)")
    git read-tree FETCH_HEAD
fi

for file in "$@"; do
    target=$(basename "$file")
    if [[ -n $(git ls-files -- ":/$target") ]]; then
        echo "$target is already on $branch: give the new take a new name" >&2
        exit 1
    fi
    blob=$(git hash-object -w -- "$file")
    git update-index --add --cacheinfo "100644,$blob,$target"
done

commit=$(git commit-tree "$(git write-tree)" "${parent[@]}" -m "$message")
git push --quiet origin "$commit:refs/heads/$branch"

for file in "$@"; do
    target=$(basename "$file")
    echo "![TODO: what it shows]($url/raw/$branch/$target)"
done
