"""**The allowances and the lexical tables program_check.py's shell reader
consults**: the builtins and keywords, the image's bin directories, the
programs that run a command the reader does not read, the wrappers, the
LEAVES and OPTIONS a copied script may use, DYNAMIC, the code variables, the
REMEDIES a finding prints, the scripts' own wrapper functions, the reader's
bounds and its regular expressions.

It is no module of its own: program_check.py runs it inside its namespace,
first of the three files. GUARDED stays there, beside check_shell, the one
function that reads it.
"""
import re

BUILTINS = frozenset(
    ". : [ alias bg bind break builtin caller cd command compgen complete compopt continue declare dirs "
    "disown echo enable eval exec exit export false fc fg getopts hash help history jobs kill let local "
    "logout mapfile popd printf pushd pwd read readarray readonly return set shift shopt source suspend "
    "test times trap true type typeset ulimit umask unalias unset wait".split())
KEYWORDS = frozenset("if then else elif fi case esac for select while until do done in function time "
                     "{ } ! [[ ]] coproc".split())
# The image's root PATH: a program by an absolute path here is read by its name.
BIN_DIRS = frozenset(("/usr/bin", "/bin", "/usr/sbin", "/sbin", "/usr/local/bin", "/usr/local/sbin"))

# **Programs that run a command this reader does not read**: a call to one is
# named, so a program behind it cannot pass unread. None of the copied scripts
# calls one. The interpreters run code of their own.
UNREAD_RUNNERS = frozenset(
    "unshare setpriv chroot nsenter su sg newgrp watch systemd-run systemd-inhibit chrt taskset prlimit "
    "numactl doas pkexec runcon capsh bwrap firejail strace ltrace valgrind gdb script ssh cgexec "
    "start-stop-daemon dbus-run-session xvfb-run parallel fakeroot faketime unbuffer busybox toybox perf "
    "perl ruby node lua tclsh expect php".split()
    # and the wrappers no copied script names as a command, so OPTIONS holds
    # no shape of them and this reader reads none (account-drop.sh runs setsid,
    # runuser and timeout as words of `set --`, through its own wrapper
    # as_account, whose OWN_WRAPPERS entry states it)
    + "bash dash runuser timeout setsid nohup nice stdbuf ionice flock time".split())

# **The wrappers wrapped() reads**: the command each runs is read in its
# place, and each takes its options by OPTIONS.
WRAPPERS = frozenset("sh sudo env xargs find tar".split())

# **The programs on the list this reader knows run nothing they are handed**,
# by their reason. A call to a program on the list that stands neither here,
# nor in WRAPPERS, is refused, so a wrapper this reader has not met cannot
# pass the command behind it. Where a program can run one through an option
# or a mode, it takes its options by OPTIONS, which holds no such option, and
# wrapped() refuses the mode.
LEAVES = {
    "reads or writes files and text": "basename cat chattr chmod chown cp cut date dirname du getfacl grep lsattr "
                                      "ls mkdir mkfifo mktemp mv numfmt readlink realpath rm rmdir setfacl sha256sum stat "
                                      "tail tee touch tr wc zstd",
    "reads or sets accounts and groups": "getent groupadd groupdel id logname useradd userdel usermod",
    "reads or sets the system's state by name": "findmnt ldconfig nvidia-smi pgrep repquota setquota systemctl "
                                                "uname",
    "the program a shell builtin stands for, where a wrapper runs it": "echo false kill printf pwd test [ true",
    "loads its argument with the dynamic loader in trace mode": "ldd",
    "prints a name as systemd escapes it": "systemd-escape",
    "waits the seconds it is given, and runs nothing": "sleep",
    "runs a program only by --compress-program, which OPTIONS does not hold": "sort",
    "runs a program only by --strip-program, which OPTIONS does not hold": "install",
    "opens an editor unless it checks (-c), and wrapped() refuses it without": "visudo",
    "runs hooks only when it changes packages, and wrapped() refuses it without -Q first": "pacman",
    "starts a program only by system() or a pipe, which wrapped() refuses in its program, or by a program "
    "file or text an option OPTIONS does not hold hands it": "awk",
    "starts a program only by its e command or s///e, and wrapped() passes s, p, d and q alone": "sed",
    "runs Python, which the Python scan reads for every way it starts a program": "python3",
}
LEAF_NAMES = frozenset(n for names in LEAVES.values() for n in names.split())

