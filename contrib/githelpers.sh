# shellcheck shell=sh
# Source this file from a POSIX-compatible shell.
githelpers() {
    marker_file=$(mktemp "${TMPDIR:-/tmp}/githelpers.XXXXXX") || return 1

    if [ -n "${GITHELPERS_BIN:-}" ]; then
        GITHELPERS_CD_FILE="$marker_file" "$GITHELPERS_BIN" "$@"
    else
        GITHELPERS_CD_FILE="$marker_file" command githelpers "$@"
    fi
    status=$?

    path=$(cat "$marker_file")
    rm -f "$marker_file"

    if [ "$status" -eq 0 ] && [ -n "$path" ]; then
        cd -- "$path" || return 1
    fi

    return "$status"
}
