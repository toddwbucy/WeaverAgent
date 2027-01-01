# shellcheck shell=bash
# **The weaver-admin service's units**, laid by bootstrap-stack.sh,
# update-stack.sh and install-carry.sh, one definition for all three (act one,
# child 6; the operator
# contract section 8). decommission.sh reads the same folder and names to
# take them down with the box's accounts (#687). Sourced, never run. The
# units' text is each unit's
# `<unit>.in`, read from the folder the caller names (the repository's
# deploy/units, or the units/ of a carry set root has checked), with the
# install's bin folder put in.
#
# - ADMIN_UNIT_DIR: where the units go, WEAVER_UNIT_DIR or /etc/systemd/system,
#   each root's 0644.
# - ADMIN_UNITS: the two units, the socket first.
# - The socket names two box accounts, weaver-admin and weaver-admincon, which
#   create-agent.sh makes with the first agent. Until both stand the units are
#   laid and neither enabled nor started, and create-agent.sh enables and
#   starts them once it has made the accounts.
# - The service serves one admin base, /etc/weaver/admin (weaver-admin-service's
#   fixed base), so an agent made under another is none of its.
#
# - A start or a restart is checked: after ADMIN_SETTLE seconds each unit it
#   reached must read active, and each service among them must have been
#   restarted by systemd no time in the settle, else the step is refused,
#   naming the journal. Under Type=exec, start answers 0 once the binary is
#   executed, so a service that exits at once would otherwise read as started
#   while Restart=on-failure loops it into its start limit, and the socket with
#   it, and one sample of is-active can land in a restarted run's live second.
# - The bin folder is put into ExecStart= unquoted, so a stack script refuses
#   a prefix holding any character outside [A-Za-z0-9/._-] (admin_bin_dir_plain)
#   before it lays a unit.
#
# The unit folder, the run folder, the served base and the settle come from
# the environment only for the deploy tests' fixture.

ADMIN_UNIT_DIR=${WEAVER_UNIT_DIR:-/etc/systemd/system}
ADMIN_UNITS="weaver-admin.socket weaver-admin.service"
ADMIN_SERVED_BASE=${WEAVER_ADMIN_SERVED_BASE:-/etc/weaver/admin}
# Longer than the service's RestartSec=2, so a service that exited at once is
# read in its restart wait or failed, never in its first second.
ADMIN_SETTLE=${WEAVER_ADMIN_SETTLE:-3}
# The units that read active before enable_admin_service's first step, which
# it sets. Empty until then, so a rollback before that step restarts nothing.
# ADMIN_BEFORE_READ is 1 only once every unit's state was read and printed one,
# so a rollback never takes a read cut short, by a signal or a manager that did
# not answer, for units that were not running.
ADMIN_ACTIVE_BEFORE=()
ADMIN_BEFORE_READ=0
# ADMIN_RESTART_ISSUED is 1 from the moment enable_admin_service issues its
# try-restart, so a rollback restarts a unit only where the step can have
# restarted it, never after a step refused at its daemon-reload.
ADMIN_RESTART_ISSUED=0
# ADMIN_START_ISSUED is 1 from the moment enable_admin_service issues its
# start, so a rollback stops each unit that did not run before whatever its
# state then reads (#667's second review): a service in its automatic-restart
# wait reads activating, and only a stop cancels its retry.
ADMIN_START_ISSUED=0

# **The system's own directories, none of them an install prefix** (#162):
# decommission.sh lists a prefix's bin, lib and deploy whole and removes them,
# so it refuses one of these, and bootstrap-stack.sh refuses to install there.
# A directory below one is a prefix like any other.
SYSTEM_DIRS="/ /bin /boot /dev /etc /home /lib /lib64 /media /mnt /opt /proc /root /run /sbin /srv /sys /tmp /usr \
/usr/local /usr/bin /usr/lib /usr/lib64 /usr/libexec /usr/sbin /usr/share /var /var/lib /var/tmp"
# system_dir PATH: 0 where PATH is one of them, as spelled or as the links on
# its way resolve it.
system_dir() {
  local p
  for p in "$(realpath -m -s -- "$1")" "$(realpath -m -- "$1")"; do
    case " ${SYSTEM_DIRS//$'\n'/ } " in *" $p "*) return 0 ;; esac
  done
  return 1
}

