#!/usr/bin/env bash
# Finds build output that worktrees of this repository no longer use. Each one
# holds 5 to 20 GB, and cargo never removes it.
#
#   scripts/prune-targets.sh            list idle target folders and their sizes
#   scripts/prune-targets.sh --delete   delete them
#   scripts/prune-targets.sh --days 7   count as idle after 7 days, not 2
#
# Only build output goes. Sources, branches and worktrees stay, and the next
# build in that worktree starts from nothing.
set -euo pipefail

days=2
delete=false
while (($#)); do
    case "$1" in
        --delete) delete=true ;;
        --days)
            days=${2:-}
            if [[ ! $days =~ ^[1-9][0-9]*$ ]]; then
                echo "--days needs a whole number above 0" >&2
                exit 2
            fi
            shift
            ;;
        *)
            echo "usage: $0 [--days N] [--delete]" >&2
            exit 2
            ;;
    esac
    shift
done

here=$(git rev-parse --show-toplevel)
total=0
while IFS= read -r line; do
    [[ $line == "worktree "* ]] || continue
    worktree=${line#worktree }
    target="$worktree/target"
    # Cargo writes this file into every target folder. Without it, or behind a
    # link, the folder is something else.
    if [[ $worktree == "$here" || -L $target || ! -f $target/CACHEDIR.TAG ]]; then
        continue
    fi
    # Each build adds files to folders at most three levels down.
    if [[ -n $(find "$target" -maxdepth 3 -mtime "-$days" -print -quit) ]]; then
        continue
    fi
    size=$(du -sk "$target" | cut -f1)
    total=$((total + size))
    printf '%5d MB  %s\n' "$((size / 1024))" "$target"
    if $delete; then
        rm -rf -- "$target"
    fi
done < <(git worktree list --porcelain)

if $delete; then
    echo "Deleted $((total / 1024)) MB"
else
    echo "$((total / 1024)) MB idle for $days days or more. Add --delete to remove it."
fi
