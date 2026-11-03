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

```
