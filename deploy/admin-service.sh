# shellcheck shell=bash
# **The weaver-admin service's units**, laid by bootstrap-stack.sh and
# update-stack.sh, one definition for both (act one, child 6; the operator
# contract section 8). Sourced, never run. The units' text is the repository's,
# deploy/units/*.in, with the install's bin folder put in.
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
#   reached must read active, else the step is refused, naming the journal.
#   Under Type=exec, start answers 0 once the binary is executed, so a service
#   that exits at once would otherwise read as started while Restart=on-failure
#   loops it into its start limit, and the socket with it.
#
# The unit folder, the run folder, the served base and the settle come from
# the environment only for the deploy tests' fixture.

ADMIN_UNIT_DIR=${WEAVER_UNIT_DIR:-/etc/systemd/system}
ADMIN_UNITS="weaver-admin.socket weaver-admin.service"
ADMIN_SERVED_BASE=${WEAVER_ADMIN_SERVED_BASE:-/etc/weaver/admin}
# Longer than the service's RestartSec=2, so a service that exited at once is
# read in its restart wait or failed, never in its first second.
ADMIN_SETTLE=${WEAVER_ADMIN_SETTLE:-3}

# **systemd manages this box**: its run folder (WEAVER_SYSTEMD_RUN, else
# /run/systemd/system) stands and systemctl resolves.
admin_systemd() {
  [ -d "${WEAVER_SYSTEMD_RUN:-/run/systemd/system}" ] && command -v systemctl >/dev/null
}

# **render_admin_unit REPO BIN_DIR UNIT**: the unit's text, the install's bin
# folder put in, on standard output. Put in by the shell's own replacement,
# the folder quoted, so no character of its path is read as a pattern's.
render_admin_unit() {
  local text
  text=$(<"$1/deploy/units/$3.in") || return 1
  printf '%s\n' "${text//@BIN_DIR@/"$2"}"
}

# **admin_unit_state REPO BIN_DIR UNIT**: NEW, CHANGED or unchanged, the unit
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

# **The two accounts the socket and the service name both stand.**
admin_accounts_stand() {
  getent passwd weaver-admin >/dev/null 2>&1 && getent group weaver-admincon >/dev/null 2>&1
}

# **lay_admin_unit REPO BIN_DIR UNIT**: written beside its name as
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
# each unit started, or restarted where it ran, must read active. Prints one
# line a step, and answers 1 where systemctl refused one or a unit is not
# active.
enable_admin_service() {
  local unit states
  local -a ran=() check=()
  sudo systemctl daemon-reload || return 1
  if [ $# -gt 0 ]; then
    for unit; do
      [ "$(sudo systemctl is-active "$unit")" != active ] || ran+=("$unit")
    done
    sudo systemctl try-restart "$@" || return 1
    printf '  restarted %s where it ran, so it runs what is installed\n' "$*"
  fi
  if admin_accounts_stand; then
    # shellcheck disable=SC2086
    sudo systemctl enable $ADMIN_UNITS || return 1
    printf '  enabled %s\n' "$ADMIN_UNITS"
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
  sleep "$ADMIN_SETTLE"
  states=$(sudo systemctl is-active "${check[@]}") || :
  admin_states_active "$states" "${check[@]}" || return 1
  printf '  %s active after %s seconds\n' "${check[*]}" "$ADMIN_SETTLE"
}