# **The option spellings the copied scripts use**, as (program, spelling):
# (reading, the script and line it was read at). A program wrapped() reads,
# and the builtins command and exec, pass an option only by its row, and any
# other spelling or option is refused, so this reader never reads a tool's
# whole grammar, only the shapes the scripts hold. A row no line of its
# script uses is named, as a DYNAMIC entry is, so an edit that moves a line
# names nothing. The readings: a flag stands alone. An argument takes
# the next word, which runs nothing. code takes the next word as a code
# string (tar -I). code flag makes the first word past the options a code
# string (sh -c). lookup makes the words past the options names it looks up
# (command -v). command runs the words to the next ; or + (find -exec).
# leading stands before find's starting points.
OPTIONS = {
    ("command", "-v"): ("lookup", "create-agent.sh:260"),
    ("sudo", "-v"): ("flag", "create-agent.sh:742"),
    ("sudo", "--version"): ("flag", "create-agent.sh:1048"),
    ("sudo", "-n"): ("flag", "create-agent.sh:1443"),
    ("sudo", "-l"): ("flag", "create-agent.sh:1443"),
    ("sudo", "-U"): ("argument", "create-agent.sh:1443"),
    ("sudo", "-u"): ("argument", "decommission.sh:1018"),
    ("sudo", "-H"): ("flag", "decommission.sh:1018"),
    ("sh", "-c"): ("code flag", "create-agent.sh:771"),
    ("env", "-u"): ("argument", "verify-load.sh:289"),
    ("awk", "-F:"): ("flag", "create-agent.sh:878"),
    ("awk", "-v"): ("argument", "create-agent.sh:878"),
    ("find", "-P"): ("leading", "create-agent.sh:1255"),
    ("find", "-maxdepth"): ("argument", "decommission.sh:215"),
    ("find", "-mindepth"): ("argument", "decommission.sh:420"),
    ("find", "-type"): ("argument", "create-agent.sh:1255"),
    ("find", "-name"): ("argument", "decommission.sh:215"),
    ("find", "-o"): ("flag", "create-agent.sh:1255"),
    ("find", "("): ("flag", "create-agent.sh:1255"),
    ("find", ")"): ("flag", "create-agent.sh:1255"),
    ("find", "-print0"): ("flag", "decommission.sh:420"),
    ("find", "-printf"): ("argument", "decommission.sh:927"),
    ("find", "-exec"): ("command", "create-agent.sh:1255"),
    ("find", "-size"): ("argument", "decommission.sh:1144"),
    ("find", "-not"): ("flag", "decommission.sh:1148"),
    ("find", "-path"): ("argument", "decommission.sh:1148"),
    ("sort", "-z"): ("flag", "decommission.sh:483"),
    ("sort", "-u"): ("flag", "decommission.sh:517"),
    ("tar", "--numeric-owner"): ("flag", "decommission.sh:1068"),
    ("tar", "--acls"): ("flag", "decommission.sh:1068"),
    ("tar", "--xattrs"): ("flag", "decommission.sh:1068"),
    ("tar", "-I"): ("code", "decommission.sh:1068"),
    ("tar", "-cf"): ("argument", "decommission.sh:1068"),
    ("tar", "-tf"): ("argument", "decommission.sh:1220"),
    ("tar", "--no-wildcards"): ("flag", "decommission.sh:1125"),
    ("install", "-d"): ("flag", "create-agent.sh:1162"),
    ("install", "-o"): ("argument", "create-agent.sh:1162"),
    ("install", "-g"): ("argument", "create-agent.sh:1162"),
    ("install", "-m"): ("argument", "create-agent.sh:1162"),
    ("install", "-T"): ("flag", "loop-grant.sh:191"),
    ("install", "--"): ("flag", "selinux.sh:58"),
    ("visudo", "-cqf"): ("argument", "create-agent.sh:1072"),
    ("sed", "-n"): ("flag", "create-agent.sh:1443"),
}

