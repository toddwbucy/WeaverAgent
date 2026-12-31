#!/usr/bin/env bash
# Install a carry set on a box that holds no stack: the stack a build box
# wrote with `bootstrap-stack.sh --carry`, checked in a copy root holds and
# placed by root, with no compiler and no CUDA toolkit on this box.
#
#   <set>/deploy/install-carry.sh <set> <manifest sha256>            plan: checks; installs nothing, no sudo
#   <set>/deploy/install-carry.sh <set> <manifest sha256> --install  then install under sudo
#   --models-root <path> the models root, written to the stack record as
#                        models-root, as bootstrap-stack.sh does
#
# An option that takes a value is given once: a second one is refused before
# anything is read or made, naming both values. `--install` may repeat.
#
# **The manifest's sha256 is the set's identity** (weaver-admin-PRD section
# 7.2), and the operator names it as the build box printed it: a set whose
# manifest has another digest is another set and is refused. The plan checks
# the operator's copy of the set against it. The install copies the set into
# a directory root makes closed under the prefix and checks that copy again,
# so nothing the operator's account can still write is what root places.
# Root runs no code from the operator's set: it first checks, by sha256sum,
# that its copy of the manifest is the one the digest names and that its copy
# of deploy/carry_set.py is the file that manifest names, and then runs that
# copy (`python3 -I`, so nothing beside it is imported) for its `check` and
# its `tuple`. This script runs from the set itself, as the operator, so the
# operator trusts the set's deploy copy as far as the digest it names.
#
# **An install refuses unless every carried file equals its manifest line.**
# It then places the stack as root and reads the placed SPU with the stack's
# own library directory alone as its library path. It refuses unless the SPU
# resolves its engine and every runtime file there, with no library or symbol
# version missing, the driver's own library included, and unless each runtime
# file equals by sha256 the file the build box resolved
# (`build-runtime.<name>`). There is no loader entry and no ldconfig: admin
# hands the agent's processes the library path the stack record's
# `library-path` names, and create-agent.sh copies that key into each agent's
# root, so a root made by hand without it fails at exec. The deploy copy is
# judged against the programs this box carries (deploy/program_check.py), the
# names in WEAVER_PROGRAM_DIRS. On any refusal or signal after a file is
# placed and before the stack record stands, what was placed is removed, with
# each directory this run made. A refusal at the service's units, once the
# record stands, leaves the stack installed and says so.
#
# It then writes the stack record as bootstrap-stack.sh does, into a
# directory root makes beside it and renames to it last, so the record stands
# whole or not at all, with
# `library-path` the stack's library directory, and the install tuple whole:
# the build half as carried, each runtime file as it resolves here, and
# `carry = <manifest sha256>`, by which update-stack.sh knows a carried box
# and refuses it. Nothing it writes reads this box's name or address.
#
# **The connectors** (deploy/connectors.sh): the set's gate-con and admin-con go
# in /opt/weaver-web/bin, apart from the prefix, and their three units, filled in
# from the set's templates, where systemd reads units. A box where another
# install laid any of the five is refused before anything is changed, unless it
# is the very same file, which is then left. The stack record names gate-con as
# `gate-con-binary`, which create-agent.sh copies into each new agent's root, and
# all five by digest as `connectors`. The install tuple names both programs.
#
# **The weaver-admin service's units** (deploy/admin-service.sh) are laid
# once the record stands, as bootstrap-stack.sh lays them: each rendered from
# root's checked copy of the set's `units/` with this install's bin folder,
# root's 0644 where systemd reads units, never under the prefix; systemd reads
# them again, and where weaver-admin and weaver-admincon stand they are
# enabled and started (create-agent.sh does that once it has made them). The
# unit names the bin folder unquoted, so a prefix holding a character outside
# [A-Za-z0-9/._-] is refused before anything.
#
# **The loop runner** (weaver-coordinator-Spec section 2.5, deploy/loop-grant.sh)
# is laid as bootstrap-stack.sh lays it: the set's `loop/` files, from root's
# checked copy, in PREFIX/lib/weaver-loop/ with the grant, root's 0644, and the
# pycache folder beside it empty, each folder root's 0755. **The grant is
# computed here**, as the operator and before sudo, from this box's
# interpreter (WEAVER_LOOP_PYTHON), since it names that interpreter, its
# loader and its libraries: one that does not resolve or is older than
# Python 3.12 is refused before anything is placed. The judgment after
# placing holds the folder to the two files and the grant and the pycache
# folder empty, and the install tuple gains `loop.grant`, the build half
# carrying the two files' digests.
#
# **The SELinux module** (deploy/selinux.sh, weaver-admin-Spec section 12) is
# loaded from root's checked copy of the set once the record stands, and every
# folder of ours labelled, before the service starts. Its domains record and
# block nothing. Where SELinux is off nothing is loaded.
#
# **One install at a time on a box** (#708, the state table in
# deploy/REDEPLOY.md section 3a). With --install, once sudo answers, the run
# takes the install lock, a kernel flock on WEAVER_INSTALL_LOCK, before it
# repeats the checks on where it installs, and holds it to its end: through
# the placing, the record's rename, the units and the undo. Root makes the
# lock's name if it is absent (`touch`, which never replaces a file that
# stands) and hands it to the running account, 0600, in place; the run's own
# shell then opens it and takes a flock on it that does not wait. A second
# run meeting the lock held, or finding the file handed to another account
# since, refuses at once, placing and removing nothing. The kernel releases the lock when the run
# ends, however it ends, so a lock file left standing is only a file, never
# a stale lock, and nothing removes it. The lock's folder must stand, held
# closed by root and writable by no other principal. The plan takes no lock,
# and only the checks made under it admit an install.
#
# **This is a first install only.** A box whose stack record stands takes a
# newer set after the new set's own deploy/decommission.sh, which archives and
# removes every agent on the box and the stack, and then this script
# (deploy/REDEPLOY.md section 3a). The copy under the prefix is not the one to
# run, since the purge removes it.
#
# Box facts are environment, defaulted and printed, as bootstrap-stack.sh
# names them:
#
#   WEAVER_PREFIX        /opt/weaver            bin/ lib/ deploy/ (and models/)
#   WEAVER_ADMIN_CONFIG  /etc/weaver/admin      the admin base: one root per agent
#   WEAVER_STACK_RECORD  /etc/weaver/stack      the scripts' record of this install
#   WEAVER_OPERATOR      $SUDO_USER or $USER    named in the plan; owns nothing this makes
#   WEAVER_AGENT_DIR     /var/lib/weaver-agent  the base of each agent's folder
#   WEAVER_PROGRAM_DIRS  /usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
#                                               the directories whose programs the deploy
#                                               copy may call
#   WEAVER_UNIT_DIR      /etc/systemd/system    where the service's units are laid
#   WEAVER_LOOP_PYTHON   /usr/bin/python3       the interpreter the loop runner's grant names
#   WEAVER_INSTALL_LOCK  /run/weaver-install.lock
#                                               the lock one install holds on this box
set -euo pipefail