# **admin_root COMMAND...**: how admin_restarts and admin_settled reach
# systemctl as root. sudo for the stack scripts. create-agent.sh defines it
# again over its own `root`, which runs the command directly where the
# operator is root.
admin_root() {
  sudo "$@"
}

# **systemd manages this box**: its run folder (WEAVER_SYSTEMD_RUN, else
# /run/systemd/system) stands and systemctl resolves.
admin_systemd() {
  [ -d "${WEAVER_SYSTEMD_RUN:-/run/systemd/system}" ] && command -v systemctl >/dev/null
}

# **admin_bin_dir_plain DIR**: 0 where DIR holds only [A-Za-z0-9/._-], the
# characters systemd reads in ExecStart= as the path's own with no quoting or
# escape, and 1 otherwise (a space splits the command line, a backslash or a
# percent sign is an escape or a specifier).
admin_bin_dir_plain() {
  [[ $1 =~ ^[A-Za-z0-9/._-]+$ ]]
}

# **render_admin_unit UNITS BIN_DIR UNIT**: the unit's text, UNITS/UNIT.in
# with the install's bin folder put in, on standard output. Put in by the shell's own replacement,
# the folder quoted, so no character of its path is read as a pattern's.
render_admin_unit() {
  local text
  text=$(<"$1/$3.in") || return 1
  printf '%s\n' "${text//@BIN_DIR@/"$2"}"
}

# **admin_unit_state UNITS BIN_DIR UNIT**: NEW, CHANGED or unchanged, the unit
# as this run would lay it against what stands, each read whole and compared
# as text (a unit differing only in the newlines that end it reads unchanged).
admin_unit_state() {
  local want have
  if [ ! -f "$ADMIN_UNIT_DIR/$3" ]; then
    printf 'NEW'
    return 0
  fi
  want=$(render_admin_unit "$1" "$2" "$3") || return 1
  have=$(<"$ADMIN_UNIT_DIR/$3") || return 1
  if [ "$want" = "$have" ]; then printf 'unchanged'; else printf 'CHANGED'; fi
}

# **admin_states_active STATES UNIT...**: STATES is `systemctl is-active
# UNIT...`'s output, one state a line in the units' order. Answers 0 where
# each reads active, and otherwise names each unit that does not, with its
# state and its journal, and answers 1. A line missing reads unknown.
admin_states_active() {
  local states=$1 unit state i=0 bad=0
  local -a got=()
  shift
  mapfile -t got <<<"$states"
  for unit; do
    state=${got[i]:-unknown}
    i=$((i + 1))
    if [ "$state" != active ]; then
      printf '  FAILED: %s is %s, not active: read why with journalctl -u %s\n' "$unit" "$state" "$unit" >&2
      bad=1
    fi
  done
  return "$bad"
}

# **The accounts the socket and the service name all stand**: the weaver-admin
# account the service runs as, the connector's group the socket is grouped to,
# and the connector's account, whose uid the service reads at its start and
# exits without (weaver-admin-service's admission, section 8.1).
admin_accounts_stand() {
  getent passwd weaver-admin >/dev/null 2>&1 \
    && getent passwd weaver-admincon >/dev/null 2>&1 \
    && getent group weaver-admincon >/dev/null 2>&1
}

# **admin_restarts UNIT**: how many times systemd has restarted the service
# UNIT by its Restart= since its last start by hand (NRestarts), on standard
# output. Measured with user units on systemd 262, 2026-11-29: a start from
# stopped or failed, a restart and a try-restart set it to 0, each automatic
# restart adds 1, and a start of a unit already active, or one waiting to be
# restarted, leaves it as it was. A socket has none and prints nothing.
admin_restarts() {
  admin_root systemctl show -p NRestarts --value "$1"
}

