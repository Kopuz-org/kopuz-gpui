# Where the two checkouts the Android build reads from are (POSIX sh, sourced after SPIKE_DIR is set).
#
#   GPUI_DIR   this repo.
#   KOPUZ_DIR  the kopuz repo: the daemon this app hosts, the Kotlin its media session runs on, and the
#              version it ships as. KOPUZ_DIR if set, else the kopuz checkout this repo is a submodule of
#              (apps/kopuz), else a kopuz checkout beside this one.

GPUI_DIR=$(CDPATH='' cd -- "$SPIKE_DIR/.." && pwd)
if [ -z "${KOPUZ_DIR:-}" ]; then
    if [ -d "$GPUI_DIR/../../daemon/player" ]; then
        KOPUZ_DIR=$(CDPATH='' cd -- "$GPUI_DIR/../.." && pwd)
    else
        KOPUZ_DIR=$(dirname -- "$GPUI_DIR")/kopuz
    fi
fi
[ -d "$KOPUZ_DIR/daemon/player" ] || {
    echo "kopuz-dir.sh: no kopuz checkout at $KOPUZ_DIR (set KOPUZ_DIR)" >&2
    exit 1
}
export GPUI_DIR KOPUZ_DIR