say()  { printf '\n== %s\n' "$*"; }
plan() { printf '   %s\n' "$*"; }
die()  { printf '\nREFUSED: %s\n' "$*" >&2; exit 1; }

HERE=$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")
source "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")/retired-python.sh"
source "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")/admin-service.sh"
source "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")/connectors.sh"
source "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")/selinux.sh"
source "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")/loop-grant.sh"

[ "$(id -u)" -ne 0 ] || die "run as the operator, not under sudo; the install step asks for sudo itself"

USAGE="usage: install-carry.sh <set> <manifest sha256> [--install] [--models-root <path>]"
[ $# -ge 2 ] || die "$USAGE"
INSTALL=0
# The models root, as bootstrap-stack.sh's --models-root (weaver-admin-Spec
# section 9).
MODELS_ROOT=""
MODELS_ROOT_GIVEN=0
SHA=$2
SET_ARG=$1
shift 2
# **An option that takes a value is given once**, judged here for every option
# but the switches, which may repeat, so a new option needs no line of its own.
# The last of two would be taken with no word.
declare -A GIVEN=()
while [ $# -gt 0 ]; do
  case "$1" in
    --install) ;;
    --*)
      if [ $# -ge 2 ]; then
        [ -z "${GIVEN[$1]+given}" ] \
          || die "$1 is given twice, ${GIVEN[$1]@Q} and then ${2@Q}, and neither is taken: give it once (a list is one value, comma-separated)"
        GIVEN[$1]=$2
      fi ;;
  esac
  case $1 in
    --install) INSTALL=1; shift ;;
    --models-root) [ $# -ge 2 ] || die "--models-root takes the path of the models root"; MODELS_ROOT=$2; MODELS_ROOT_GIVEN=1; shift 2 ;;
    *) die "unknown argument $1. $USAGE" ;;
  esac
done
[[ "$SHA" =~ ^[0-9a-f]{64}$ ]] || die "the manifest sha256 '$SHA' is not 64 lowercase hex digits"
SET=$(realpath -e -- "$SET_ARG" 2>/dev/null) && [ -d "$SET" ] || die "the carry set $SET_ARG is not a directory"
[ "$HERE" = "$SET/deploy" ] \
  || die "this script runs from $HERE, not from the deploy copy of the set it installs ($SET/deploy): run that set's own install-carry.sh"
command -v python3 >/dev/null || die "no python3 on PATH, which the set's check needs"
command -v ldd >/dev/null || die "no ldd on PATH, which the resolution check needs"
refusal=$(selinux_tools_refusal)
[ -z "$refusal" ] || die "$refusal"

PREFIX=${WEAVER_PREFIX:-/opt/weaver}
ADMIN_BASE=${WEAVER_ADMIN_CONFIG:-/etc/weaver/admin}
STACK=${WEAVER_STACK_RECORD:-/etc/weaver/stack}
OPERATOR=${WEAVER_OPERATOR:-${SUDO_USER:-$USER}}
AGENT_DIR=${WEAVER_AGENT_DIR:-/var/lib/weaver-agent}
if [ "$MODELS_ROOT_GIVEN" = 1 ]; then
  refusal=$(models_root_refusal "$MODELS_ROOT" "$ADMIN_BASE" "$AGENT_DIR")
  [ -z "$refusal" ] || die "--models-root: $refusal"
