#!/usr/bin/env bash
# Builds glisk (the workspace's crates/glisk-cli) and installs it for Herdr:
#   - the `glisk` program into PREFIX/bin (default ~/.local/bin),
#   - the Herdr mod into $HERDR_APP_HOME/mods/glisk (default ~/.config/herdr-app/mods/glisk),
#   - the bundled widgets into $GLISK_LIBRARY (default ~/.local/share/glisk/library),
#     never overwriting a widget already there.
# An existing mod and program are backed up first, into $HERDR_APP_HOME/backup-glisk-DATE.
#
#   ./install.sh [--prefix DIR] [--no-library]
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
prefix=$HOME/.local
library=1
while [[ $# -gt 0 ]]; do
  case $1 in
    --prefix) prefix=${2:?--prefix needs a folder}; shift 2 ;;
    --prefix=*) prefix=${1#--prefix=}; shift ;;
    --no-library) library=; shift ;;
    -h|--help) sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "install.sh: unknown option $1" >&2; exit 2 ;;
  esac
done
app_home=${HERDR_APP_HOME:-$HOME/.config/herdr-app}
lib_dir=${GLISK_LIBRARY:-$HOME/.local/share/glisk/library}
bin_dir=$prefix/bin
mod_dir=$app_home/mods/glisk

command -v cargo >/dev/null || { echo "install.sh: cargo is needed (https://rustup.rs)" >&2; exit 1; }

echo "building glisk..."
(cd "$here" && cargo build --release --locked -p glisk)
built=${CARGO_TARGET_DIR:-$here/target}/release/glisk
[[ -x $built ]] || { echo "install.sh: no program at $built after the build" >&2; exit 1; }

# back up what is replaced
backup=$app_home/backup-glisk-$(date +%Y%m%d-%H%M%S)
if [[ -e $mod_dir || -e $bin_dir/glisk ]]; then
  mkdir -p "$backup"
  [[ -e $mod_dir ]] && cp -a "$mod_dir" "$backup/mod"
  [[ -e $bin_dir/glisk ]] && cp -a "$bin_dir/glisk" "$backup/glisk"
  echo "backed up the old copy to $backup"
fi

mkdir -p "$bin_dir"
install -m755 "$built" "$bin_dir/glisk"
echo "installed $bin_dir/glisk"

mkdir -p "$app_home/mods"
rm -rf "$mod_dir"
mkdir -p "$mod_dir"
cp -r "$here/mod/." "$mod_dir/"
"$bin_dir/glisk" icons "$mod_dir/icons" >/dev/null
echo "installed the Herdr mod in $mod_dir"

if [[ -n $library ]]; then
  mkdir -p "$lib_dir"
  # a widget of the same name already there is the person's own and stays (a loop rather than
  # `cp -n`, whose exit status and warnings differ between GNU coreutils versions and macOS)
  (cd "$here/library" && find . -type d) | while IFS= read -r d; do mkdir -p "$lib_dir/$d"; done
  (cd "$here/library" && find . -type f) | while IFS= read -r f; do
    [[ -e $lib_dir/$f ]] || cp "$here/library/$f" "$lib_dir/$f"
  done
  echo "bundled widgets in $lib_dir"
fi

if command -v herdr-app >/dev/null; then
  herdr-app check "$mod_dir" || echo "install.sh: herdr-app check reported a problem (above)" >&2
fi
case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) echo "note: $bin_dir is not on PATH; the mod runs \`glisk\` from PATH" >&2 ;;
esac
