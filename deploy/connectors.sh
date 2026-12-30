# shellcheck shell=bash
# **The two connectors on the agent's box**, gate-con and admin-con, and their
# three units, laid by bootstrap-stack.sh, update-stack.sh and install-carry.sh
# and taken down by decommission.sh: one definition for all four. Sourced after
# admin-service.sh, whose ADMIN_UNIT_DIR it uses. Never run.
#
# The programs are this repository's own (crates/weaver-connectors), built from
# the commit the stack is built from, so a box has one origin for both. The
# units' templates came from Weaver Web byte for byte and are filled in here.
#
# **What the install laid is written down** in the stack record's `connectors`:
# one `<sha256> <path>` line for each of the five files. An update replaces, and
# a take-down removes, only a file that still has the digest written there.
# Anything else that stands at one of the five names is another's, and an
# install refuses before it changes anything, unless the file is the very one
# it would lay (the planning seat's answer of 2026-12-29).

# The folder is fixed: the SELinux module labels the two programs by this path.
# The variable is for the tests.
CONNECTOR_BIN=${WEAVER_CONNECTOR_BIN:-/opt/weaver-web/bin}
CONNECTOR_PROGRAMS="gate-con admin-con"
CONNECTOR_UNITS="weaver-web-admin-con@.service weaver-web-gate-con@.service weaver-web-gate-con@.path"
# The stack record's key.
CONNECTOR_RECORD=connectors
# admin-con's PATH in its unit, the system's own folders alone.
CONNECTOR_PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin

# **render_connector_unit UNITS UNIT**: UNITS/UNIT.in with its parameters put
# in, on standard output. Each connector runs as its own box account, in the
# group of the same name. gate-con reads its config in the agent's own folder,
# beside the admin base that the weaver-admin service serves. Answers 1 where a
# line that is not a comment still holds a parameter.
render_connector_unit() {
  local text account
  text=$(<"$1/$2.in") || return 1
  case $2 in
    weaver-web-admin-con@*) account=weaver-admincon ;;
    *) account=weaver-gatecon ;;
  esac
  text=${text//@ACCOUNT@/"$account"}
  text=${text//@GROUP@/"$account"}
  text=${text//@ADMIN_PATH@/"$CONNECTOR_PATH"}
  text=${text//@BINARIES@/"$CONNECTOR_BIN"}
  text=${text//@CONFIG_ROOT@//etc/weaver-web}
  text=${text//@AGENTS_ROOT@/"$(dirname -- "$ADMIN_SERVED_BASE")"}
  if [[ $'\n'"$text" =~ $'\n'[^#$'\n'][^$'\n']*@[A-Z_]+@ ]]; then
    printf '%s.in holds a parameter that deploy/connectors.sh does not fill\n' "$2" >&2
    return 1
  fi
  printf '%s\n' "$text"
}

# **connector_files FROM UNITS**: the five files as this run would lay them, one
# `<sha256> <path>` line each, the programs read in FROM and the units rendered
# from UNITS.
connector_files() {
  local name text sum
  for name in $CONNECTOR_PROGRAMS; do
    sum=$(sha256sum <"$1/$name") || return 1
    printf '%s %s\n' "${sum%% *}" "$CONNECTOR_BIN/$name"
  done
  for name in $CONNECTOR_UNITS; do
    text=$(render_connector_unit "$2" "$name") || return 1
    sum=$(printf '%s\n' "$text" | sha256sum) || return 1
    printf '%s %s\n' "${sum%% *}" "$ADMIN_UNIT_DIR/$name"
  done
}

# **connector_way PATH**: 0 where no other principal can change what a name on
# the way to PATH means. `held_closed` resolves PATH first, so it never sees the
# folder that a link stands in, and whoever can write there could point the link
# elsewhere after the look. So each name is taken as it is written, a link
# followed one step at a time: root's, and written by no group or other, or a
# sticky folder, where another cannot rename what root owns. Ends at the first
# name that does not stand. Prints the first that is not so.
connector_way() {
  local rest=${1#/}/ at="" part to links=0 owner mode
  while [ -n "$rest" ]; do
    part=${rest%%/*} rest=${rest#*/}
    case $part in '' | .) continue ;; ..) at=${at%/*}; continue ;; esac
    [ -e "$at/$part" ] || [ -L "$at/$part" ] || return 0
    read -r owner mode < <(stat -c '%u %a' -- "$at/$part" 2>/dev/null) || { printf '%s' "$at/$part"; return 1; }
    [ "$owner" = 0 ] || { printf '%s' "$at/$part"; return 1; }
    if [ -L "$at/$part" ]; then
      links=$((links + 1))
      to=$(readlink -- "$at/$part") && [ "$links" -le 40 ] || { printf '%s' "$at/$part"; return 1; }
      case $to in /*) at="" ;; esac
      rest=${to#/}/$rest
      continue
    fi
    at=$at/$part
    if (( 8#$mode & 8#022 )) && ! { [ -d "$at" ] && (( 8#$mode & 8#1000 )); }; then
      printf '%s' "$at"; return 1
    fi
  done
}

# **connector_judge FILES RECORD**: what stands at the five names, against FILES
# (connector_files' answer) and RECORD, the text of the stack record's
# `connectors`, empty at a first install. Sets CONNECTOR_LAY, the paths this run
# lays, CONNECTOR_KEPT, those that already are what it would lay, and
# CONNECTOR_ADOPTED, those of them that no record of ours names yet. Answers 1
# where a file is another's, with CONNECTOR_WHY saying which and what to do.
# **The two programs go together**: one alone, laid by no install of ours, is
# refused even where it is the right one, since it is half of another's.
# **The two folders are judged first**, each by every name on the way to it
# (connector_way) and at the nearest thing that stands, which must be a folder:
# held closed by root, by the caller's `held_closed`, and written by no group
# or other, since another principal that can write there could swap a program
# that a unit starts, or claim its name.
connector_judge() {
  local want path have said ours mode at bad what="it is not the same"
  local -a strange=() alone=()
  CONNECTOR_LAY=() CONNECTOR_KEPT=() CONNECTOR_ADOPTED=() CONNECTOR_WHY=""
  for path in "$CONNECTOR_BIN" "$ADMIN_UNIT_DIR"; do
    at=$path
    while [ ! -e "$at" ] && [ ! -L "$at" ]; do at=$(dirname -- "$at"); done
    bad=$(connector_way "$path" && held_closed "$at") || { CONNECTOR_WHY="the connectors go in $path, and $bad is not held closed by root. Nothing was changed"; return 1; }
    [ -d "$at" ] || { CONNECTOR_WHY="the connectors go in $path, and $at is no folder. Nothing was changed"; return 1; }
    mode=$(stat -L -c '%a' -- "$at" 2>/dev/null) || mode=777
    if (( 8#$mode & 8#022 )); then
      CONNECTOR_WHY="the connectors go in $path, and another principal can make names in $at. Nothing was changed"
      return 1
    fi
  done
  while read -r want path; do
    if [ ! -e "$path" ] && [ ! -L "$path" ]; then
      CONNECTOR_LAY+=("$path")
      continue
    fi
    have="" ours=0
    if [ -f "$path" ] && [ ! -L "$path" ]; then
      have=$(sha256sum <"$path" 2>/dev/null) || have=""
      have=${have%% *}
    fi
    [ -z "$have" ] || ! grep -qxF -- "$have $path" <<<"$2" || ours=1
    # The mode is the one it is laid with: an account that may not read or run
    # it could not start it.
    if [ "${path%/*}" = "$CONNECTOR_BIN" ]; then mode=755; else mode=644; fi
    said=$(stat -c '%u %a' -- "$path" 2>/dev/null) || said=""
    if [ "$have" = "$want" ] && [ "$said" = "0 $mode" ]; then
      CONNECTOR_KEPT+=("$path")
      [ "$ours" = 1 ] || CONNECTOR_ADOPTED+=("$path")
      [ "$ours" = 1 ] || [ "${path%/*}" != "$CONNECTOR_BIN" ] || alone+=("$path")
    elif [ "$ours" = 1 ]; then
      CONNECTOR_LAY+=("$path")
    else
      strange+=("$path")
    fi
  done <<<"$1"
  if [ ${#alone[@]} -eq 1 ] && [ ${#strange[@]} -eq 0 ]; then
    strange=("${alone[@]}") what="the other of the two programs does not stand beside it"
  fi
  [ ${#strange[@]} -gt 0 ] || return 0
  CONNECTOR_WHY="another install laid ${strange[*]}, which this stack brings itself, and $what. Nothing was changed. If this machine has no more use for it, stop its connectors, remove it with: sudo rm -- ${strange[*]}, and run this again"
  return 1
}

# **connector_plan FILES**: one line for each file, after connector_judge, by the
# caller's `plan`.
connector_plan() {
  local want path
  while read -r want path; do
    case " ${CONNECTOR_LAY[*]} " in
      *" $path "*) plan "lay $path (root:root)  ${want:0:12}" ;;
      *) plan "$path stands already and is the same: left as it is" ;;
    esac
  done <<<"$1"
}

# **connectors_adopted_said**: a file that stood already goes into the record with
# the others, so an update replaces it and a take-down removes it, though this
# stack did not lay it. Said when the record is written, one line, never first
# at the take-down.
connectors_adopted_said() {
  [ ${#CONNECTOR_ADOPTED[@]} -eq 0 ] \
    || printf '   these stood already, and are the stack'"'"'s from now on, so a take-down removes them: %s\n' "${CONNECTOR_ADOPTED[*]}"
}

# **connectors_running**: each agent's connector that runs, one name a line.
connectors_running() {
  systemctl list-units --state=active --no-legend --plain \
    'weaver-web-gate-con@*.service' 'weaver-web-admin-con@*.service' 2>/dev/null | awk '{print $1}'
}

# **lay_connectors FROM UNITS PATH...**: lays each PATH, root's, a program 0755
# and a unit 0644. Each is written beside its name and renamed over it, so a
# name never holds half a file and a program that runs keeps its own.
lay_connectors() {
  local from=$1 units=$2 path name next
  shift 2
  for path; do
    name=${path##*/} next=${path%/*}/.${path##*/}.new
    sudo install -d -o root -g root -m 0755 "${path%/*}" || return 1
    if [ "${path%/*}" = "$CONNECTOR_BIN" ]; then
      sudo install -T -o root -g root -m 0755 "$from/$name" "$next" || return 1
    else
      render_connector_unit "$units" "$name" | sudo tee "$next" >/dev/null || return 1
      sudo chmod 0644 "$next" || return 1
    fi
    sudo mv -T -- "$next" "$path" || return 1
  done
}

# **restart_connectors**: every agent's connector that runs is restarted, after
# systemd has read the units again. systemctl takes the pattern itself and names
# only units it holds, so a box where none runs is left as it is. **Each that ran
# must still run after a settle** (admin_settled, deploy/admin-service.sh): a
# program that exits at once is a refused step. **CONNECTORS_RAN keeps the
# names**, for return_connectors.
CONNECTORS_RAN=()
restart_connectors() {
  mapfile -t CONNECTORS_RAN < <(connectors_running)
  sudo systemctl try-restart 'weaver-web-gate-con@*.service' 'weaver-web-admin-con@*.service' || return 1
  [ ${#CONNECTORS_RAN[@]} -eq 0 ] || admin_settled "${CONNECTORS_RAN[@]}"
}

# **return_connectors**: the way back from restart_connectors, once the old files
# stand again. **Each connector that ran before it is started again**, by a
# restart and not a try-restart, which starts nothing that the first restart left
# stopped. One that started since is restarted too, since it runs the program that
# is gone. Any other stays stopped. Each must run after a settle.
return_connectors() {
  local unit
  local -a again=("${CONNECTORS_RAN[@]}")
  while read -r unit; do
    [ -n "$unit" ] || continue
    case " ${again[*]} " in *" $unit "*) ;; *) again+=("$unit") ;; esac
  done < <(connectors_running)
  [ ${#again[@]} -gt 0 ] || return 0
  sudo systemctl restart "${again[@]}" || return 1
  admin_settled "${again[@]}"
}

# **connectors_stand FILES [FOLDER]**: 0 where each file of FILES, or of FILES in
# FOLDER, stands with its digest. Names the first that does not.
connectors_stand() {
  local want path have
  while read -r want path; do
    [ -z "${2:-}" ] || [ "${path%/*}" = "$2" ] || continue
    have=$(sha256sum <"$path" 2>/dev/null) || have=""
    [ "${have%% *}" = "$want" ] || { printf '%s is not the file this run laid\n' "$path" >&2; return 1; }
  done <<<"$1"
}

# **connector_tuple_lines FILES**: the install tuple's two lines, `gate-con` and
# `admin-con`, each `<sha256> <path>`.
connector_tuple_lines() {
  local want path
  while read -r want path; do
    [ "${path%/*}" != "$CONNECTOR_BIN" ] || printf '%s = %s %s\n' "${path##*/}" "$want" "$path"
  done <<<"$1"
}

# **connectors_recorded RECORD**: of the five names alone, each path that the
# text RECORD names and that still has the digest written there.
connectors_recorded() {
  local want path have name known
  known=" "
  for name in $CONNECTOR_PROGRAMS; do known+="$CONNECTOR_BIN/$name "; done
  for name in $CONNECTOR_UNITS; do known+="$ADMIN_UNIT_DIR/$name "; done
  while read -r want path; do
    [ -n "$path" ] && [[ "$known" == *" $path "* ]] && [ -f "$path" ] && [ ! -L "$path" ] || continue
    have=$(sha256sum <"$path" 2>/dev/null) || continue
    [ "${have%% *}" != "$want" ] || printf '%s\n' "$path"
  done <<<"$1"
}
