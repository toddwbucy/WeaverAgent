# setup-prompt.sh: W0, the prompt at a login while the machine is not paired.
# It is sourced by a login shell, as a profile snippet. It prints three lines at a login
# with a terminal, the console's or an SSH login's, and nothing once the walk records the
# machine as paired. The command it names is the one the installed walk's WALK_RUNNER
# setting allows, read as data. Where that cannot be read, it names none: two lines.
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
    local cmd= line
    local f="${WALK_ROOT:-}/opt/weaver-appliance/libexec/weaver-setup/settings"
    if [ -f "$f" ] && [ -r "$f" ]; then
        while IFS= read -r line || [ -n "$line" ]; do
            case $line in
            WALK_RUNNER=root) cmd="weaver-setup" ;;
            WALK_RUNNER=sudo) cmd="sudo weaver-setup" ;;
            WALK_RUNNER=*) cmd= ;;
            esac
        done <"$f"
    fi
    printf '\n%s\n' "This machine is not set up yet."
    [ -z "$cmd" ] || printf '%s\n' "Type $cmd to finish setting it up."
    printf '%s\n\n' "Setup ends by pairing this machine with Weaver Web."
}
__weaver_setup_prompt
unset -f __weaver_setup_prompt
