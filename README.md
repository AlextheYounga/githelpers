# githelpers

`githelpers` provides useful commands for Git repositories.

## Requirements

- Git
- tmux for `worktree`

## Select a worktree

Run this in any worktree of a Git repository:

```sh
githelpers worktree
```

The command presents the primary checkout and every linked worktree.

When run inside tmux, selecting a worktree creates and selects a new window in
the current session. The branch is used as the window name and the selected
worktree is used as its working directory. Before switching, the command prints
the selected branch and worktree path.

When run outside tmux, the command always asks which existing session should
receive the new window. The selector also offers `Create new session...`. If no
tmux server is running, the command asks for a session name, creates that session
with the selected worktree as its initial window, and attaches to it.

## Repository helpers

```sh
githelpers countlines
githelpers delete-merged
githelpers delete-merged --delete
githelpers delete-worktrees
githelpers file-created path/to/file
githelpers loc
githelpers pull-all-branches
githelpers mega-prune
```

`countlines` reports each author and the number of lines Git attributes to them
in `HEAD`. `delete-merged` lists merged local branches while always preserving
`main` and `master`; pass `--delete` to remove the listed branches.
`delete-worktrees` forcefully removes every linked worktree except the checkout
from which it is run.

`file-created` shows the commit hash and author date for the commit that added a
file, following its rename history.

`loc` prints a single number: the total lines in tracked regular files using
their current working-tree contents. Untracked files are ignored.

`pull-all-branches` fetches all remotes, creates missing local branches that
track `origin/*`, then runs `git pull --all`. `mega-prune` immediately expires
reflogs and prunes unreachable objects, so run it only when discarded Git data
is intentionally unrecoverable.
