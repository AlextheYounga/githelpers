Project Path: .git-scripts.sh

Source Tree:

```txt
.git-scripts.sh

```

``:

```sh


countlines() {
    git ls-tree -r HEAD | while read a b c d
    do
        git blame --line-porcelain $d
    done | grep '^author ' | sed -e 's/author //' | awk '{a[$0]+=1} END{for(i in a){print i,a[i]}}'
}
export -f countlines

delete_merged() {
    git branch --merged | egrep -v "(^\*|main|master)" | xargs git branch -d
}
export -f delete_merged

pull_all_branches() {
    git branch -r \
    | grep -v '\->' \
    | sed "s,\x1B\[[0-9;]*[a-zA-Z],,g" \
    | while read remote; do \
        git branch --track "${remote#origin/}" "$remote"; \
        done
    git fetch --all
    git pull --all
}
export -f pull_all_branches

mega_prune() {
  git -c gc.reflogExpire=0 -c gc.reflogExpireUnreachable=0 -c gc.rerereresolved=0 -c gc.rerereunresolved=0 -c gc.pruneExpire=now gc
}
export -f mega_prune

remote_setup() {
set -euo pipefail

	# Minimal remote deployment setup via post-receive hook.
	# Requires a .env in the current directory with:
	#   REMOTE_GIT_WORKTREE, REMOTE_GIT_REPO, SSH_USER, SSH_HOST, SSH_PORT, (optional) SSH_PASSWORD

	usage() { echo "Usage: remote_setup [--dry-run]" >&2; }

	DRY_RUN=0
	for arg in "$@"; do
		case "$arg" in
			--dry-run) DRY_RUN=1 ;;
			-h|--help) usage; return 0 ;;
			*) ;;
		esac
	done

ENV_FILE=".env"
[[ -f "$ENV_FILE" ]] || { echo "Missing .env file" >&2; exit 1; }

# Parse .env safely (ignore comments / blank lines)
parse_env() {
	local line key val
	while IFS= read -r line || [[ -n $line ]]; do
		[[ -z "$line" || "$line" =~ ^[[:space:]]*# ]] && continue
		if [[ "$line" =~ ^([A-Za-z_][A-Za-z0-9_]*)=(.*)$ ]]; then
			key="${BASH_REMATCH[1]}"
			val="${BASH_REMATCH[2]}"
			if [[ $val =~ ^"(.*)"$ ]]; then val="${BASH_REMATCH[1]}"; fi
			if [[ $val =~ ^'(.*)'$ ]]; then val="${BASH_REMATCH[1]}"; fi
			export "$key"="$val"
		fi
	done < "$ENV_FILE"
}

parse_env

required_vars=(REMOTE_GIT_WORKTREE REMOTE_GIT_REPO SSH_USER SSH_HOST SSH_PORT)
for v in "${required_vars[@]}"; do
	[[ -n "${!v:-}" ]] || { echo "Missing required var: $v" >&2; exit 1; }
done

[[ "$REMOTE_GIT_WORKTREE" == /* ]] || { echo "REMOTE_GIT_WORKTREE must be absolute" >&2; exit 1; }
[[ "$REMOTE_GIT_REPO" == /* ]] || { echo "REMOTE_GIT_REPO must be absolute" >&2; exit 1; }
[[ "$SSH_PORT" =~ ^[0-9]+$ ]] || { echo "SSH_PORT must be numeric" >&2; exit 1; }

SSH_PASSWORD=${SSH_PASSWORD:-}

ssh_base=(ssh -p "$SSH_PORT" -o BatchMode=yes -o StrictHostKeyChecking=accept-new)
if [[ -n "$SSH_PASSWORD" ]]; then
	if command -v sshpass >/dev/null 2>&1; then
		ssh_base=(sshpass -p "$SSH_PASSWORD" ssh -p "$SSH_PORT" -o StrictHostKeyChecking=accept-new)
	else
		echo "SSH_PASSWORD provided but sshpass not installed" >&2
		exit 1
	fi
fi

remote_exec() {
	local cmd="$1"
	if (( DRY_RUN )); then
		echo "[dry-run] $cmd"
	else
		"${ssh_base[@]}" "$SSH_USER@$SSH_HOST" "$cmd"
	fi
}

# Build remote hook content (no heredoc parsing issues)
HOOK_CONTENT=$'#!/usr/bin/env bash\n'
HOOK_CONTENT+=$'set -euo pipefail\n'
HOOK_CONTENT+=$'read oldrev newrev ref\n'
HOOK_CONTENT+=$'case "$ref" in\n'
HOOK_CONTENT+=$'\trefs/heads/master|refs/heads/main)\n'
HOOK_CONTENT+=$'\t\tWORKTREE="__WORKTREE__"\n'
HOOK_CONTENT+=$'\t\tREPO_DIR="__REPO__"\n'
HOOK_CONTENT+=$'\t\tmkdir -p "$WORKTREE"\n'
HOOK_CONTENT+=$'\t\tgit --work-tree="$WORKTREE" --git-dir="$REPO_DIR" checkout -f "$newrev"\n'
HOOK_CONTENT+=$'\t\t;;\n'
HOOK_CONTENT+=$'\t*)\n'
HOOK_CONTENT+=$'\t\texit 0\n'
HOOK_CONTENT+=$'\t\t;;\n'
HOOK_CONTENT+=$'esac\n'

# Inject actual paths
HOOK_CONTENT=${HOOK_CONTENT//__WORKTREE__/$REMOTE_GIT_WORKTREE}
HOOK_CONTENT=${HOOK_CONTENT//__REPO__/$REMOTE_GIT_REPO}

# Remote command sequence (idempotent)
remote_script=$(cat <<RS
set -euo pipefail
mkdir -p "$REMOTE_GIT_REPO" "$REMOTE_GIT_WORKTREE"
if [ ! -f "$REMOTE_GIT_REPO/config" ]; then
	git init --bare "$REMOTE_GIT_REPO"
fi
cat > "$REMOTE_GIT_REPO/hooks/post-receive" <<'HKS'
$HOOK_CONTENT
HKS
chmod +x "$REMOTE_GIT_REPO/hooks/post-receive"
RS
)

if (( DRY_RUN )); then
	echo "Planned remote operations:" >&2
	printf '%s
' "$remote_script"
else
	"${ssh_base[@]}" "$SSH_USER@$SSH_HOST" "$remote_script"
	echo "Remote bare repo ensured and post-receive hook installed." >&2
fi

echo "Done." >&2

}
export -f remote_setup

```