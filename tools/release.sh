#!/bin/sh
# Ships an update, in one command. Everything after the tag it pushes is the release
# workflow's work: it packs, publishes this repository's release, and publishes each
# plugin to a repository of its own (see ../README.md).
#
#   tools/release.sh "what changed"                  # every plugin changed since the last tag
#   tools/release.sh "what changed" page-manager     # just the ones named
#
# Needs push access (SSH, as usual) and the rustup toolchain's cargo on the PATH (the
# Homebrew one has no WebAssembly std); the script puts it there itself.

set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"

msg="${1:-}"
[ $# -gt 0 ] && shift
plugins="$*"
[ -n "$msg" ] || msg="update"

# the plugins changed since the last tag, if none were named
if [ -z "$plugins" ]; then
    last=$(git describe --tags --abbrev=0 2>/dev/null || true)
    if [ -n "$last" ]; then
        plugins=$(git diff --name-only "$last"..HEAD | cut -d/ -f1 | sort -u |
            while read -r d; do [ -f "$d/manifest.json" ] && echo "$d"; done || true)
    else
        plugins=$(ls -d */ | tr -d /)
    fi
    if [ -z "$plugins" ]; then
        echo "nothing to release: no plugin changed since $last"
        exit 1
    fi
fi

echo "releasing: $plugins"
for p in $plugins; do
    python3 - "$p" <<'EOF'
import json, sys
path = sys.argv[1] + "/manifest.json"
m = json.load(open(path))
parts = m["version"].split(".")
parts[2] = str(int(parts[2]) + 1)
m["version"] = ".".join(parts)
json.dump(m, open(path, "w"), indent=2)
open(path, "a").write("\n")
print(" ", sys.argv[1], m["version"])
EOF
done

# packed again, so the dist kept in the repository is what the tags say it is
procraft="${PROCRAFT:-$PWD/../procraft}"
for d in save-folder canvas-extend page-manager comic-work; do
    python3 "$procraft/tools/pack_plugin_v2.py" "$PWD/$d" --out "$PWD/dist" >/dev/null
    echo "  packed $d"
done

git add -A
git commit -m "$msg"
tag="v$(git tag --sort=-v:refname | head -1 | sed 's/^v//' | awk -F. '{printf "%d.%d.%d", $1, $2, $3 + 1}')"
git tag "$tag"
git push origin main "$tag"
echo "pushed $tag — the release workflow takes it from here"
