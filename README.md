# githelpers

`githelpers` provides an interactive selector for Git worktrees.

## Install shell navigation

Build the binary, place it on your `PATH`, then source the shell function:

```sh
source /path/to/githelpers/contrib/githelpers.sh
```

To use a binary outside `PATH`, export `GITHELPERS_BIN` before calling the
function:

```sh
export GITHELPERS_BIN=/path/to/githelpers/target/release/githelpers
source /path/to/githelpers/contrib/githelpers.sh
```

## Select a worktree

Run this in any worktree of a Git repository:

```sh
githelpers worktree
```

The command presents the primary checkout and every linked worktree. Selecting
one changes the current shell to its directory. The binary itself also prints a
`GITHELPERS_CD=<path>` marker so other shell integrations can consume the
selection.
