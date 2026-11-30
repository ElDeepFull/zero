#!/bin/sh
# Install the workflow kit into a project.
#
# Usage:
#   ./install.sh <project-dir> [base-dir]
#
#   project-dir   where WORKFLOW.md and the templates land
#   base-dir      "docs" (default) or ".workflow" when docs/ is a published site
#
# The installer never overwrites: an existing file is left alone and reported, so re-running it
# on a project that already has the workflow is harmless.

set -eu

SRC="$(cd "$(dirname "$0")" && pwd)"
PROJECT="${1:?usage: install.sh <project-dir> [base-dir]}"
BASE="${2:-docs}"

mkdir -p "$PROJECT"

copy_if_absent() {
    src="$1"
    dst="$2"
    if [ -e "$dst" ]; then
        echo "skip (already present): $dst"
    else
        mkdir -p "$(dirname "$dst")"
        cp "$src" "$dst"
        echo "installed: $dst"
    fi
}

copy_if_absent "$SRC/WORKFLOW.md" "$PROJECT/WORKFLOW.md"
copy_if_absent "$SRC/templates/spec.md" "$PROJECT/$BASE/templates/spec.md"
copy_if_absent "$SRC/templates/scope.md" "$PROJECT/$BASE/templates/scope.md"

mkdir -p "$PROJECT/$BASE/specs" "$PROJECT/$BASE/scope"

echo
echo "done. Start at $PROJECT/WORKFLOW.md."
echo "Created (empty): $PROJECT/$BASE/specs and $PROJECT/$BASE/scope"