fi
PROGRAM_DIRS=${WEAVER_PROGRAM_DIRS:-/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin}
[[ "$PREFIX" == /?* ]] || die "WEAVER_PREFIX $PREFIX is not an absolute path below /"
LOOP_PYTHON=${WEAVER_LOOP_PYTHON:-/usr/bin/python3}
LOCK=${WEAVER_INSTALL_LOCK:-/run/weaver-install.lock}
[[ "$LOCK" == /?* ]] || die "WEAVER_INSTALL_LOCK $LOCK is not an absolute path below /"
loop_paths "$PREFIX"

refuse_python_install "$PREFIX" "$PREFIX/bin"
admin_bin_dir_plain "$PREFIX/bin" \
  || die "the prefix $PREFIX holds a character outside [A-Za-z0-9/._-], which the weaver-admin service's unit cannot name in ExecStart= unquoted: name a plain prefix"

# ---------------------------------------------------------------- 1. box facts
say "box"
plan "operator      $OPERATOR"
plan "carry set     $SET"
plan "manifest      $SHA"
plan "prefix        $PREFIX"
plan "admin base    $ADMIN_BASE"
plan "stack record  $STACK"
plan "agent dir     $AGENT_DIR"
plan "programs in   $PROGRAM_DIRS"
plan "units in      $ADMIN_UNIT_DIR"
plan "loop python   $LOOP_PYTHON"
plan "install lock  $LOCK"

