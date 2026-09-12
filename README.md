# githelpers

`githelpers` provides an interactive selector that opens Git worktrees in tmux
windows.

## Requirements

- Git
- tmux

## Select a worktree

Run this in any worktree of a Git repository:

```sh
githelpers worktree
```

The command presents the primary checkout and every linked worktree.

When run inside tmux, selecting a worktree creates and selects a new window in
the current session. The branch is used as the window name and the selected
worktree is used as its working directory.

When run outside tmux, the command always asks which existing session should
receive the new window. The selector also offers `Create new session...`. If no
tmux server is running, the command asks for a session name, creates that session
with the selected worktree as its initial window, and attaches to it.
