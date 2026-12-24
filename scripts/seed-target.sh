#!/usr/bin/env bash
# Gives a new worktree the compiled dependencies of another one, so its first
# build compiles only this repository's crates.
#
#   scripts/seed-target.sh            take them from the worktree built last
#   scripts/seed-target.sh <folder>   take them from this worktree
#
# The copy shares its blocks with the original (APFS, Btrfs, XFS), so it takes
# no space until something is rebuilt. Both worktrees must be on one volume.
set -euo pipefail

here=$(git rev-parse --show-toplevel)
if [[ -e $here/target ]]; then
    echo "seed-target: $here/target exists already, nothing to do"
    exit 0
fi

source=${1:-}
if [[ -z $source ]]; then
    newest=0
    while IFS= read -r line; do
        [[ $line == "worktree "* ]] || continue
        built="${line#worktree }/target/debug/build"
        # GNU stat takes -c, BSD stat takes -f.
        changed=$(stat -c %Y "$built" 2>/dev/null || stat -f %m "$built" 2>/dev/null || echo 0)
        if ((changed > newest)); then
            newest=$changed
            source=${line#worktree }
        fi
    done < <(git worktree list --porcelain)
fi
if [[ -z $source || ! -f $source/target/CACHEDIR.TAG || ! -d $source/target/debug/build ]]; then
    echo "seed-target: no built worktree to copy from" >&2
    exit 1
fi

# Across volumes, macOS would quietly write gigabytes instead of cloning.
device() {
    stat -c %d "$1" 2>/dev/null || stat -f %d "$1"
}
if [[ $(device "$source/target") != "$(device "$here")" ]]; then
    echo "seed-target: $source is on another volume, nothing copied" >&2
    exit 1
fi

# Cargo holds these while it builds, so the copy never sees half a crate.
if command -v flock >/dev/null; then lock=flock; else lock=lockf; fi
if [[ -f $source/target/debug/.cargo-lock ]]; then
    exec 8<"$source/target/debug/.cargo-lock"
    "$lock" 8
fi
if [[ -f $source/target/debug/.cargo-build-lock ]]; then
    exec 9<"$source/target/debug/.cargo-build-lock"
    "$lock" 9
fi

if [[ $(uname) == Darwin ]]; then
    clone=(cp -c -R -p)
else
    clone=(cp --reflink=always -R -p)
fi
# Same crates under another path get the same names, and cargo tells a stale one
# from a fresh one by file times. A crate of this repository built from other
# sources could pass as fresh, so none is copied.
own=()
while IFS= read -r name; do
    own+=("$name")
done < <(sed -n 's/^name = "\(.*\)"$/\1/p' "$here"/crates/*/Cargo.toml | sort -u)

stage=$(mktemp -d "$here/.seed-target.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
mkdir -p -- "$stage/debug/build"
cp -p -- "$source/target/CACHEDIR.TAG" "$stage/"
if [[ -f $source/target/.rustc_info.json ]]; then
    cp -p -- "$source/target/.rustc_info.json" "$stage/"
fi

copied=0
for folder in "$source"/target/debug/build/*/; do
    folder=${folder%/}
    name=${folder##*/}
    for crate in "${own[@]}"; do
        [[ $name != "$crate" ]] || continue 2
    done
    "${clone[@]}" "$folder" "$stage/debug/build/"
    copied=$((copied + 1))
done
mv -- "$stage" "$here/target"
trap - EXIT
echo "seed-target: copied $copied dependencies from $source"
