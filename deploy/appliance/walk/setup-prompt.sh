# setup-prompt.sh: W0, the prompt at a login while the machine is not paired.
# It is sourced by a login shell, as a profile snippet. It prints three lines at a login
# with a terminal, the console's or an SSH login's, and nothing once the walk records the
# machine as paired.
# WALK_ROOT is set by the tests alone; on a machine it is empty.
__weaver_setup_prompt() {
    case $- in *i*) ;; *) return 0 ;; esac
    [ -f "${WALK_ROOT:-}/var/lib/weaver-setup/paired" ] && return 0
    local t
    t=$(tty 2>/dev/null) || return 0
    case $t in
    /dev/tty[0-9]* | /dev/ttyS[0-9]* | /dev/hvc[0-9]* | /dev/ttyAMA[0-9]* | /dev/console | /dev/pts/[0-9]*) ;;
    *) return 0 ;;
    esac
    local cmd=weaver-setup
    [ "$(id -u)" = 0 ] || cmd="sudo weaver-setup"
    printf '\n%s\n%s\n%s\n\n' \
        "This machine is not set up yet." \
        "Type $cmd to finish setting it up." \
        "Setup ends by pairing this machine with Weaver Web."
}
__weaver_setup_prompt
unset -f __weaver_setup_prompt
