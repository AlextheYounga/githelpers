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

Running `githelpers` without a subcommand does the same thing.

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
githelpers worktree
githelpers worktree clean
githelpers merged
githelpers merged clean
githelpers sync
githelpers latest
githelpers file-created path/to/file
githelpers authors
githelpers loc
githelpers discard
githelpers prune
```

`authors` reports each author and the number of lines Git attributes to them
in `HEAD`. `merged` lists merged local branches while always preserving
`main` and `master`; `merged clean` removes the listed branches. `worktree clean`
forcefully removes every linked worktree except the checkout from which it is
run.

`file-created` shows the commit hash and author date for the commit that added a
file, following its rename history.

`latest` shows commits reachable from all local refs, including local
and remote-tracking branches and tags, using Git's date ordering. It does not
fetch updates from remotes.

`discard` previews repository-wide changes and asks for confirmation before
restoring tracked files to `HEAD` and permanently deleting the listed
untracked and staged-new files. Declining or submitting an empty answer leaves
everything unchanged. Deletion candidates are collected using the original
ignore rules, before restoring `.gitignore`; ignored untracked files are kept,
including those inside untracked directories. A file explicitly staged despite
being ignored is a staged change and may be deleted. Only empty parent
directories are removed, and nested Git repositories are kept. Run the command
only when other processes are not changing the working tree.

`loc` prints a single number: the total lines in tracked regular files using
their current working-tree contents. Untracked files are ignored.

`sync` fetches all remotes, creates missing local branches that track
`origin/*`, then runs `git pull --all`. `prune` immediately expires reflogs and
prunes unreachable objects, so run it only when discarded Git data is
intentionally unrecoverable.
