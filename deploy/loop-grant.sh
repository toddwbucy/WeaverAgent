# deploy/loop-grant.sh: the loop runner's folder and its grant file, sourced by
# bootstrap-stack.sh and update-stack.sh (weaver-coordinator-Spec section 2.5).
#
# **The grant is computed on the machine that runs the loop**, as the operator,
# from the resolved interpreter, its loader and the libraries the loader
# resolves for it, every link resolved to its file, and the interpreter's
# standard library. The launcher reads it at each load and judges every path in
# it, so a grant written here and laid stale refuses the load rather than
# starting a runner with a wall missing. The enter carries none of it, and
# admin does not read it.
#
# The runner's folder is <prefix>/lib/weaver-loop/, root:root 0755, holding
# runner.py, weaver_board.py and grant, each root:root 0644. **No loop ships
# with the stack** (the operator's ruling of 2026-12-08): an agent is laid with
# none, and the operator installs its first through `weaver-admin install-loop`
# (weaver-admin-Spec section 4). LOOP_RETIRED names default-wires.py, the
# default loop earlier stacks laid here, which lay_loop removes, so a box
# updated from one holds the runner's files alone. The pycache folder
# is <prefix>/lib/weaver-loop-pycache/, root:root 0755 and empty, outside the
# runner's folder: the runner starts with -B and writes no bytecode there. No
# __pycache__ ships beside the runner, and one standing is refused.

LOOP_FILES="runner.py weaver_board.py"
LOOP_RETIRED="default-wires.py"

# loop_paths PREFIX: sets LOOP_DIR and LOOP_PYCACHE under PREFIX.
loop_paths() {
  LOOP_DIR="$1/lib/weaver-loop"
  LOOP_PYCACHE="$1/lib/weaver-loop-pycache"
}