# **The programs whose options stand anywhere**, as GNU getopt permutes
# them, and the rest take theirs before their first operand. tar's first
# word is its options whatever its dash, and find's expression is all rows.
ANYWHERE = frozenset("tar sed sort install visudo pacman".split())

# **The leaves whose options or modes can run a program**: each takes its
# options by OPTIONS, as a wrapper does. Every other leaf runs nothing
# whatever its options, so its options are not read.
FENCED = frozenset("awk sed sort install visudo pacman".split())

# **Command words this reader cannot name**, each with what it runs: (script,
# the word as written). Any other such word is refused, and an entry no line
# of its script uses is named.
DYNAMIC = {
    ("create-agent.sh", '"$ADMIN_BINARY"'): "weaver-admin, the stack's own binary, which the image does not carry",
    ("decommission.sh", '"$ADMIN_BIN"'): "weaver-admin, the stack's own binary, which the image does not carry",
    ("verify-load.sh", '"$ADMIN"'): "weaver-admin, the stack's own binary, which the image does not carry",
    ("admin-service.sh", '"$ADMIN_PROGRAM"'): "weaver-admin, the stack's own binary, which the image does not "
                                              "carry, named by loaded_agents' caller",
    ("decommission.sh", '"$NVCC"'): "nvcc as `command -v nvcc` found it, run only when found (GUARDED)",
    ("create-agent.sh", '"$SETFACL"'): "setfacl as `command -v setfacl` found it at the plan, an absolute "
                                       "path, run through sudo by that path",
    ("install-carry.sh", '"$LOOP_PYTHON"'): "the loop runner's interpreter, WEAVER_LOOP_PYTHON (by default "
                                            "/usr/bin/python3), which loop_grant runs as the operator for its "
                                            "version alone and reads with ldd",
    ("account-drop.sh", "$fd"): "eval's `exec $fd>&-` closes a descriptor the case above it admits as a number, "
                                "and runs nothing",
}

# **The variables bash runs as code** (a prompt, or a file a new bash
# sources, or a function a new bash defines), refused wherever the script
# names one, since this reader does not read their values as code.
CODE_VARIABLES = r"(?<![A-Za-z0-9_])(?:PS[0-4]|PROMPT_COMMAND|BASH_ENV|ENV|BASH_FUNC_\w*)(?![A-Za-z0-9_])"

