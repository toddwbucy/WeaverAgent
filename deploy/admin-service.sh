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
# The unit folder, the run folder and the served base come from the
# environment only for the deploy tests' fixture.

ADMIN_UNIT_DIR=${WEAVER_UNIT_DIR:-/etc/systemd/system}
ADMIN_UNITS="weaver-admin.socket weaver-admin.service"
ADMIN_SERVED_BASE=${WEAVER_ADMIN_SERVED_BASE:-/etc/weaver/admin}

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
# (measured with user units on systemd, 2026-11-29). Prints one line a step,
# and answers 1 where systemctl refused one.
enable_admin_service() {
  sudo systemctl daemon-reload || return 1
  if [ $# -gt 0 ]; then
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
  else
    printf '  not enabled or started: weaver-admin and weaver-admincon do not both stand yet, and create-agent.sh enables and starts the units once it has made them\n'
  fi
}
