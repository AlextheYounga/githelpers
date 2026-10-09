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
the selected branch, worktree path, and planning-document path.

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
githelpers pull-all-branches
githelpers mega-prune
githelpers plan [branch]
```

`countlines` reports each author and the number of lines Git attributes to them
in `HEAD`. `delete-merged` lists merged local branches while always preserving
`main` and `master`; pass `--delete` to remove the listed branches.
`delete-worktrees` forcefully removes every linked worktree except the checkout
from which it is run.

`file-created` shows the commit hash and author date for the commit that added a
file, following its rename history.

`pull-all-branches` fetches all remotes, creates missing local branches that
track `origin/*`, then runs `git pull --all`. `mega-prune` immediately expires
reflogs and prunes unreachable objects, so run it only when discarded Git data
is intentionally unrecoverable.

`plan` creates any missing planning documents for the current branch at
`docs/plans/<branch>/`. Pass an existing linked-worktree branch to create its
documents instead. It preserves existing documents and does not create a branch
or worktree.

## Create AGENTS.md

```sh
githelpers agentsmd
```

The interactive selector uses the bundled `genericdev`, `ponytail`, and
`wisedev` templates. It writes `AGENTS.md` in the current directory and refuses
to overwrite an existing file.

## Remote deployment setup

`githelpers remote-setup` creates a bare remote repository and configures a
`post-receive` hook that checks out pushes to `main` or `master` into a
deployment worktree. The setup process is implemented in Rust and uses `ssh` to
configure the remote host.

```sh
githelpers remote-setup --dry-run
githelpers remote-setup
```

It reads `.env` by default, or a path passed with `--env-file`. Required values
are `REMOTE_GIT_WORKTREE`, `REMOTE_GIT_REPO`, `SSH_USER`, `SSH_HOST`, and
`SSH_PORT`. `SSH_PASSWORD` is optional and requires `sshpass`. The command also
requires `ssh`; the remote host requires Git and Bash for the installed
`post-receive` hook at `scripts/post-receive`.
