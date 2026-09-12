#!/usr/bin/env bash
set -euo pipefail

usage() {
    printf '%s\n' 'Usage: remote-setup.sh [--dry-run] [--env-file PATH]' >&2
}

dry_run=0
env_file=.env

while (($#)); do
    case "$1" in
        --dry-run)
            dry_run=1
            ;;
        --env-file)
            shift
            env_file=${1:?Missing path after --env-file}
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            usage
            exit 2
            ;;
    esac
    shift
done

[[ -f "$env_file" ]] || {
    printf 'Missing environment file: %s\n' "$env_file" >&2
    exit 1
}

while IFS= read -r line || [[ -n $line ]]; do
    [[ -z $line || $line =~ ^[[:space:]]*# ]] && continue
    if [[ $line =~ ^([A-Za-z_][A-Za-z0-9_]*)=(.*)$ ]]; then
        key=${BASH_REMATCH[1]}
        value=${BASH_REMATCH[2]}
        [[ $value =~ ^\"(.*)\"$ ]] && value=${BASH_REMATCH[1]}
        [[ $value =~ ^\'(.*)\'$ ]] && value=${BASH_REMATCH[1]}
        export "$key=$value"
    fi
done < "$env_file"

for variable in REMOTE_GIT_WORKTREE REMOTE_GIT_REPO SSH_USER SSH_HOST SSH_PORT; do
    [[ -n ${!variable:-} ]] || {
        printf 'Missing required variable: %s\n' "$variable" >&2
        exit 1
    }
done

[[ $REMOTE_GIT_WORKTREE == /* ]] || {
    printf '%s\n' 'REMOTE_GIT_WORKTREE must be absolute' >&2
    exit 1
}
[[ $REMOTE_GIT_REPO == /* ]] || {
    printf '%s\n' 'REMOTE_GIT_REPO must be absolute' >&2
    exit 1
}
[[ $SSH_PORT =~ ^[0-9]+$ ]] || {
    printf '%s\n' 'SSH_PORT must be numeric' >&2
    exit 1
}

ssh_command=(ssh -p "$SSH_PORT" -o BatchMode=yes -o StrictHostKeyChecking=accept-new)
if [[ -n ${SSH_PASSWORD:-} ]]; then
    command -v sshpass >/dev/null 2>&1 || {
        printf '%s\n' 'SSH_PASSWORD requires sshpass' >&2
        exit 1
    }
    ssh_command=(sshpass -p "$SSH_PASSWORD" ssh -p "$SSH_PORT" -o StrictHostKeyChecking=accept-new)
fi

quote_for_remote_shell() {
    local value=$1
    printf "'%s'" "${value//\'/\'\"\'\"\'}"
}

remote_worktree=$(quote_for_remote_shell "$REMOTE_GIT_WORKTREE")
remote_repository=$(quote_for_remote_shell "$REMOTE_GIT_REPO")

hook_content=$(cat <<HOOK
#!/usr/bin/env bash
set -euo pipefail
read oldrev newrev ref
case "\$ref" in
    refs/heads/master|refs/heads/main)
        mkdir -p -- $remote_worktree
        git --work-tree=$remote_worktree --git-dir=$remote_repository checkout -f "\$newrev"
        ;;
esac
HOOK
)

remote_script=$(cat <<REMOTE
set -euo pipefail
mkdir -p -- $remote_repository $remote_worktree
if [ ! -f $remote_repository/config ]; then
    git init --bare $remote_repository
fi
cat > $remote_repository/hooks/post-receive <<'HOOK'
$hook_content
HOOK
chmod +x $remote_repository/hooks/post-receive
REMOTE
)

if ((dry_run)); then
    printf '%s\n%s\n' 'Planned remote operations:' "$remote_script"
else
    "${ssh_command[@]}" -- "$SSH_USER@$SSH_HOST" "$remote_script"
    printf '%s\n' 'Remote bare repository and post-receive hook installed.' >&2
fi