# **What the author does about each refusal**, by a pattern its reason starts
# with, printed after it. The first match wins.
REMEDIES = (
    ("this reader does not follow a backtick", "write it as $( )"),
    ("this reader does not follow coproc", "run it without coproc"),
    (r"this reader does not follow a heredoc inside \$\( \)", "end the $( ) after the heredoc's body"),
    ("this reader does not follow an unclosed", "close it"),
    ("this reader does not follow a heredoc", "close the heredoc on a line of its own"),
    ("this reader does not follow code nested", "flatten the nesting"),
    ("this reader does not follow an array inside an array", "write the array's elements as words"),
    ("this reader does not follow an array element that starts with", "write the array's elements as words, as "
                                                                       "bash requires"),
    ("this reader does not follow what ", "run the command without it, or read it in wrapped() with its "
                                          "spellings in OPTIONS"),
    (r"this reader does not follow .*, a spelling OPTIONS does not hold", "add this spelling to OPTIONS with its "
                                                                          "reading, or rewrite to one OPTIONS holds"),
    (r"this reader does not follow .* with its argument missing", "give the option its argument, as the copied "
                                                                  "scripts do"),
    (r"this reader does not follow \w+, which changes what a name runs", "remove it, so each name runs as bash's "
                                                                          "defaults run it"),
    ("this reader does not follow a variable bash runs as code", "remove it, or run the code as a command"),
    ("this reader does not follow visudo ", "check the file with visudo -c"),
    ("this reader does not follow pacman ", "query with pacman -Q first, and change packages outside the copied "
                                            "scripts"),
    ("this reader does not follow awk ", "write the awk program as one literal word, without system() or a "
                                         "pipe"),
    ("this reader does not follow sed ", "write the sed script as s, p, d and q commands, in one literal word"),
    ("this reader does not follow sh reading", "hand the shell its code with -c, or with its own heredoc"),
    (r'this reader does not follow "\$\{', "write the array as one NAME=( ), a statement of its own at the top of its "
                                         "scope before the run, and at most MAX_APPENDS NAME+=( ) outside loops, with "
                                         "no other write to the name, and run it in the shell that assigned it"),
    ("this reader does not follow", "give its code string a word of its own, or rewrite the line in a form the "
                                    "copied scripts already use"),
    ("this reader does not know whether", "add it to LEAVES with the reason it runs nothing it is handed, or read "
                                          "it in wrapped() with its spellings in OPTIONS"),
    ("this reader cannot name the program", "name the program, or add (script, word) to DYNAMIC with what it runs"),
    ("a function that runs its arguments", "add it to OWN_WRAPPERS with what comes before its command"),
    ("DYNAMIC allows", "remove the entry"),
    ("OPTIONS holds", "cite a line that uses the spelling, or remove the row"),
    ("GUARDED allows", "remove the entry"),
    (r"(?:called|looked up) here, and not a program", "carry the program in the image's list, or stand the call "
                                                      "inside a guard in GUARDED"),
    ("starts a program, which this checker", "start the program from a copied shell script, where this checker "
                                             "reads it"),
    ("the checker's bound was reached", "rewrite the shape this file's latest edit added in a form the copied "
                                        "scripts already use, and report the reader's defect"),
    ("this reader failed", "rewrite the line in a form the copied scripts already use, and report the reader's "
                           "defect"),
)


def remedy(why):
    return next((r.replace("MAX_APPENDS", str(MAX_APPENDS)) for start, r in REMEDIES if re.match(start, why)),
                None)


# **The scripts' own wrapper functions**, each a function that runs its own
# arguments as a command, with what comes before that command:
# "-x" an optional flag, "-x ARG" an optional flag and its argument, "ARG" one
# positional, and "NAME=" any number of assignments.
OWN_WRAPPERS = {
    "root": ("-n",),
    "as_op": (),
    "read_as_owner": (),
    "as_account": ("--stdin ARG", "ARG", "NAME="),
    "admin_root": (),
    "loop_grant": (),
}

# An array run as a command is read in each subset of its appends, so the
# appends it may carry are few.
MAX_APPENDS = 6
# Code inside code ($( ), a code string, a heredoc a shell reads) past this
# depth is refused, never explored.
MAX_DEPTH = 32

ASSIGNMENT = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*(\[[^]]*\])?\+?=")
NAME = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
CASE_ENDS = frozenset((";;", ";&", ";;&"))
REDIRECT = re.compile(r"(\d+|\{[A-Za-z_][A-Za-z0-9_]*\})?(<<<|<<-|<<|<>|<&|>>|>&|>\||<|>)")
# A parameter a function was handed: $1 to $9, $@, $*, and their ${ } forms.
POSITIONAL = re.compile(r"\$(?:[1-9@*]|\{[!#]?(?:[1-9]|@|\*)[^}]*\})")
