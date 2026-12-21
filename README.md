# githelpers

`githelpers` provides useful commands for Git repositories.

These helpers are highly opinionated and built around my personal workflow, so
you probably shouldn't use this repository as-is. Feel free to explore it for
ideas and inspiration for your own Git helpers.

## Requirements

- Git
- tmux for `worktree`
- Git Flow Next for `release`; Cargo, npm, pnpm, Yarn Classic and/or uv as needed by the project

## Select a worktree

Run this in any worktree of a Git repository:

```sh
githelpers worktree
```

Running `githelpers` without a subcommand displays help.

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
githelpers branch lifespan [base]
githelpers file-created path/to/file
githelpers authors
githelpers loc
githelpers discard
githelpers prune
githelpers bundle [path/to/repository]
githelpers release 1.2.0
githelpers release --patch
githelpers release --minor
githelpers release --major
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

`branch lifespan` compares every local branch with the checked-out commit
(`HEAD`), or with an optional base branch or commit. It shows their common
commits and how many commits each branch is ahead of and behind the base.
Unrelated histories are marked; multiple best common ancestors are all shown.
Git does not record which branch was originally used to create another, so
common commits are not necessarily the original branch points. Remote-tracking
branches are not included and no fetch is performed.

`bundle` runs `git fetch`, then creates `<repository-directory>.bundle` in the
current directory containing all local refs, like `git bundle create <file>
--all`. It stops if fetching fails, does not include uncommitted changes, and
refuses to overwrite an existing file. Pass a repository path to bundle it from
another directory; otherwise the current directory is used.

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

## Release a workspace

```sh
githelpers release 1.2.0 \
  --exclude crates/internal-tool/Cargo.toml \
  --exclude services/example/package.json
```

`release` operates on the current Git repository, including when invoked from a
subdirectory. It requires a clean working tree and a semantic version. It finds
Git-tracked `Cargo.toml`, `package.json`, and `pyproject.toml` files throughout
the repository, so tracked examples and fixtures with these names are included
too. Exclude individual package manifest paths relative to the repository root;
`--exclude` may be repeated. An excluded Cargo package that inherits
`workspace.package.version` is rejected before starting the release rather
than being changed indirectly. Cargo metadata must be usable with `--locked`,
and `cargo set-version` must be installed.

Instead of an explicit version, use `--patch` to increment the patch version,
`--minor` to increment the minor version and reset the patch, or `--major` to
increment the major version and reset the minor and patch. These flags require
all included, statically versioned supported packages to agree on one stable
semantic version. Excluded manifests are ignored. If no included manifest provides
a version, the command searches commits reachable from HEAD in Git log order,
using stable semantic-version tags (with an optional `v` prefix) or exact
`build: bump version to VERSION` and `Release VERSION` commit subjects. A tag
takes precedence over the subject on the same commit; if several stable tags
point there, the highest version wins. Tags on unrelated branches are ignored.
If no release marker is found, specify an explicit version instead.
Conflicting, invalid, prerelease, or build-metadata manifest versions are still
rejected, as are dynamic or missing Python versions alongside static versions
that cannot be checked against them. Project-specific versions managed only by
an updater cannot be checked against other manifests or history.
Projects without versioned manifests can release from Git history without adding
a version field; the resulting release is identified by its Git tag.

Cargo versions and internal Cargo dependencies are updated with `cargo
set-version --workspace`. Node `version` fields and Python `[project]` or
`[tool.poetry]` version fields are updated directly. Existing
`package-lock.json`, `pnpm-lock.yaml`, Yarn Classic `yarn.lock`, and `uv.lock`
files are regenerated when version updates or an updater may affect them, using
npm, pnpm, Yarn 1, and uv respectively; those tools must then be installed.
When there are no version updates and no updater, lockfiles are left untouched.
Yarn Classic installs dependencies into a temporary modules
directory with lifecycle scripts disabled; its cache and any other configured
Yarn artifacts may still be updated. Yarn Classic workspaces require an updater
because Yarn may modify workspace `node_modules` even with a temporary modules
directory.
The command does not infer changes to project-specific fields, generated files,
or non-Cargo dependency version requirements.

To handle those or unsupported lockfiles (including modern Yarn and Poetry),
provide an executable updater:

```sh
githelpers release 1.2.0 --update-command scripts/update-version
```

The updater runs from the repository root, receives the version as its sole
argument, and runs after the built-in version updates but before lockfile
regeneration. It is responsible for respecting any exclusions and for updating
unsupported lockfiles and dynamic Python versions. Without an updater, such
lockfiles requiring regeneration and dynamic Python versions cause an error
before release start.

After preflight, the command starts a Git Flow release, commits any resulting
changes as `build: bump version to VERSION`, and finishes the release with tag
message `Release VERSION`. If nothing changed, it skips the empty commit and
finishes the release directly. Finishing merges branches, creates a tag, and may
delete the local release branch; the helper disables fetching, pushing, and
remote release-branch deletion. If a step
fails after starting, it leaves the release and any changes in place for
inspection and recovery. The release must start from the same commit that was
checked during preflight; otherwise it stops without applying version changes.
Run the command without other processes changing the working tree: it stages
all changes made during the release, including those from the updater.