# **held_closed PATH: admin's rule for what a root process may trust**, per
# weaver-admin-Spec section 9 (`judge_ancestors`). PATH, resolved to its
# canonical path, and every directory above it up to `/`, must be owned by uid
# 0 and writable by no group or other, unless it is a sticky directory, which
# keeps another principal from renaming an entry it does not own. Fails
# printing the first component that is not so, or the path where it does not
# resolve. Every deploy script carrying it carries this same text.
held_closed() {
  local at owner mode
  at=$(realpath -e -- "$1" 2>/dev/null) || { printf '%s' "$1"; return 1; }
  while :; do
    read -r owner mode < <(stat -c '%u %a' -- "$at" 2>/dev/null) || { printf '%s' "$at"; return 1; }
    if [ "$owner" != 0 ] || { (( 8#$mode & 8#022 )) && ! { [ -d "$at" ] && (( 8#$mode & 8#1000 )); }; }; then
      printf '%s' "$at"; return 1
    fi
    [ "$at" = / ] && return 0
    at=$(dirname -- "$at")
  done
}

# **creatable_in DIR: where a root step may make a new name.** DIR must be
# held closed, and also writable by no group or other even when sticky: the
# sticky bit keeps another principal from renaming an entry it does not own,
# but not from claiming a name that does not exist yet, which a later root
# `install -d` or `tee` would then follow (Codex on #45). Fails printing DIR.
creatable_in() {
  local bad mode
  bad=$(held_closed "$1") || { printf '%s' "$bad"; return 1; }
  read -r _ mode < <(stat -c '%u %a' -- "$(realpath -e -- "$1")" 2>/dev/null) || { printf '%s' "$1"; return 1; }
  (( 8#$mode & 8#022 )) && { printf '%s' "$1"; return 1; }
  return 0
}

standing() { # standing PATH: 0 stands, 1 absent, refuses where it cannot tell
  local err
  if err=$(LC_ALL=C stat -- "$1" 2>&1 >/dev/null); then return 0; fi
  case "$err" in *"No such file or directory"*) return 1 ;; esac
  die "cannot tell whether $1 stands: $err"
}
# **A second set on a box that holds one** is refused: a carried update is not
# built yet, and two writers of one record is how a box drifts.
# The way to a newer set, named in each refusal below: the new set's own
# decommission.sh, since the purge removes the copy under the prefix.
TAKE_DOWN="take the box down with the new set's own deploy/decommission.sh, which archives and removes every agent on the box and the stack, and then run this script (deploy/REDEPLOY.md section 3a)"
# **check_destinations: every check on where this install puts things**, made
# by the plan and made again under the install lock (#708), since only the
# checks made while the lock is held admit an install. Refuses naming the
# first that fails.
check_destinations() {
  local standing_prefix listing part placed at bad made_in
  if standing "$STACK"; then
    # The prefix the standing record names, not this run's.
    standing_prefix=""
    { IFS= read -r standing_prefix < "$STACK/prefix"; } 2>/dev/null || true
    [ -n "$standing_prefix" ] || standing_prefix="<prefix>"
    die "$STACK already stands, so this box holds a stack. To put a newer carry set on it, $TAKE_DOWN. Run the new set's copy, not $standing_prefix/deploy/decommission.sh: the purge removes $standing_prefix/deploy, so a rerun after a removal that failed would find no script there."
  fi
  if standing "$ADMIN_BASE"; then
    listing=$(LC_ALL=C ls -A -- "$ADMIN_BASE" 2>&1) || die "cannot list $ADMIN_BASE to see whether it holds configuration: $listing"
    [ -z "$listing" ] || die "$ADMIN_BASE already holds configuration. This is a first install; $TAKE_DOWN."
  fi
  for part in bin lib deploy; do
    if standing "$PREFIX/$part"; then die "$PREFIX/$part already stands. This is a first install; $TAKE_DOWN."; fi
  done
  # Each place this script makes is judged as bootstrap-stack.sh judges it, the
  # prefix among them, since its library directory joins every agent's library
  # path.
  for placed in "$PREFIX" "$ADMIN_BASE" "$STACK" "$AGENT_DIR" "$ADMIN_UNIT_DIR" "$CONNECTOR_BIN"; do
    at=$placed
    while ! standing "$at"; do at=$(dirname -- "$at"); done
    # **Each is a directory or absent** (#629's review): a file at the path
    # would pass the ownership judgment, and make_dir leaves what stands.
    [ -d "$at" ] || die "$at stands and is not a directory, so $placed cannot be made or used as one"
    if [ "$at" = "$placed" ]; then
      bad=$(held_closed "$at") || die "$placed is not held closed by root at $bad, so admin would refuse it"
    else
      bad=$(creatable_in "$at") || die "$placed would be made under $bad, where another principal could claim the missing name first"
    fi
  done
  # **Where this install makes names, standing** (#629's review): the prefix
  # (its bin, lib and deploy, and the copy root checks) and the unit folder
  # (the units) and the connectors' folder are judged creatable_in, not held closed alone, since a
  # sticky open folder lets another principal claim a missing name first.
  for made_in in "$PREFIX" "$ADMIN_UNIT_DIR" "$CONNECTOR_BIN"; do
    if standing "$made_in"; then
      bad=$(creatable_in "$made_in") || die "$made_in is where this install makes names, and another principal could claim one first at $bad"
    fi
  done
}
# **check_lock_place: the install lock's folder stands, a directory held
# closed by root and writable by no other principal, so only root can make
# the lock's name (#708)**; and where the lock's name stands, it is a plain
# file, not a link. **LOCK becomes the judged path** (CodeRabbit on #711):
# the folder is judged as it resolves, so LOCK is rewritten to that resolved
# folder and the lock's name, and every root step and the open act on the
# path judged, never on a link above it that another principal could turn
# after the judgment.
check_lock_place() {
  local folder bad resolved
  folder=$(dirname -- "$LOCK")
  standing "$folder" && [ -d "$folder" ] \
    || die "the install lock's folder $folder does not stand as a directory, so no install can take the lock $LOCK: name one that stands (WEAVER_INSTALL_LOCK)"
  bad=$(creatable_in "$folder") \
    || die "the install lock's folder $folder is not held closed by root at $bad, so another principal could claim the lock's name $LOCK"
  resolved=$(realpath -e -- "$folder") \
    || die "the install lock's folder $folder does not resolve, so no install can take the lock $LOCK"
  [ "$resolved" = / ] && resolved=""
  LOCK=$resolved/$(basename -- "$LOCK")
  if standing "$LOCK"; then
    [ -f "$LOCK" ] && [ ! -L "$LOCK" ] || die "$LOCK stands and is not a plain file, so it cannot be the install lock"
  fi
  return 0
}
check_destinations
check_lock_place

# ---------------------------------------------------------------- 2. the set
say "set"
COMMIT=$(python3 "$HERE/carry_set.py" check "$SET" "$SHA") \
  || die "the carry set at $SET is not the set $SHA names (carry_set.py said why above)"
ROWS=$(python3 "$HERE/carry_set.py" rows "$SET" "$SHA") || die "the manifest's rows cannot be read"
plan "commit        $COMMIT"
plan "entries       $(wc -l <<<"$ROWS"), each equal to its manifest row"

# **What stands where the connectors go** (deploy/connectors.sh), before anything
# is asked of sudo, and once more under the install lock.
CONNECTOR_FILES=$(connector_files "$SET/connectors" "$SET/units") || die "the set's connectors or their units could not be read"
connector_judge "$CONNECTOR_FILES" "" || die "$CONNECTOR_WHY"

# The grant, as the operator, before anything is asked of sudo: an
# interpreter that cannot run the loop refuses the install here.
LOOP_GRANT=$(loop_grant "$LOOP_PYTHON" "$LOOP_PYCACHE") \
  || die "the loop runner's grant could not be computed from $LOOP_PYTHON (said above), so no agent on this box could load its loop; nothing is placed"

say "plan"
plan "copy the set into a directory root makes closed under $PREFIX, and check it there"
plan "install -d $PREFIX/bin $PREFIX/lib $PREFIX/deploy  (root, 0755), and each entry from the checked copy but the connectors, which go in their own folder, the unit templates, which are laid rendered, the SELinux module, which is loaded, and the loop runner's files, which go in its folder"
plan "install -d $LOOP_DIR (root:root 0755): $LOOP_FILES from the set's loop/ and grant (root:root 0644), the grant computed from $(sed -n 's/^interpreter [0-9a-f]* //p' <<<"$LOOP_GRANT")"
plan "install -d $LOOP_PYCACHE (root:root 0755), empty"
plan "no loader entry and no ldconfig: library-path = $PREFIX/lib"
plan "judge the deploy copy against the programs in $PROGRAM_DIRS"
plan "write $STACK/{worker-binary,spu-binary,gate-binary,shell-binary,shell-con-binary,python-interpreter,coordination-root,library-path,prefix,agent-directory,install-tuple}  (root, 0755 / 0644)"
connector_plan "$CONNECTOR_FILES"
plan "write $STACK/gate-con-binary = $CONNECTOR_BIN/gate-con, $STACK/$CONNECTOR_RECORD, the digests of the connectors and their units, and the install tuple's gate-con and admin-con lines"
if [ -n "$MODELS_ROOT" ]; then
  plan "write $STACK/models-root = $MODELS_ROOT  (--models-root)"
else
  plan "no models-root written: no --models-root, so agents made now read beneath $MODELS_ROOT_DEFAULT"
fi
plan "install -d $ADMIN_BASE and $AGENT_DIR (root:root 0755)"
for unit in $ADMIN_UNITS; do
  # Read first, so a read that fails is a refusal naming the unit rather than
  # a blank word inside the plan's line, which set -e does not see.
  unit_state=$(admin_unit_state "$SET/units" "$PREFIX/bin" "$unit") \
    || die "the state of $ADMIN_UNIT_DIR/$unit could not be read against the set's units/$unit.in"
  plan "lay $ADMIN_UNIT_DIR/$unit (root:root 0644) from root's checked copy of units/$unit.in, this set's reading $unit_state"
done
if admin_systemd; then
  plan "then systemctl daemon-reload, try-restart $ADMIN_UNITS where they run, and enable and start them where weaver-admin and weaver-admincon stand, refusing unless each it reached reads active after a settle, the service restarted by systemd no time in it"
else
  plan "systemd does not manage this box: the units are laid, and nothing enables or starts them"
fi
plan "$(selinux_plan)"
[ -d "$PREFIX/models" ] && plan "$PREFIX/models stands: $(ls "$PREFIX/models" | wc -l) entries" || plan "$PREFIX/models is absent: copy the artifacts before declaring an agent"
[ "$INSTALL" -eq 1 ] || { say "plan only. rerun with --install"; exit 0; }

# ---------------------------------------------------------------- 3. install
say "install"
# **The credential is taken without a password where sudo grants one** (the
# clone proof, 2026-12-01): an account holding NOPASSWD beside a password
# rule is asked a password by `sudo -v` while every `sudo -n <command>` runs,
# so `sudo -n true` is tried first.
{ sudo -n true 2>/dev/null || sudo -v; } || die "--install needs sudo"
# **The install lock** (#708): taken before anything is checked again or
# placed, and held on LOCK_FD until the run ends. Root makes the name if it is
# absent and hands it to this account, 0600, in place, never replacing the
# file another run may hold. An open this account is refused means another
# install's account set the owner since, so the lock is held; so does a flock
# that does not take. Neither arms the undo or places anything.
check_lock_place
LOCK_HELD="another install on this box holds the install lock $LOCK, so this one places nothing and removes nothing. Rerun once it has finished"
sudo touch -- "$LOCK" || die "root could not make the install lock $LOCK"
{ sudo chown -- "$(id -un)" "$LOCK" && sudo chmod 0600 -- "$LOCK"; } \
  || die "root could not hand the install lock $LOCK to this account"
if ! { exec {LOCK_FD}<"$LOCK"; } 2>/dev/null; then
  die "$LOCK_HELD (its account has set the lock's owner since this run's)"
fi
# The flock is taken by the box's python3 on this shell's descriptor, which
# it inherits: a flock belongs to the open file, so it stays held on LOCK_FD
# once python3 exits, as util-linux flock's would. 75 means another run holds it.
rc=0
python3 -I -c 'import fcntl, sys
try:
    fcntl.flock(int(sys.argv[1]), fcntl.LOCK_EX | fcntl.LOCK_NB)
except BlockingIOError:
    sys.exit(75)' "$LOCK_FD" || rc=$?
[ "$rc" -ne 75 ] || die "$LOCK_HELD"
[ "$rc" -eq 0 ] || die "the install lock $LOCK could not be taken (python3 said why above); nothing is placed"
plan "took the install lock $LOCK"
check_destinations
connector_judge "$CONNECTOR_FILES" "" || die "$CONNECTOR_WHY"
# Every variable undo reads is set before any trap is, since undo runs
# under set -u.
STAGING=""
RECORD=""
PLACED=0
MADE=()
# The connectors this run lays, each named before it is laid. One that stood
# already is never removed.
LAID=()
# **What a refused install placed is removed**, with the copy root checked,
# the record it was filling, and each directory this run made, deepest
# first and only if empty: none of the prefix's three directories and no
# stack record stood before (section 1). A further signal during the undo
# is ignored, so the undo always finishes.
# **What the undo could not remove is named** (#629's review): each step
# runs whatever the one before it met, and a path still standing after its
# removal is printed, since a rerun refuses while the prefix's bin, lib or
# deploy stands.
#
# **A signal runs the undo itself** (`leave`), and never leaves it to the EXIT
# trap: a second signal, which a dropped connection sends, can arrive once
# that trap has begun and before the undo holds signals, and an `exit` there
# removed nothing.
leave() {
  undo
  trap - EXIT
  exit "$1"
}
undo() {
  local i p left=()
  trap '' INT TERM HUP
  if [ "$PLACED" -eq 1 ]; then
    sudo rm -rf -- "${PREFIX:?}/bin" "${PREFIX:?}/lib" "${PREFIX:?}/deploy" || true
    for p in "$PREFIX/bin" "$PREFIX/lib" "$PREFIX/deploy"; do
      if [ -e "$p" ] || [ -L "$p" ]; then left+=("$p"); fi
    done
  fi
  for p in "${LAID[@]}"; do
    sudo rm -f -- "$p" "${p%/*}/.${p##*/}.new" || true
    if [ -e "$p" ] || [ -L "$p" ]; then left+=("$p"); fi
  done
  if [ -n "$STAGING" ]; then
    sudo rm -rf -- "${STAGING:?}" || true
    if [ -e "$STAGING" ] || [ -L "$STAGING" ]; then left+=("$STAGING"); fi
  fi
  if [ -n "$RECORD" ]; then
    sudo rm -rf -- "${RECORD:?}" || true
    if [ -e "$RECORD" ] || [ -L "$RECORD" ]; then left+=("$RECORD"); fi
  fi
  for ((i = ${#MADE[@]} - 1; i >= 0; i--)); do sudo rmdir -- "${MADE[i]}" 2>/dev/null || true; done
  if [ ${#left[@]} -gt 0 ]; then
    printf '\nNOT REMOVED: %s. These stand after the undo, so what was placed is not all removed, and a rerun refuses while any of the prefix'"'"'s bin, lib or deploy stands: remove them as root, then rerun.\n' "${left[*]}" >&2
  fi
}
trap undo EXIT
trap 'leave 130' INT
trap 'leave 143' TERM HUP
# **make_dir DIR: DIR and each missing directory above it, root's, 0755**,
# each one this run made named for the undo. A directory that stands is left
# as it is, its mode included.
make_dir() {
  local d=$1 missing=()
  while ! standing "$d"; do missing=("$d" "${missing[@]}"); d=$(dirname -- "$d"); done
  [ ${#missing[@]} -gt 0 ] || return 0
  # Named before the make, so a make that fails part way leaves no folder
  # it made for the undo to miss; one never made is passed over by rmdir.
  MADE+=("${missing[@]}")
  sudo install -d -o root -g root -m 0755 "${missing[@]}" || die "root could not make ${missing[-1]}"
}
make_dir "$PREFIX"
STAGING=$(sudo mktemp -d "$PREFIX/.carry-XXXXXX") || die "root could not make the directory to check the set in"
sudo install -d -o root -g root -m 0755 "$STAGING/bin" "$STAGING/lib" "$STAGING/deploy" "$STAGING/units" "$STAGING/loop" "$STAGING/selinux" "$STAGING/connectors"
sudo install -o root -g root -m 0644 "$SET/MANIFEST" "$STAGING/MANIFEST"
while IFS=$'\t' read -r kind _ mode path; do
  if [ "$kind" = link ]; then
    sudo cp -a -- "$SET/$path" "$STAGING/$path"
  else
    sudo install -o root -g root -m "$mode" "$SET/$path" "$STAGING/$path"
  fi
done <<<"$ROWS"
# **Root's check runs root's copy of the checker**, once root has read, with
# this script's own code and the box's python3, that its copy of the
# manifest is the one SHA names and that its copy of carry_set.py is the file
# that manifest names.
sudo python3 -I -c 'import hashlib, sys
manifest, sha, checker = sys.argv[1:4]
digest = lambda p: hashlib.sha256(open(p, "rb").read()).hexdigest()
if digest(manifest) != sha:
    sys.exit(f"root'"'"'s copy of the manifest is not the one {sha} names")
rows = [l.split("\t") for l in open(manifest, encoding="ascii").read().splitlines()[2:]]
named = [r[1] for r in rows if len(r) == 4 and r[0] == "file" and r[3] == "deploy/carry_set.py"]
if len(named) != 1 or digest(checker) != named[0]:
    sys.exit("root'"'"'s copy of deploy/carry_set.py is not the file the manifest names")' \
  "$STAGING/MANIFEST" "$SHA" "$STAGING/deploy/carry_set.py" \
  || die "root's copy of the set is not the set $SHA names; nothing is placed"
CHECKER=$STAGING/deploy/carry_set.py
sudo python3 -I "$CHECKER" check "$STAGING" "$SHA" >/dev/null \
  || die "root's copy of the set is not the set $SHA names (carry_set.py said why above); nothing is placed"
plan "checked root's copy"
PLACED=1
sudo install -d -o root -g root -m 0755 "$PREFIX/bin" "$PREFIX/lib" "$PREFIX/deploy"
sudo install -d -o root -g root -m 0755 "$LOOP_DIR" "$LOOP_PYCACHE"
# The unit templates are laid rendered once the record stands, never placed.
# The loop runner's files, files alone (carry_set.py), go in its folder.
while IFS=$'\t' read -r kind _ mode path; do
  case $path in
    build-tuple | units/* | selinux/* | connectors/*) continue ;;
    loop/*) dest=$LOOP_DIR/${path#loop/} ;;
    *) dest=$PREFIX/$path ;;
  esac
  if [ "$kind" = link ]; then
    sudo cp -a --remove-destination -- "$STAGING/$path" "$dest"
    sudo chown -h root:root -- "$dest"
  else
    sudo install -o root -g root -m "$mode" "$STAGING/$path" "$dest"
  fi
done <<<"$ROWS"
# The grant from the text the operator's step computed, written by root into
# root's closed copy, so nothing the operator can still write is placed, and
# staged beside its name by `install -T` and renamed over it, as lay_loop
# lays it: never written through a link, never read in part.
printf '%s\n' "$LOOP_GRANT" | sudo tee "$STAGING/grant" >/dev/null
sudo install -T -o root -g root -m 0644 "$STAGING/grant" "$LOOP_DIR/.grant.new"
sudo mv -T -- "$LOOP_DIR/.grant.new" "$LOOP_DIR/grant"
plan "placed the set's entries under $PREFIX, and laid $LOOP_DIR ($LOOP_FILES grant) and $LOOP_PYCACHE"
# **The connectors**, from root's checked copy into their own folder.
make_dir "$CONNECTOR_BIN"
for p in "${CONNECTOR_LAY[@]}"; do
  [ "${p%/*}" = "$CONNECTOR_BIN" ] || continue
  LAID+=("$p")
  lay_connectors "$STAGING/connectors" "" "$p" || die "$p could not be laid; what was placed is removed"
  plan "laid $p"
done
connectors_stand "$CONNECTOR_FILES" "$CONNECTOR_BIN" || die "a connector is not the set's (named above); what was placed is removed"
# **The SPU as admin's start step runs it**: the library path alone, none of
# the operator's loader variables. Read whole, then judged.
rc=0
LDD_SAID=$(env -u LD_LIBRARY_PATH -u LD_PRELOAD -u LD_AUDIT -u GLIBC_TUNABLES \
  LD_LIBRARY_PATH="$PREFIX/lib" ldd "$PREFIX/bin/weaver-spu" 2>&1) || rc=$?
[ "$rc" -eq 0 ] || { printf '%s\n' "$LDD_SAID" >&2; die "ldd could not read the placed weaver-spu (it exited $rc); what was placed is removed"; }
TUPLE=$(sudo python3 -I "$CHECKER" tuple "$STAGING" "$PREFIX" "$LDD_SAID" "$SHA") \
  || die "the placed stack is not the set as carried (carry_set.py said why above); what was placed is removed"
# **The connectors' two lines**, as install_tuple writes them
# (deploy/install-tuple.sh), after `loop.grant`. They reach awk through its
# environment, never `-v`, which reads a backslash as an escape.
TUPLE=$(printf '%s\n' "$TUPLE" | CONNECTOR_LINES=$(connector_tuple_lines "$CONNECTOR_FILES") awk '
  {print} /^loop\.grant = / {print ENVIRON["CONNECTOR_LINES"]; put++}
  END {exit put == 1 ? 0 : 1}') \
  || die "the install tuple holds no one loop.grant line to put the connectors' after; what was placed is removed"
plan "weaver-spu resolves its engine and runtime from $PREFIX/lib, each runtime file the build's"
# **The deploy copy calls only programs this box carries** (#610): the names
# in the program directories, listed by the shell alone.
box_programs() {
  local d f IFS=:
  for d in $PROGRAM_DIRS; do
    [ -d "$d" ] || continue
    for f in "$d"/*; do
      if [ -x "$f" ]; then printf '%s\n' "${f##*/}"; fi
    done
  done
}
python3 "$PREFIX/deploy/program_check.py" --programs <(box_programs) --copy "$PREFIX/deploy/deployed-copy.txt" \
  || die "the deploy copy calls a program this box does not carry (program_check.py named each above); what was placed is removed"
plan "the deploy copy calls only programs this box carries"

say "stack record"
make_dir "$(dirname -- "$STACK")"
RECORD=$(sudo mktemp -d "$(dirname -- "$STACK")/.stack-XXXXXX") || die "root could not make the directory to fill the stack record in"
w() { printf '%s\n' "$2" | sudo tee "$RECORD/$1" >/dev/null; sudo chmod 0644 "$RECORD/$1"; plan "$1 = $2"; }
w worker-binary "$PREFIX/bin/worker"
w spu-binary "$PREFIX/bin/weaver-spu"
w gate-binary "$PREFIX/bin/weaver-gate"
w shell-binary "$PREFIX/bin/busybox"
# shell-con's two keys, as bootstrap-stack.sh writes them (weaver-admin-Spec
# section 9): the set carries shell-con among its members, and the pinned
# interpreter's tree is laid apart from this script.
w shell-con-binary "$PREFIX/bin/weaver-shell-con"
w python-interpreter "$PREFIX/lib/weaver-shell-con-python/bin/python3.10"
w coordination-root /run
w library-path "$PREFIX/lib"
w prefix "$PREFIX"
w agent-directory "$AGENT_DIR"
w gate-con-binary "$CONNECTOR_BIN/gate-con"
printf '%s\n' "$CONNECTOR_FILES" | sudo tee "$RECORD/$CONNECTOR_RECORD" >/dev/null
sudo chmod 0644 "$RECORD/$CONNECTOR_RECORD"
plan "$CONNECTOR_RECORD: $(wc -l <<<"$CONNECTOR_FILES") files by digest"
connectors_adopted_said
[ -z "$MODELS_ROOT" ] || w models-root "$MODELS_ROOT"

say "tuple"
printf '%s\n' "$TUPLE" | sed 's/^/   /'
printf '%s\n' "$TUPLE" | sudo tee "$RECORD/install-tuple" >/dev/null
sudo chmod 0644 "$RECORD/install-tuple"
make_dir "$ADMIN_BASE"
plan "admin base $ADMIN_BASE (empty)"
make_dir "$AGENT_DIR"
# **The record stands whole or not at all**: renamed into place last, never
# over a record that came to stand meanwhile (rename(2) replaces an empty
# directory, so no-clobber), the filled directory still standing meaning the
# rename did not happen.
# Signals are held from the rename until the run's state says the install
# stands, so no undo removes a stack the record already names. `mv -n` exits
# 0 whether or not it renamed, so the filled directory still standing is
# what says the rename did not happen.
sudo chmod 0755 "$RECORD"
trap '' INT TERM HUP
sudo mv -T -n -- "$RECORD" "$STACK" || true
[ ! -e "$RECORD" ] || die "the stack record could not be renamed to $STACK, which may have come to stand meanwhile; what was placed is removed"
RECORD=""
PLACED=0
MADE=()
LAID=()
trap 'leave 130' INT
trap 'leave 143' TERM HUP

# **The SELinux module, before the service**, so the service starts in its own
# domain. The stack stands from here, so a refusal names it as installed.
say "selinux"
load_selinux_module "$STAGING/selinux/$SELINUX_MODULE.pp" "$(sed -n 's/^selinux-policy = //p' <<<"$TUPLE")" \
  || die "the SELinux module could not be loaded, or a folder not labelled (said above). The stack stands installed at $PREFIX and its record at $STACK, and the weaver-admin service's units are not laid; put the cause right, then $TAKE_DOWN."
plan "$(selinux_plan)"

# **The weaver-admin service's units**, rendered from root's checked copy:
# its directory is made passable, never writable, by the operator whose
# shell renders each, and every entry in it is root's. The stack stands from
# here, so a refusal names it as installed and removes root's copy alone.
say "admin service"
# The units stay as far as the step got: laid, and enabled and started where
# the accounts stood. The take-down disables, stops and removes them with the
# box's accounts (#687), and where no box account stands they were never
# enabled, and the next install lays them again.
NOT_LAID="the stack stands installed at $PREFIX and its record at $STACK, and the units this step laid stay in $ADMIN_UNIT_DIR, enabled and started where the accounts stood, which the take-down disables, stops and removes with those accounts"
sudo chmod 0711 "$STAGING"
for unit in $ADMIN_UNITS; do
  lay_admin_unit "$STAGING/units" "$PREFIX/bin" "$unit" \
    || die "$ADMIN_UNIT_DIR/$unit could not be laid. $NOT_LAID; put the cause right, then $TAKE_DOWN."
  plan "laid $ADMIN_UNIT_DIR/$unit"
done
# The connectors' units, laid and neither enabled nor started: create-agent.sh
# enables an agent's gate-con, and the pairing its admin-con.
for p in "${CONNECTOR_LAY[@]}"; do
  [ "${p%/*}" != "$CONNECTOR_BIN" ] || continue
  lay_connectors "" "$STAGING/units" "$p" || die "$p could not be laid. $NOT_LAID; put the cause right, then $TAKE_DOWN."
  plan "laid $p"
done
if admin_systemd; then
  # A service left running (a purge that kept the box's accounts stops none)
  # is restarted onto what this run laid. One that does not run is left as it
  # is.
  # shellcheck disable=SC2086
  enable_admin_service $ADMIN_UNITS \
    || die "systemctl refused a step for the weaver-admin service's units, or one is not active, named above. $NOT_LAID; put the cause right, then $TAKE_DOWN."
else
  plan "systemd does not manage this box: nothing enabled or started"
fi
undo
trap - EXIT INT TERM HUP
say "installed carry set ${SHA:0:12} at $COMMIT"