# loop_grant INTERPRETER PYCACHE: the grant file's text on standard output, or
# a refusal on standard error and 1. Nothing privileged is asked.
loop_grant() {
  local named=$1 pycache=$2 interp said rc=0 line path real sha stdlib role rest
  local -a execs=() reads=()
  local -A seen=()
  interp=$(readlink -f -- "$named") \
    || { printf 'the loop interpreter %s does not resolve\n' "$named" >&2; return 1; }
  [ -f "$interp" ] && [ -x "$interp" ] \
    || { printf 'the loop interpreter %s resolves to %s, which is not an executable file\n' "$named" "$interp" >&2; return 1; }
  # **The runner needs Python 3.12 or later**, and says so at a load; asked
  # here as well, so an install on an older interpreter refuses before it lays
  # a grant no load can use.
  "$interp" -I -S -c 'import sys; sys.exit(0 if sys.version_info >= (3, 12) else 1)' \
    || { printf 'the loop interpreter %s is older than Python 3.12, which the runner needs\n' "$interp" >&2; return 1; }
  said=$(ldd -- "$interp" 2>&1) || rc=$?
  [ "$rc" -eq 0 ] \
    || { printf 'ldd could not read the loop interpreter %s (it exited %s): %s\n' "$interp" "$rc" "$said" >&2; return 1; }
  if [[ "$said" == *"not found"* ]]; then
    printf 'the loop interpreter %s has a library the loader does not find:\n%s\n' "$interp" "$said" >&2
    return 1
  fi
  # **A library is read; the loader is executed and read**: the line that
  # starts with its own path, written with or without an arrow to the file it
  # resolves to. The vdso has no path and is not a file, written with or
  # without an arrow, and older ldd writes the arrow before it with two spaces:
  # what follows an arrow is read trimmed, and nothing or a load address there is
  # no path.
  while IFS= read -r line; do
    line=${line#"${line%%[![:space:]]*}"}
    case $line in
      *' =>'*)
        rest=${line#* =>}
        rest=${rest#"${rest%%[![:space:]]*}"}
        case $rest in
          ''|'('*) continue ;;
        esac
        path=${rest%% (*}
        case $line in
          /*) role=execute ;;
          *) role=read ;;
        esac
        ;;
      /*) path=${line%% (*}; role=execute ;;
      *) continue ;;
    esac
    real=$(readlink -f -- "$path") && [ -f "$real" ] \
      || { printf 'the loop interpreter'"'"'s library %s does not resolve to a file\n' "$path" >&2; return 1; }
    # **No path stands twice** in a grant: one file reached by two names is
    # granted once, under its first role.
    [ -z "${seen[$real]+x}" ] || continue
    seen[$real]=1
    case $role in
      read) reads+=("$real") ;;
      *) execs+=("$real") ;;
    esac
  done <<<"$said"
  [ ${#execs[@]} -gt 0 ] \
    || { printf 'ldd names no loader for the loop interpreter %s\n' "$interp" >&2; return 1; }
  stdlib=$("$interp" -I -S -c 'import os; print(os.path.dirname(os.__file__))') \
    || { printf 'the loop interpreter %s does not name its standard library\n' "$interp" >&2; return 1; }
  stdlib=$(readlink -f -- "$stdlib") && [ -d "$stdlib" ] \
    || { printf 'the loop interpreter'"'"'s standard library does not resolve to a directory\n' >&2; return 1; }
  sha=$(sha256sum <"$interp") || { printf 'the loop interpreter %s does not read\n' "$interp" >&2; return 1; }
  sha=${sha%% *}
  printf 'weaver-loop-grant 1\ninterpreter %s %s\n' "$sha" "$interp"
  for path in "${execs[@]}"; do printf 'execute %s\n' "$path"; done
  for path in "${reads[@]}"; do printf 'read %s\n' "$path"; done
  printf 'beneath %s\npycache %s\n' "$stdlib" "$pycache"
}

# loop_standing_refusal: a refusal on standard output where LOOP_DIR or
# LOOP_PYCACHE stands out of its shape, nothing otherwise. Read without
# privilege: both are 0755 where they stand. **Its refusal of a link at
# either name is what keeps lay_loop's `install -d` from following one**:
# `install -d` keeps a link that names a folder and sets that folder's mode,
# wherever it lies. The owner and mode of one that stands are
# loop_placing_refusal's.
loop_standing_refusal() {
  if [ -e "$LOOP_DIR/__pycache__" ] || [ -L "$LOOP_DIR/__pycache__" ]; then
    printf '%s stands, and no bytecode ships beside the runner: remove it by hand, then rerun' "$LOOP_DIR/__pycache__"
    return 0
  fi
  if [ -L "$LOOP_DIR" ] || { [ -e "$LOOP_DIR" ] && [ ! -d "$LOOP_DIR" ]; }; then
    printf '%s stands and is not a directory' "$LOOP_DIR"
    return 0
  fi
  if [ -L "$LOOP_PYCACHE" ] || { [ -e "$LOOP_PYCACHE" ] && [ ! -d "$LOOP_PYCACHE" ]; }; then
    printf '%s stands and is not a directory' "$LOOP_PYCACHE"
    return 0
  fi
  if [ -d "$LOOP_PYCACHE" ] && [ -n "$(ls -A -- "$LOOP_PYCACHE")" ]; then
    printf '%s is not empty, and the launcher refuses a pycache folder that holds anything: empty it by hand, then rerun' "$LOOP_PYCACHE"
    return 0
  fi
}

# loop_placing_refusal: a refusal on standard output where LOOP_DIR or
# LOOP_PYCACHE is not placed where only root could have placed it, nothing
# otherwise. Both cases are judged. **One that stands** must be root's,
# writable by no group or other, and held closed above it by admin's rule: one
# another principal made first, its own, holds whatever that principal put in
# it, and root's `install -d` would only take it over, so it refuses before
# anything is computed or moved. **One that does not stand is a new name in
# the prefix's lib folder**, judged at the nearest directory that stands as
# the scripts judge every other folder they make: held closed by admin's rule,
# and writable by no group or other even where sticky, since the sticky bit
# keeps another principal from renaming an entry it does not own but not from
# claiming a name that does not exist yet, which root's `install -d` would
# then follow. A link or a file at either name is loop_standing_refusal's,
# which the scripts ask first. Needs the caller's held_closed. Read without
# privilege.
loop_placing_refusal() {
  local placed at bad mode owner
  for placed in "$LOOP_DIR" "$LOOP_PYCACHE"; do
    if [ -e "$placed" ] || [ -L "$placed" ]; then
      read -r owner mode < <(stat -c '%u %a' -- "$placed" 2>/dev/null) \
        || { printf 'the owner and mode of %s cannot be read' "$placed"; return 0; }
      if [ "$owner" != 0 ]; then
        printf '%s stands as uid %s, not root, so another principal made it and what it holds is not the install'"'"'s: remove it by hand, then rerun' "$placed" "$owner"
        return 0
      fi
      if (( 8#$mode & 8#022 )); then
        printf '%s stands with mode %s, which its group or others can write in: remove it by hand, then rerun' "$placed" "$mode"
        return 0
      fi
      if ! bad=$(held_closed "$(dirname -- "$placed")"); then
        printf '%s stands under %s, which is not held closed by root' "$placed" "$bad"
        return 0
      fi
      continue
    fi
    at=$(dirname -- "$placed")
    while [ ! -e "$at" ]; do at=$(dirname -- "$at"); done
    if ! bad=$(held_closed "$at"); then
      printf '%s would be made under %s, which is not held closed by root' "$placed" "$bad"
      return 0
    fi
    mode=$(stat -c '%a' -- "$(realpath -e -- "$at")" 2>/dev/null) \
      || { printf 'the mode of %s, where %s would be made, cannot be read' "$at" "$placed"; return 0; }
    if (( 8#$mode & 8#022 )); then
      printf '%s would be made under %s, where another principal could claim the missing name first' "$placed" "$at"
      return 0
    fi
  done
}

# lay_loop SOURCE GRANT: lays LOOP_DIR and LOOP_PYCACHE, the runner's files
# from SOURCE (the repository's loop-runner/) and the grant from the text
# GRANT, which loop_grant computed. **Each file is staged beside its name
# and renamed over it**, root's from the moment it has a name, so the launcher
# reads the old file or the new one and never a part. **Every stage is made by
# `install -T`**, which replaces whatever stands at the stage's name, a link
# among them, and never writes through it. Without `-T`, a link at the stage's
# name that names a folder has `install` write the file inside that folder.
# The grant is written first to a file of the operator's own and installed
# from there. A file LOOP_RETIRED names is removed last, once the runner's
# files and the grant stand.
lay_loop() {
  local source=$1 grant=$2 f
  sudo install -d -o root -g root -m 0755 "$LOOP_DIR"
  sudo install -d -o root -g root -m 0755 "$LOOP_PYCACHE"
  for f in $LOOP_FILES; do
    sudo install -T -o root -g root -m 0644 "$source/$f" "$LOOP_DIR/.$f.new"
    sudo mv -T -- "$LOOP_DIR/.$f.new" "$LOOP_DIR/$f"
  done
  local staged
  staged=$(mktemp "${TMPDIR:-/tmp}/weaver-loop-grant.XXXXXX") || return 1
  if ! printf '%s\n' "$grant" >"$staged" \
    || ! sudo install -T -o root -g root -m 0644 "$staged" "$LOOP_DIR/.grant.new"; then
    rm -f -- "$staged"
    return 1
  fi
  rm -f -- "$staged"
  sudo mv -T -- "$LOOP_DIR/.grant.new" "$LOOP_DIR/grant"
  for f in $LOOP_RETIRED; do
    sudo rm -f -- "$LOOP_DIR/$f" || return 1
  done
}