# **admin_settled UNIT...**: called right after a start or a restart of the
# units. Reads each service's restarts, waits ADMIN_SETTLE seconds, then
# answers 0 where each unit reads active and no service among them was
# restarted by systemd in the wait, and otherwise names each that was not and
# answers 1. The count is compared with its own value before the wait, never
# with 0, since a start of a unit already active leaves an older count standing.
admin_settled() {
  local unit states bad=0 i=0 now
  local -a before=()
  for unit; do
    case $unit in *.service) before+=("$(admin_restarts "$unit")") ;; *) before+=("") ;; esac
  done
  sleep "$ADMIN_SETTLE"
  states=$(admin_root systemctl is-active "$@") || :
  admin_states_active "$states" "$@" || bad=1
  for unit; do
    case $unit in
      *.service)
        now=$(admin_restarts "$unit")
        if ! [[ ${before[i]} =~ ^[0-9]+$ && $now =~ ^[0-9]+$ ]] || [ "$now" != "${before[i]}" ]; then
          printf '  FAILED: %s was restarted by systemd in the settle (restarts %s, then %s): read why with journalctl -u %s\n' \
            "$unit" "${before[i]:-unread}" "${now:-unread}" "$unit" >&2
          bad=1
        fi
        ;;
    esac
    i=$((i + 1))
  done
  return "$bad"
}

# **loaded_agents NAMES: each agent of NAMES whose run may stand**, by
# admin's own `show` asked as root, each named with what its `show` answered
# ("m1's show answered ...", or "answered nothing"), joined by "; ", or
# nothing where every one answered unloaded: the caller's admin,
# ADMIN_PROGRAM, over its config base, ADMIN_BASE, both set by the caller
# before the call (a program handed as an argument would make this a
# wrapper the program check cannot read). **A
# restart of the weaver-admin service ends every run that stands**: the
# service holds the record's intake, and a worker whose intake ends latches
# its record and ends service (weaver-admin-Spec section 3.0, the third
# column), so the laying scripts restart it only where none stands. A `show`
# that does not answer the unloaded state, a refusal or no answer among them,
# names the agent with that answer, since a run that cannot be read is not
# judged safe to end, and the operator reads which it was.
loaded_agents() {
  local name said loaded=""
  for name in $1; do
    said=$(admin_root env WEAVER_ADMIN_CONFIG="$ADMIN_BASE" "$ADMIN_PROGRAM" show "$name" 2>/dev/null | tail -n 1) || said=""
    python3 -c 'import json, sys
try:
    d = json.loads(sys.argv[1])
except ValueError:
    sys.exit(1)
sys.exit(0 if isinstance(d, dict) and d.get("kind") == "state" and d.get("state") == "unloaded" else 1)' "$said" \
      || loaded="${loaded:+$loaded; }$name's show answered ${said:-nothing}"
  done
  printf '%s' "$loaded"
}

# **lay_admin_unit UNITS BIN_DIR UNIT**: written beside its name as
# `.<unit>.new`, made root's 0644, then renamed over the name, so the name is
# never a half-written unit.
lay_admin_unit() {
  sudo install -d -o root -g root -m 0755 "$ADMIN_UNIT_DIR" || return 1
  render_admin_unit "$1" "$2" "$3" | sudo tee "$ADMIN_UNIT_DIR/.$3.new" >/dev/null || return 1
  sudo chmod 0644 "$ADMIN_UNIT_DIR/.$3.new" || return 1
  sudo mv -T -- "$ADMIN_UNIT_DIR/.$3.new" "$ADMIN_UNIT_DIR/$3"
}

