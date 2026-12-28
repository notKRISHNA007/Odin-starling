#!/bin/sh
# Draws page/{hud,dungeon,solve,more,terminal}.png with the mod's own drawing code,
# in a copy of the mod. Needs cargo, python3 and Pillow. From the repository's root:
#   SDK=<the sunrise source> MONOCRAFT=<Monocraft.ttc> sh art/preview/run.sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/out"
cp -r "$root/src" "$root/Cargo.toml" "$root/sunrise-mod.toml" "$work/"
[ ! -f "$root/Cargo.lock" ] || cp "$root/Cargo.lock" "$work/"
sed -i "s#path = \".sunrise/sdk/api/#path = \"${SDK:?set it to the sunrise source}/#" "$work/Cargo.toml"
cat "$here/shots.rs" >> "$work/src/lib.rs"
(cd "$work" && PREVIEW="$work/out" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}" cargo test -q preview::shots)
python3 -I "$here/shots.py" "$work/out" "$root/page"