# **enable_admin_service [UNIT...]**: systemd reads the units again, each UNIT
# that runs is restarted so it runs what is now installed, and where both
# accounts stand the two are enabled and started. Where they do not, neither
# is enabled: the socket names both accounts, and a socket enabled before
# they stand fails at every boot until they do. A changed socket unit
# takes effect only when the socket is restarted, and a restart of the service
# alone keeps the old socket; the socket's restart carries the service's, by
# its Requires=. Under KillMode=process a restart ends the service's own
# process and no child of it, and the socket keeps listening across it
# (measured with user units on systemd, 2026-11-29). Then, after the settle,
# each unit started, or restarted where it ran, must read active, and no
# service among them restarted by systemd (admin_settled). Prints one line a
# step, and answers 1 where systemctl refused one or a unit is not settled.
# **ADMIN_ACTIVE_BEFORE** is left holding the units that read active before
# any step, and ADMIN_BEFORE_READ 1 where each unit's read printed a state, so
# a rollback restarts and stops by them (update-stack.sh).
enable_admin_service() {
  local unit state
  local -a ran=() check=()
  ADMIN_ACTIVE_BEFORE=() ADMIN_BEFORE_READ=0
  local whole=1
  for unit in $ADMIN_UNITS; do
    state=$(sudo systemctl is-active "$unit") || :
    [ -n "$state" ] || whole=0
    [ "$state" != active ] || ADMIN_ACTIVE_BEFORE+=("$unit")
  done
  ADMIN_BEFORE_READ=$whole
  sudo systemctl daemon-reload || return 1
  if [ $# -gt 0 ]; then
    for unit; do
      case " ${ADMIN_ACTIVE_BEFORE[*]} " in *" $unit "*) ran+=("$unit") ;; esac
    done
    ADMIN_RESTART_ISSUED=1
    sudo systemctl try-restart "$@" || return 1
    printf '  restarted %s where it ran, so it runs what is installed\n' "$*"
  fi
  if admin_accounts_stand; then
    # shellcheck disable=SC2086
    sudo systemctl enable $ADMIN_UNITS || return 1
    printf '  enabled %s\n' "$ADMIN_UNITS"
    ADMIN_START_ISSUED=1
    # shellcheck disable=SC2086
    sudo systemctl start $ADMIN_UNITS || return 1
    printf '  started %s\n' "$ADMIN_UNITS"
    # shellcheck disable=SC2206
    check=($ADMIN_UNITS)
  else
    printf '  not enabled or started: weaver-admin and weaver-admincon do not both stand yet, and create-agent.sh enables and starts the units once it has made them\n'
    check=("${ran[@]}")
  fi
  [ ${#check[@]} -gt 0 ] || return 0
  admin_settled "${check[@]}" || return 1
  printf '  %s active after %s seconds, restarted by systemd no time\n' "${check[*]}" "$ADMIN_SETTLE"
}

# **models_root_refusal PATH [TREE...]: why PATH cannot be the stack's
# models-root**, or nothing where it can (weaver-admin-Spec section 9): an
# absolute path in printable ASCII, ending in no space, spelled one way (no
# trailing `/`, no empty, `.` or `..` component), and not `/` itself, so admin
# reads it as written and `check-model` can admit an artifact beneath it. It
# is not, does not lie inside and does not hold one of MODELS_ROOT_GUARDED or
# a TREE the caller names (the admin base and the agents' directory), since
# `check-model` reads beneath it as root, as admin's `models_root` judges at
# each check. Its folders are
# not judged here: the mount may be laid after the install, and admin's
# `check-model` judges every folder above the root at each check (section 4).
# bootstrap-stack.sh and install-carry.sh refuse `--models-root` with it, and
# create-agent.sh refuses the stack record's value with it at the plan.
MODELS_ROOT_DEFAULT=/mnt/weaver/models
MODELS_ROOT_GUARDED=(/etc /usr /boot /proc /sys /dev /run /root /var/lib/weaver /var/lib/weaver-agent /mnt/weaver/state)
models_root_refusal() {
  local path=$1 tree
  [[ "$path" == /* && "$path" != *[[:cntrl:]]* ]] || { printf -- 'the models root takes an absolute path of one line: %q' "$path"; return; }
  [[ "$(printf '%s' "$path" | LC_ALL=C tr -cd '\40-\176')" == "$path" && "$path" != *" " ]] \
    || { printf -- 'the models root takes a path in printable ASCII that ends in no space: %q' "$path"; return; }
  [[ "$path" != / && "$path" != */ && "$path" != *//* && "$path" != */./* && "$path" != */../* && "$path" != */. && "$path" != */.. ]] \
    || { printf -- 'the models root %s is not spelled one way, or is / itself: no trailing /, and no empty, . or .. component' "$path"; return; }
  shift
  # The caller's trees are compared as they resolve, as admin compares the
  # judged root's: a trailing `/` or a link in a base names the folder it
  # leads to (realpath -m, which needs none of it to stand). A tree of `/`
  # holds nothing here: `//*` matches no path spelled one way.
  local trees=("${MODELS_ROOT_GUARDED[@]}")
  for tree in "$@"; do trees+=("$(realpath -m -- "$tree")"); done
  for tree in "${trees[@]}"; do
    if [[ "$path" == "$tree" || "$path" == "$tree"/* || "$tree" == "$path"/* ]]; then
      printf -- 'the models root %s is, lies inside or holds %s, which check-model would read as root' "$path" "$tree"
      return
    fi
  done
}

# **gate_con_refusal PATH: why PATH cannot be the stack's gate-con-binary**,
# or nothing where it can (weaver-admin-Spec section 4), as the root
# program's gate lines judge the binary at each line: an absolute path in
# printable ASCII, ending in no space, spelled one way (no trailing `/`, no
# empty, `.` or `..` component), a
# regular file and not a link, root's and written by no group or other, and
# every folder above it, resolved, root's and written by no group or other
# unless sticky. Read without privilege. create-agent.sh refuses the stack
# record's value with it at the plan.
gate_con_refusal() {
  local path=$1 said real dir
  [[ "$path" == /* && "$path" != *[[:cntrl:]]* ]] || { printf -- 'takes an absolute path of one line: %q' "$path"; return; }
  # **One spelling from the writer to every reader** (#705's review): the
  # install tuple's reader takes ASCII alone, and create-agent.sh and
  # weaver-admin trim white space from the value they read, so a path
  # outside printable ASCII, or ending in a space, is refused here.
  [[ "$(printf '%s' "$path" | LC_ALL=C tr -cd '\40-\176')" == "$path" && "$path" != *" " ]] \
    || { printf -- 'takes a path in printable ASCII that ends in no space: %q' "$path"; return; }
  [[ "$path" != */ && "$path" != *//* && "$path" != */./* && "$path" != */../* && "$path" != */. && "$path" != */.. ]] \
    || { printf -- '%s is not spelled one way: no trailing /, and no empty, . or .. component' "$path"; return; }
  [ ! -L "$path" ] || { printf -- 'names a link, %s: name the file it leads to' "$path"; return; }
  [ -f "$path" ] || { printf -- 'names no regular file: %s' "$path"; return; }
  said=$(stat -c '%u %a' -- "$path" 2>/dev/null) || { printf -- '%s cannot be read' "$path"; return; }
  [ "${said%% *}" = 0 ] && (( (8#${said#* } & 8#022) == 0 )) \
    || { printf -- '%s is not root'"'"'s alone (owner and mode %s): the gate lines refuse it' "$path" "$said"; return; }
  real=$(realpath -e -- "$path" 2>/dev/null) || { printf -- '%s does not resolve' "$path"; return; }
  # The stack record names the file itself, so what the gate lines resolve
  # and run is the path written: no link in any folder of its spelling.
  [ "$real" = "$path" ] || { printf -- '%s resolves to %s: name the file itself' "$path" "$real"; return; }
  dir=$real
  while [ "$dir" != / ]; do
    dir=$(dirname -- "$dir")
    said=$(stat -c '%u %a' -- "$dir" 2>/dev/null) || { printf -- '%s above it cannot be read' "$dir"; return; }
    [ "${said%% *}" = 0 ] && (( (8#${said#* } & 8#022) == 0 || (8#${said#* } & 8#1000) != 0 )) \
      || { printf -- '%s above %s is not root'"'"'s alone (owner and mode %s): the gate lines refuse it' "$dir" "$path" "$said"; return; }
  done
}
