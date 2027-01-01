# The setup walk

The walk is the interactive shell script that the person types once, at the first login,
at the VM's console, to finish setting the machine up. The appliance ships with SSH off,
so the console comes first (the operator's ruling of 2026-11-27). An operator who turns
SSH on can run it there too, and nothing refuses that. It runs from the
login prompt to the agent standing made: the first part (W0 to W5, and W9), the second
part (W6 and W7, then the model step, which says the model moves at Weaver Web's button
"Build it"), and the agent's step, which makes the agent once the model stands. The agent's
state and its loop come from Weaver Web's pages and are not here (the operator's ruling
of 2026-12-22).

## Target

These scripts run on one machine and its making, and nothing else: **the WeaverTools
appliance made from Fedora 45, and its making on our build VM** (the operator's ruling
of 2026-12-18). We deploy with Fedora, and use Fedora's tools and command lines, so that
is the only machine they cover. On it, `/root` and `/home` are real folders, and the
config `adopt` writes is ours. A machine that is not that is refused with a one-line
check, never handled: a `/root` or `/home` that is a link, for example. Each script that
runs as root says so at its head. Its disks are the operator's, attached in their
hypervisor, and attaching, detaching or changing one while setup runs is the operator's
act, which the walk's text asks them not to take.

## Files

| File | What it is |
|---|---|
| `walk/weaver-setup` | The walk: W1 the start, W9 the second run, W3 this machine, W2 the network, W4 the disks, W5 where each disk is mounted, W6 the survey, W7 the pairing, the model step and the agent's step. `weaver-setup --check` makes W3's readings and changes nothing |
| `walk/setup-prompt.sh` | W0: a profile snippet that prints the prompt at a login with a terminal, at the console or over SSH, while the machine is not paired. It names the command that the installed walk's `WALK_RUNNER` allows, and none where it cannot read it |
| `walk/address-issue` | NetworkManager's dispatcher script, installed as `/etc/NetworkManager/dispatcher.d/50-weaver-address`: the console's lines above its login prompt, each card that is up with its addresses, or that `sudo weaver-setup` sets them (the appliance's part I8) |
| `walk/read-disks.py` | lsblk's JSON read into one line per disk (Python, because it parses JSON) |
| `walk/read-net.py` | `ip -j addr show` and `ip -j route show default` read into one line per card, per address and for the default. Two more modes read `getent ahostsv4` and `ahostsv6` and `ip -j route get` for the check before the pairing's call |
| `walk/read-lines.py` | What a box command printed, read as `nobody` into checked values, so root parses nothing the network sent. Each grammar cites WeaverWeb's file and line. Two more modes check the files setup calls against the MANIFEST (W3) and compare the survey file with a new report (W9), and two read the agent's step: `setup describe`'s answer and `weaver-admin validate`'s. Any error it meets is `fault`, with one line naming it in the step's log, never a traceback on the console. NaN, Infinity and -Infinity are refused as no JSON numbers. |
| `walk/settings` | The two settings not yet ruled, both empty, so the walk refuses to start as shipped |
| `tests/test-walk.sh` | Every step and refusal against stand-ins, behind the tripwire. It writes the transcripts, and compares them with `transcripts/`. |
| `tests/perturb-walk.sh` | Each property removed in a scratch copy must make its test fail |
| `transcripts/` | The walk's whole console text from one test run: `clean-pass.txt`, and one file per refusal or stop |
| `make/check-parts` | Reads a machine being made against the appliance's list of parts, one line a part, and changes nothing. The connectors' two programs and three units are read against the stack's own record of what its install laid, `/etc/weaver/stack/connectors` |
| `make/seal` | Writes the stamp and the MANIFEST, as root, after every other part |
| `make/finish` | The last step: removes the random seed, the temporary files and the logs, and powers off |
| `make/finish-copy` | Finishes a copy of the build target with no console: every step that can refuse while the way in stands, then the cut, then `seal` and `finish`, as a job that goes on after the session ends |
| `tests/test-make.sh` | Both against scratch roots and stand-ins, behind the tripwire |
| `tests/perturb-make.sh` | Each of their checks and refusals removed in a scratch copy must make its test fail |
| `tests/fixtures/weaver-survey` | The survey's version 2, copied from WeaverTools' draft pull request 57 at `1415dea0` (`experiments/vm-per-agent/template-clone/code/guest/ready/weaver-survey`, sha256 `41e9d609...`), so a test runs its own `image` reader. Its `image` is the same as version 1's |

## The settings

The walk does not start while either setting is empty. Exit status 2 means the settings
are not complete.
- `WALK_RUNNER`: `root` (root types `weaver-setup`) or `sudo` (an account types
  `sudo weaver-setup`). At the VM's console, or over SSH where the operator turned it on. A run with no terminal
  is refused: "Setup asks questions, so it needs a terminal."
  - **Every answer.** Spaces, tabs and carriage returns before and after an answer are
    taken off, so "192.0.2.10/24 " is the address meant. Every answer setup reads is plain
    ASCII, so any other character outside printable ASCII is named and the question asked
    again: "That answer holds an escape (ESC), as an arrow key types." (or "a tab", "a
    carriage return", "a delete (DEL)", "the control character ^A", "a character that is
    not plain ASCII, such as one a paste brings"), then "Type it again. Backspace corrects
    a mistake here, and the arrow keys do not." Such a character is never printed back, so
    an arrow key's escape never moves the console's cursor over the lines above (the walk at
    the console, 2026-11-28).
  - **The console's kernel messages.** At the console, after the lock, the walk sets the
    console's log level (`/proc/sys/kernel/printk`, its first field) to 1, so a kernel line
    such as "EXT4-fs (sdb): mounted filesystem" does not print among its questions, and
    sets the level it read back when it ends, at any exit and at a hangup, an interrupt or
    a termination. `start.log` records both. Every message still reaches the kernel's log
    and the journal. Over SSH the level is not touched, since an SSH login's terminal
    receives no kernel message. A level that cannot be read or set is left as it is. A walk
    killed outright leaves the level at 1 until the next start.
- `SECOND_RUN`: `stop` (a paired machine is said to be paired, and the walk stops) or `ask`
  (it checks the network and the card again, reads the two planes' addresses from the
  cards, compares the machine with `/etc/weaver/survey.json` and names what differs, and
  leaves the disks and the file alone). Where no survey file stands it says so and writes
  none. Sending a survey again after the pairing is a later act.
  - **The planes are read from the cards,** since the survey takes both from the walk's
    record and prints them back. A recorded address gone from its card, on a card that is
    down or gone, or with another prefix length, is named in one sentence and counted as
    a difference in that plane's address. Where the survey then cannot run with the
    recorded addresses, the walk says the rest was not compared.
  - **What a real run can name:** the survey's version, the image, the kernel, the
    machine, the CPU, the memory, the driver, the CUDA runtime, the cards, and for each
    drive whether it is mounted, its label, its filesystem, its size and its quotas, then
    each plane's address from the cards, and a member this setup does not name. A drive's
    place, the planes from the report and whether they are separate are not compared,
    since the survey prints back what the record gave it. A drive's free space is not
    compared, since it changes on any machine in use (the word of 2026-11-26).

**The list of cards.** `/etc/weaver-setup/card-capabilities` is written when the appliance
is made, from the list the engine was built with: one compute capability per line, with
`#` comments allowed. The walk judges each card against it. Without the file, with no line
in it, or with a line that is not a compute capability, the walk does not start, as with
an empty setting (exit status 2).

## What the start checks, before any disk is touched

**The network** is no longer a start check. The cards ship unassigned (the appliance's list of parts,
I10), and the network step (W2) gives them their addresses before the disks.

The walk does not start without these, as with an empty setting (exit status 2). Their
names and folders are the ones the Arch template's ready layer lays
(`weaver-appliance-build-Spec` section 2), since the Fedora appliance has no layout of
its own yet. The appliance's list of parts gives each part's source.

**Read by the walk's own readers, each run once as the account it runs under later:**
- **`read-lines.py`**, at the start, as `nobody`, must read one known line back as its
  checked value. So every folder on its way must be open to `nobody` and the file readable.
- **The survey no longer runs at the start.** Version 2 takes the two places and the two
  planes as arguments, so it runs once, at W6. The stamp and the MANIFEST it reads are
  checked at W3, before any disk is touched.

**Judged by a copy of the rule, since no reader can be run without a change:**
- **The programs the walk calls**, by `command -v`. Two are left to W3, which has its own
  sentences for them: `nvidia-smi` (without it, "The NVIDIA driver does not answer.") and
  `mokutil` (it only chooses between W3's two sentences for a driver not loaded).
  `realpath` and `dirname` find the walk's own folder before any check runs, so no check
  can speak for them.
- **The accounts** `weaver-gatecon`, `weaver-admincon`, `weaver-pair`, `weaver-admin` and
  `nobody`. The first four must have the box's shape (WeaverAgent's `deploy/HowToDeployANewAgent.md`:55-57):
  a uid above 0 and below `UID_MIN`, a nologin shell, and a primary group of their own with
  no member. The connectors' real readers, `request` and `create-agent.sh`, each change the
  machine. Other groups are not judged, because agents' groups join these accounts at the
  laying.
- **`/opt/weaver-web/bin/gate-con` and `admin-con`, and the survey**, executable.
- **admin-con's unit**, `/etc/systemd/system/weaver-web-admin-con@.service`, a regular file.
- **The weaver-admin service's units**, `/etc/systemd/system/weaver-admin.socket` and
  `weaver-admin.service`, regular files. The walk enables and starts them after the pairing
  (W7). admin-con, this repository's own, asks the service on `/run/weaver-admin.sock`,
  and holds no sudo rule.
- **What the start still reads of gate-con:** its account, its program and its folder
  `pairing/gate`. The walk no longer calls gate-con (W7, below): its request, move and
  adopt wait for the loop's install, which runs them on the same appliance. The start
  keeps checking them so an appliance file that lacks them is refused at the first
  login, not at the loop's install.
- **`/etc/weaver`**, root's 0755 and not a link: it holds the survey file and the stack's
  list.
- **The pairing's folders**, with owner and mode: `/etc/weaver-web`, `pairing` and
  `connectors` root's 0755, `pairing/gate` `weaver-gatecon`'s 0700, `pairing/admin`
  root's 0700, and `pairing/exchange` `weaver-pair`'s 0755. The four that a
  config moves through must be on the filesystem of `/etc/weaver-web`.
- **The agent's programs**: `/etc/weaver/stack` stands, not a link, and holds the four
  program keys `create-agent.sh` requires (`worker-binary`, `spu-binary`, `gate-binary`,
  `coordination-root`), each `*-binary` naming an executable file, and `prefix`, under
  which `deploy/create-agent.sh` is executable and the four files it sources
  (`retired-python.sh`, `admin-service.sh`, `selinux.sh`, `account-drop.sh`) stand. The agent's step
  runs it from there. `create-agent.sh` requires `agent-directory` too, which this check
  does not read and the agent's step writes, with `models-root` (below). The install fills that folder
  beside its place and renames it in last, so it stands whole or not at all
  (WeaverAgent's `deploy/install-carry.sh`, its stack record, and
  `deploy/create-agent.sh`, its `REQUIRED_KEYS`).

## W3: this machine

One screen, read once, before any disk is touched: the operator's first step of
2026-11-25, "the NICs, the drives and their sizes, and that our binaries are present and
as expected".
- **Setup's files and the programs it calls, against the MANIFEST.** The walk's own four
  files, every program it calls (by `command -v`), `bash`, `nvidia-smi` and `mokutil`
  where found, gate-con, admin-con, the survey, the stamp, the list of cards, the stack's
  record of its libraries' folder (`/etc/weaver/stack/library-path`), the three programs
  `/etc/weaver/stack` names, and `weaver-admin` and `weaver-state` beside the worker,
  where admin finds the last.
  `read-lines.py manifest`, as `nobody`, reads each where the machine resolves it, hashes
  it, and looks it up in `/etc/weaver-appliance/MANIFEST`.
  - **Every named file is compared before any runs.** Then, only where `ldd` and `bash`
    are as made, it runs that `ldd`, by the path the walk checked, never one found on
    `nobody`'s PATH, on each program that is as made, and checks each library it lists
    the same way. `ldd` runs the loader, which maps a matched program's libraries before
    their rows are compared. The loader is checked only as `ldd` lists it.
  - **The agent's libraries are found through the stack's record.** The stack keeps its
    libraries in its own folder, with no entry in the loader's cache, and records the
    folder in `/etc/weaver/stack/library-path`. The first real walk, on 2026-11-27,
    refused a machine that was as made, since `ldd` found none of the six libraries in
    that folder. For the stack's six programs, `ldd` is now given that folder as
    `LD_LIBRARY_PATH` and nothing else of the caller's environment but `LC_ALL=C`.
    gate-con, admin-con, the survey and the walk's own programs are given no folder. The
    folder is read by `nobody` from the record as made: `ldd` runs only where `ldd`,
    `bash` and the record are each as made. A library found in neither that folder nor
    the loader's own places stays "(a library a program needs, not found)". A record that
    is missing, empty, not one folder by its full path, or more than one line is refused
    before any `ldd`: "This appliance's record of where the agent's libraries are,
    /etc/weaver/stack/library-path, is missing." (or "is empty", or "does not name one
    folder by its full path") / "Make this machine again from the appliance file." (exit
    2). A record that differs from the MANIFEST is named as any file is. Measured with
    glibc 2.44's `ldd` on a Fedora 45 machine, as `env -i LC_ALL=C
    LD_LIBRARY_PATH=<folder> ldd`: it needs no PATH.
  - **A link in that folder is followed to its file.** Each name a program asks for there
    is a link to a versioned file beside it (read on the build target on 2026-11-27, for
    example `libllama.so.0` to `libllama.so.0.0.8783`). The reader follows the link and
    compares the file it names. A link whose file is outside the folder is refused by
    the link's name, "(a link in the agent's libraries' folder to a file outside it)",
    and the file it lands on is not compared.
  - **What the build target showed, read on 2026-11-27 as `nobody`:** the
    record is one line and root's, the folder has no loader entry, and of the stack's six
    programs only `weaver-spu` needs the folder: six libraries not found bare, none with
    the folder given. The walk's own reader on the appliance, with the real `ldd` and the
    real folder, is unmeasured. A walk on the next sealed copy measures it.
  - **A program `ldd` cannot list is refused, never taken for a script.** `ldd` exits 1
    on both. A file that is no dynamic program prints "not a dynamic executable" alone on
    standard error. Measured on the build machine, glibc 2.44: a library of 200 bytes
    that are no ELF file printed "PROGRAM: error while loading shared libraries: LIBRARY:
    invalid ELF header" on standard output, and a library cut short printed nothing. Both
    are named "(a program whose libraries do not load)", and `ldd`'s words go to
    `files.log`. So is a program for which `ldd` prints a row of no shape it is known to
    print: a library by its path, which may hold a space, one not found, the loader by its
    path, `linux-vdso.so.1`, and "statically linked".
  - **What is refused, by name:** a file that differs, one the MANIFEST does not list, one
    missing or not readable, a library not found, a program whose libraries do not load,
    and a link in the agent's libraries' folder to a file outside it. Ten at most are on the screen and every one in `files.log`: "These files are not
    as this appliance was made:" / "Make this machine again from the appliance file." (exit
    2).
  - **The MANIFEST itself:** without one, "This setup is not complete. It lacks: ..." One
    that stands and cannot be read whole, past its bound, not UTF-8, with a row outside
    its form, a path named in two rows, or no links' marker, is damaged: "This appliance's
    record of its files, /etc/weaver-appliance/MANIFEST, is damaged, so setup cannot check
    them." (exit 2).
  - **The scope** is these files and their libraries, not the whole MANIFEST, since a file
    under `/etc` may change by design. `settings` is left out for that reason. The list of
    cards is written when the appliance is made (the making's step 10, checked by
    `make/check-parts` G3), and nothing writes it after, so it is checked.
- **Its time,** measured on the build machine on 2026-11-26 over the carry build's programs,
  the walk's files and programs, and every library they link (93 files, 911 MiB), against a
  MANIFEST of 48,177 lines: 0.72 to 0.84 s warm. A cold read is unmeasured. A made appliance
  measures it again, as `nobody`, after a boot.
- **The cards with their addresses** (`read-net.py`) and **the disks with their sizes**
  (`read-disks.py`). The lists read here serve W2 and W4, which show them again for the
  operator's choice. A machine with no address is not refused: W2 gives the cards theirs.
- **The card and its driver**, with W3's sentences as before.

## W2: the network

After W3 and before the disks, the walk goes through the cards one by one and gives each
address a plane: the **management plane**, where Weaver Web manages the machine, or the
**data plane**, where the agent reaches the world outside. It sets the addresses itself,
through NetworkManager (the operator's rulings of 2026-11-27). **Two cards on two networks
is the default.** Both planes on one card, or on one network, go on only on the
operator's word. nmtui stays on the appliance for what the step does not cover, and the
walk says so once.

- **What is shown for each card:** its name, its hardware address, whether its link is up,
  and the addresses of global scope it holds, as `  enp1s0  52:54:00:aa:01:01  link up
  holds 192.0.2.10/24`. Link-local addresses, and IPv6 addresses flagged temporary,
  deprecated, tentative or dadfailed, are left out.
- **A card that holds an address:** "Is this address correct for enp1s0? Type yes, no to
  give enp1s0 another, or unused to leave it serving neither plane:". `yes` asks its
  plane. `no` goes to the assignment loop. `unused` leaves the card as it is, and the walk
  says so.
- **A card that holds none:** "enp1s0 has no address." and the assignment loop.
- **The assignment loop:** "How does enp1s0 get its address? Type dhcp to take one from
  the network, an address with its prefix such as 192.0.2.10/24, or unused to leave
  enp1s0 as it is:". A typed address is then asked its gateway and its name servers, each
  Enter for none. The walk shows what it will write ("Setup writes this for enp1s0,
  through NetworkManager:") and asks "Write this for enp1s0? Type yes to write it, or no
  to choose again:". Enter alone answers neither, and the question is asked again: "Enter
  alone answers nothing here, so nothing is written yet." On yes it writes the connection, brings it up, waits for the address, and shows
  what the card holds: "enp1s0 now holds 192.0.2.10/24." A card that got no address says
  "enp1s0 got no address within 30 seconds." and offers the loop again, as does a setting
  NetworkManager refuses ("NetworkManager did not take the setting for enp1s0, so its
  connections stand as they were.", its reason in `network.log`). After either, `unused`
  says the card keeps the connection setup wrote for it, where it wrote one.
- **What is written:** one NetworkManager connection per card the walk sets, named
  `weaver-<card>`, of type ethernet, bound to the card by name, with
  `connection.autoconnect yes` and `connection.autoconnect-priority 100`. It is added as
  `setup-new-<card>` first, and only then is an older connection of that name deleted and
  the new one renamed to it, so a setting NetworkManager refuses takes nothing away. Other
  connections on the card are left, and
  the priority makes this one win. DHCP is `ipv4.method auto` with `ipv6.method disabled`.
  A typed address sets its own family `manual` with the address, the gateway and the name
  servers given, and the other family `disabled`. It is brought up with
  `nmcli --wait 30 connection up`, bounded by `timeout 40`, and the card is then read up to
  five times, a second apart. The record `cards` names each card the walk set and how,
  `dhcp` or `typed`.
- **Refused, and asked again:** an address that is not an address with its prefix, a
  loopback, link-local, multicast, unspecified or reserved one, a network's own address or
  its broadcast address below /31, a gateway outside the address's network (an IPv6
  link-local gateway passes), one to three name servers of another kind, and a word that is
  not one of those asked.
- **The plane:** "Which plane does enp1s0 serve? Type management, data or both:". Once one
  plane has its card, the next card that holds an address is given the other without a
  question: "The management plane is on enp1s0, so enp2s0 serves the data plane." Once
  both have their card, a card left over is left as it is: "Both planes have their card,
  so setup leaves enp3s0 as it is." A plane takes the card's first IPv4 address, else its
  first address.
- **Both planes on one card:** `both` says what one network costs, then asks "Type shared
  to put both planes on enp1s0, or press Enter to choose its plane again:".
- **A card that is down** serves neither plane, and the walk leaves it as it is and says
  how to connect it.
- **After the cards:** a plane with no card is refused, "No card serves the management
  plane, so Weaver Web cannot reach this machine." (or the data plane's sentence), and a
  run again goes through the cards again. Two cards on one network are asked: "Type
  shared to keep both planes on one network, or press Enter to go through the cards
  again:". The planes are shown, with "The two planes are on separate cards and networks,
  as recommended." where they are.
- **The record holds the addresses confirmed.** The cards are read again after the
  answers, and again before the record is written. Where a plane's card no longer holds
  the address confirmed for it, or is down: "A card chosen for a plane no longer holds
  the address you confirmed, or is down." / "Setup asks about each card again."
- **A second run** shows each card the first run set with "Setup gave enp1s0 its address
  before, as typed then." and asks to confirm it, as for any address that is present. A
  plane's Enter is then the plane recorded before.
- **The walk changes no card it did not ask about.** A machine with no network card is
  refused: "This machine has no network card."
- **Before the survey** each plane's address is read again on its card, and an address
  gone or a card down is refused: "An address chosen for a plane is no longer on its card,
  or the card is down." The disks stay as they are. The route from the management card to
  Weaver Web is checked before the pairing's call, as before.
- **The login's address is no longer read.** The walk asks for each card instead, so it
  reads no `SSH_CONNECTION` and no forebear's environment.
- **Unmeasured:** NetworkManager writing and bringing up a connection on a real card, the
  wait's bounds against a real DHCP server, and `nmcli`'s words for a refusal. The tests'
  `nmcli` stand-in follows nmcli(1) as read, not as run.

The planes are recorded in `planes`. They reach the survey at W6 as its `--management`,
`--data` and `--planes`, each address with its prefix length. The second run shows the
addresses as before, and reads each recorded address on its card again (W9).

## W4 and W5: the disks and their places

State and the models each go on a disk of their own, or in a folder on a disk the
machine already uses (the operator's word of 2026-12-12: the layout is the operator's
choice, and room for the model the only hard floor). Setup's default is a disk for each,
and the walk says so where two disks stand that could hold a use: a disk free to be
laid, or the disk a use took on an earlier walk. A disk in use otherwise, or the
system's own, holds none. Where fewer stand, it says one or both go in folders.

- **A spare disk** is erased and formatted, or kept, as before. A kept state disk must
  hold an agent's folder, so a foreign disk is never adopted unformatted.
- **The system's own disk**, picked for either use, is never erased: the use goes in a
  folder on it, `/srv/weaver-<use>`, at the person's `folder`. For state the walk says
  first that state can fill the disk the machine runs from.
- **The state disk, picked for the models**, holds them in a folder on it,
  `.weaver-models` at its place. The leading dot keeps it out of every agent's name. The
  record names that disk's UUID, so the folder is chosen again where that disk is no
  longer the state disk. A use's disk is told by its UUID alone, never by a device name
  another disk may take after a reboot.
- **State under 10 GiB is a warning**, not a refusal: a disk's size, or the free space
  of the system's own disk for a folder on it. A free space that cannot be read is said
  and asked about the same way. The person types `go on` or goes back.
- **Each place is a mount whatever the shape**, so the survey and Weaver Web read it as
  before. A folder is bind-mounted at its place, from fstab as
  `<folder> <place> none bind,nofail 0 0` under its mark. systemd mounts a bind after
  the mount that holds its source. A place is never either use's folder, inside one or
  holding one.
- **A state disk the walk formats carries project quotas**, which a limit on an agent's
  home folder needs (`--home-quota`), and no other disk does (the operator's approval of
  2026-12-24). The walk formats it with `mkfs.ext4 -O quota,project`, records
  `quota=project` for it, mounts it with `-o prjquota`, and writes its line as
  `UUID=<uuid> <place> auto defaults,nofail,prjquota 0 2`. The models disk's format and
  line are as before. **A kept disk is never altered**: the walk runs no `tune2fs`,
  reads no feature, and mounts a kept state disk by the plain line, `defaults,nofail`,
  whatever it holds, ext4 with the feature and XFS among them, since a filesystem
  without the feature refuses `prjquota`. Where state has no project quotas by the
  walk's record, on a kept disk, in a folder on the system's own disk, or on a disk an
  earlier setup formatted, the walk says so once in a run that sets the disks up or
  finds them set up, and goes on: "State here has no project quotas: setup gives them
  only to a state disk it formats." "Only a limit on an agent's home folder needs them.
  Setup goes on."
- **A walk that ends between a format and the disk's record loses no quota.** The
  format's own record, `formatted`, holds the disk's UUID, its use and, for state,
  `quota=project`, in one write. Where the next run keeps that disk for state, the
  quotas are taken from it, by the UUID and the use together. A disk formatted for the
  models, one kept for the models, a foreign disk, and a format an earlier setup
  recorded with no word of quotas are kept without them.
- **A rerun matches each line exactly**, by the disk's record. On a machine this walk
  set up, the state disk's line with `prjquota` is found as written: nothing is written
  to fstab, formatted or mounted again. On a machine an earlier setup made, the state
  disk's record holds no `quota`, so its plain line is found as that setup wrote it: the
  walk writes nothing, never adds `prjquota` to it, and says the two lines above. To
  give such a machine project quotas, make it again and let setup format a disk for
  state.
- **A models place is one `create-agent.sh` takes**, judged at the question and asked
  again where it is not: "That place cannot hold the disk: create-agent.sh does not take
  it. It says: `<its reason>`." The judgment is the deploy copy's own
  (`models_root_refusal` in `deploy/admin-service.sh`), with the state disk's place as the
  agents' folder: a place is refused that is, lies inside or holds one of the folders
  `check-model` never reads as root (`/root`, `/var/lib/weaver` and `/mnt/weaver/state`
  among them), the admin base or the state disk's place. Where the judgment cannot be
  asked the walk stops: "Setup cannot check a place for the models."
- **A path is root's alone.** A place's path and a folder's are refused where any part
  is a link, an account's, or open to any account's writing, and each part the walk
  makes is root's, 0755, whatever the umask. The walk adds group and other write to its
  umask at its start, so its record is open to no account's writing either.

## `weaver-setup --check`: the readings alone

For a read of the build target before each copy is made, where setup itself
never runs. `weaver-setup --check`, as root, makes every reading setup makes before its
first change, prints what setup would print for them, and stops: the settings, the list of
cards, the start check of the parts, the readers' check as `nobody`, W3 whole (the files
against the MANIFEST, the cards, the disks, the card and its driver) and W2's opening. It
exits 0 where setup would go on, and with setup's own status and words
where setup would refuse.
- **It changes nothing:** no account, disk, mount, address, connection, dial, pairing,
  lock or record in `/var/lib/weaver-setup`. It needs no terminal and takes no lock, so it
  runs where setup would refuse for want of one. A paired machine is read as a first run,
  and the check says so.
- **What it opens for writing:** its standard output and error, and the readings' logs in
  a scratch folder it makes with `mktemp -d` in `$TMPDIR`, else `/tmp`
  (`weaver-setup-check.XXXXXX`): `start.log`, `files.log` and `network.log` as setup would
  write them in its record. It names the folder, prints each log that holds a line, and
  removes the folder at its end, on a refusal too. bash may hold a long here-string in a
  temporary file in `$TMPDIR`, removed at once. The programs it runs write nothing of
  their own that the tests can see: `ldd` as `nobody`, `ip`, `lsblk`, `nvidia-smi`,
  `mokutil`, `systemd-detect-virt` and the readers. Whether `nvidia-smi` or `mokutil`
  writes anywhere on a real machine is unmeasured.
- **On a build target, which is never sealed,** neither `/etc/weaver-appliance/stamp` nor
  the MANIFEST stands. The check says so at its start: "This machine is not sealed: it
  holds neither the appliance's stamp nor its MANIFEST." / "The check compares no file
  with a record, and reads this machine as a build target."
  - **Then it makes every other reading** (`read-lines.py unsealed`, as `nobody`):
    - the library record's form;
    - every file setup names, which must stand and be readable;
    - `ldd` on each, with the record's folder for the agent's programs alone, and a link
      in that folder to a file outside it refused;
    - the cards, the disks, the card and its driver, and W2's opening.
  - **Each file missing, library not found and program whose libraries do not load is
    refused** in setup's words (exit 2).
  - **Where every one is found** it says: "The programs setup calls and the agent's
    programs find every library they need. Their files were not compared."
  - **A stamp with no MANIFEST, or a MANIFEST with no stamp, is a damaged seal.** It is
    refused under `--check` as setup refuses it.
  - **Setup itself, without `--check`,** refuses a machine with no MANIFEST as before.
  - **So on the build target,** every file setup names must stand where setup looks for
    it. One the start check needs (the survey, gate-con and admin-con among them) is named
    there: "This setup is not complete. It lacks:". Any other, such as one of the agent's
    programs, is named at W3 as "(missing, or not readable)".
- Typed by an account, not root: "The check runs as root, as setup does." (exit 1).
- `weaver-setup` with any other word prints its use and exits 2.

## W6: the survey

After the disks the survey runs once, as `nobody`, as WeaverTools' draft pull request 57
has version 2: `weaver-survey --stage pairing --state-at <state place> --models-at <models
place> --management <address>/<prefix length> --data <address>/<prefix length> --planes
separate|shared`. Root writes what it prints to **`/etc/weaver/survey.json`**: into
`.survey.json.XXXXXX` beside it, `chown 0:0`, `chmod 0644`, then renamed over the last
one. A survey that fails, prints nothing or prints more than 64 KiB is refused, and the
file stands as it was. A `.survey.json.XXXXXX` that a dropped session left is removed at
the start of the step, under the walk's lock. The file is a fact about this machine, not about an agent. A walk
that resumes before the pairing writes it again. A paired machine's walk never does.

## W7: the pairing

The walk asks where Weaver Web is first, then this machine's name, then calls: the
operator's step 4, and the first page's own order.
- **One entry:** an address alone, or an address and its port as Weaver Web's page "New
  agent" shows them in its pane "At the appliance", an IPv6 address in brackets (`[2001:db8::5]:7443`). The port is asked only
  where the entry has none. There is no fixed port. The question says that no prefix is
  wanted, in lines of at most 80 columns, and asks "Weaver Web's address:". An entry with
  a prefix is refused by name: "Weaver Web's address takes no prefix: 192.0.2.5/24."
- **The check before any call:** every address the entry stands for must be reached by
  the management plane's card, by `ip -j route get <address> from <management address>`.
  A name is looked up with `getent ahostsv4` or `ahostsv6`, in the management address's
  family, and every address it gives is checked. Refused, and asked again: a name not
  found, an address of the other family, this machine's own address, no route, and a
  route that leaves by another card.
- **The call:** `admin-con pair --console <address:port> --local-address <management
  address> --admin-request ... --answer ... --box <name> --report
  /etc/weaver/survey.json`, as `weaver-pair`. It carries the file itself, never a copy,
  so one digest names the file and what Weaver Web keeps. There is no drives report: at
  WeaverWeb's survey reader head (`4c76a066`, not in its `main`) `--drives-report` is a
  usage error, exit 2, before any dial. gate-con's request is not made.
- **The code's screen:** open "Make an agent", at its first step, "Pair", compare the
  fingerprint there with the four rows of four groups shown and tick its box, pick this
  machine under "Appliances waiting", type the agent's name in "Name the agent" and the
  code in "Code on the console", then press "Pair". The page shows the fingerprint below
  the list and the fields. The screen has it first, since the fingerprint is compared
  before the code (the operator's ruling of 2026-11-25, 72 w).
  `pair.log` keeps it too.
- **Its outcomes:** paired; expired, and `refused` with `code_missed`, each offering a new
  code on a new call; unreachable, asking where Weaver Web is again; unknown, comparing
  admin-con's fingerprint with the agent's Pair page; and each refusal with its sentence.
  The words after `refused` are the nine of WeaverWeb's `src/link/frames.rs`:686-712 at
  that head: `busy`, `box_and_name_live`, `setup_closed`, `request_refused`,
  `frame_refused`, `no_report`, `code_missed`, `report_refused` and `format_refused`. Each
  crosses with no detail, so the walk owns every sentence. `box_and_name_live` asks for
  another name, of the agent or of the machine, and offers no retire: a new agent takes
  a new name (2026-12-31). `setup_closed` says "Weaver Web did not take this pairing." A
  word it does not know takes the last: "Weaver Web refused the pairing." Both go on
  "The page "Make an agent" in Weaver Web says why.", since a pairing begun there is
  told `setup_closed` where an open setup holds the agent's name, and that page shows
  the reason (WeaverWeb's source at its pushed base).
- **The request, before the call** (Weaver Web `main`, `46cfbd5e`): `admin-con request
  --key-file /etc/weaver-web/pairing/admin/admin-con.key --group weaver-admincon`, run as
  root, which makes the key root's, of admin-con's group, 0640. The request goes to the
  exchange.
- **After paired**, in the layout admin-con's trust rule accepts and no other:
  - the agent's folder `connectors/<agent>/`, root's 0755, and in it `admin/`, root's, of
    `weaver-admincon`, 0750;
  - the key moved there by rename, as `admin/admin-con.key`;
  - `admin-con adopt --request --answer --key-file --out`, as `weaver-pair`, which writes
    the config into the exchange and never opens the key;
  - the walk, as root, reads the config by one open that follows no link, into a file of
    its own, and only a regular file with one name, of the exchange's owner, at most 64
    KiB, so a link or a second name weaver-pair makes there is not read. On that copy it
    refuses a config that carries the key inline, or already names
    `local_address`, `admin_socket` or `models_dir`, or names a key file other than the
    one laid. It appends `local_address = "<management address>"`, so the resident link
    leaves by the management plane too, `admin_socket = "/run/weaver-admin.sock"`, and
    `models_dir = "<the models disk's place, as recorded>"`, then lays it as
    `admin/admin-con.toml`, root's, of `weaver-admincon`, 0640, by rename. With no models
    disk's place on record it lays nothing and refuses.
  - **`models_dir` is for the transfer at Weaver Web's Confirm** (the operator's ruling of
    2026-11-29): admin-con's service writes the model there over the live link. An
    admin-con older than the transfer reads the key past: its
    config has no `deny_unknown_fields` (WeaverWeb `src/link/admin_con.rs` and
    `client.rs` at `e63ef31c`, read, not measured on a machine). The stand-in reads the
    config as that loader does: TOML that does not parse, a retired member, a key inline
    or a `local_address` that is no IP literal is refused, and an unknown member is read
    past.
- **The weaver-admin service**, after the config: each of its two units enabled where it
  is not, and started where it is not running, each step's error in `service.log`. A step
  refused stops the walk and names that log. Then `systemctl is-active` reads both, after
  3 seconds where the walk started one (a start answers once the program is executed, so
  a service that exits at once reads started), and anything but both active stops the
  walk, naming each unit's state and `journalctl -u weaver-admin.service`. The walk
  writes no SSH key for
  root, and asks Weaver Web for none (the operator's ruling of 2026-11-25, 72 x).
- **The management link** (the note of 2026-11-28: nothing started admin-con's
  link after the pairing, so Weaver Web showed it never connected). Right after
  `local_address`, the walk enables admin-con's instance for the agent, named by the agent's
  name as written, so it starts at every boot,
  and starts it again, so it reads the config just adopted. Then it looks once a second,
  for up to 30 seconds by the machine's uptime, each look bounded by the time left, for Weaver Web's admission in admin-con's own line in the journal,
  "`<agent> (admin): admitted by <server>, cadence <n>s`"
  (`crates/weaver-connectors/src/link/client.rs`, and a test in `deploy/test_plans.py`
  holds the walk to its words). It reads only the lines of the service's run now standing,
  by its invocation, read again at each look and once more after the lines, so an admission
  counts only where the run did not change, and with `-a`, since admin-con's lines carry
  colour escapes. It then says "The management link to Weaver Web is up: Weaver Web
  admitted it." With no admission it keeps the service's last 40 lines in `link.log`,
  refuses, names `link.log` and the unit's journal, and does not record the machine as
  paired, so the walk started again does this step again. The bound holds admin-con's
  first dial and four more (its backoff, `Backoff::default`, 1 second doubling to 60).
- **On a paired machine's second run**, before either setting's step: the service's units
  and the instance are each enabled where they are not, and started where they are not
  running, each said, then the link is waited for as above. One that runs is left alone,
  and the walk says it is running and shows the last line the service wrote of its link
  in the run now standing, as it was recorded, with its time. admin-con writes one at
  each admission and one at each loss or refusal. Where that line is no admission, the
  link is down, and the walk stops there. Where there is no such line yet, or the journal
  cannot be read, the walk says so and goes on. A link that broke a moment ago and wrote
  no line yet still reads as admitted, and the line's time shows when that was. Then the
  model step is said again, then the agent's step runs (below).

## The model, at Confirm

**Confirm** is Weaver Web's own word for the first part of a build. On the Workbench the
person presses "Build it", which runs it, and no page there shows the word. This file
keeps it for what Weaver Web does, and the walk prints the button's name.

The model moves onto the models disk at Weaver Web's Confirm (the operator's ruling of
2026-11-29). The walk pulls nothing and never stops the link (the ruling of
2026-12-01, which took out W8, the walk's own pull). After the link is admitted, the
walk's model step says, and asks nothing:

    In Weaver Web, pick the agent's model and press "Use this model". Pick its cards and press "Use this placement". Then press "Build it".
    The model then moves onto the models disk at <place> over the management link. Weaver Web shows its progress, and says when it is done.
    If Weaver Web says the move failed or ended, press "Build it" there again, and it resumes.

A second run, and a walk resumed after the pairing, say the same after the link. The
agent's step follows, after the checks of the network and the card where `SECOND_RUN` is
`ask`, since the step may wait for Confirm or stop.

**What Weaver Web does at Confirm** (WeaverWeb main `3dbd79e4`, as Weaver Web read it on
2026-12-01; `src/link/admin_con.rs` about :1603-1661): Confirm alone starts
admin-con's transfer into `models_dir` over the live admin link. The page shows progress
per file and ends on done, failed or ended, and a failed or ended run is resumed by
Confirm again. A link stopped during the transfer ends it `ended`. Files already laid by
a pull are hashed whole, once, before its first progress shows.

**Its preconditions, and where the walk lays each:**

| Precondition | Laid by |
|---|---|
| admin-con from `3dbd79e4` on the appliance | the making (MAKING step 9), not the walk |
| `models_dir` names a folder admin-con's account owns, reached with no link | the place step (W5): the models disk handed to `weaver-admincon`, 0755, right after its mount; a place reached through a link is refused there |
| that, before admin-con starts | W5 runs before the pairing (W7), which first starts admin-con's instance |
| `models_dir` in admin-con's config | W7's laying of the config (`lay_config`), from the place on record |
| the admin link live at the press | W7's link step (started, admission waited for), and on a second run the link's last line read where it runs, or the link started again |

## The agent, at Confirm

Once Weaver Web hands out the confirmed choices, the walk makes the agent, and makes
nothing more of it (the operator's ruling of 2026-12-22): the agent's state and its loop
come from Weaver Web's pages, and the appliance holds no default loop. The step follows
the model step in a first run, in a walk resumed after the pairing and in a second run.
It asks one question, which tools the agent may use ("The agent's tools", below), and
none on a machine that holds no tool's parts. The pairing, the disks and the network are
as they were before it (the operator's word of 2026-12-23). It has five parts, in this
order: the wait, the check, the making, which the question begins, what is said of the
link, and validate. Where nothing stops it, the
operator sees:

    == The agent ==
    Once the model is on this machine, setup sets up the agent from what you chose in Weaver Web.
    The agent's model is not in place yet. Setup asks again every 15 seconds, or at once when you press Enter.
    Weaver Web confirmed the agent's setup.

    The agent can only talk, unless you give it tools. Once it is made, it keeps what you choose here.
      shell    it may run commands in this machine's shell
      python   it may write files and run Python programs
      both     it may do both
    Type shell, python or both, or press Enter for no tools: both
    The agent's tools: this machine's shell (sh), and write files and run Python (write_file, run_python).
    Is this right? Type yes to make the agent so, or no to choose again: yes
    The agent's folder goes on the state disk, at <place>.
    Setup runs create-agent.sh, which makes the agent's accounts and its folder. This takes a minute.

    create-agent.sh ended with 0. Its last words:
      <its last 12 lines>
    The weaver-admin service is running. The management link asks it on /run/weaver-admin.sock.
    Weaver Web finds the agent by itself, in about a minute, and then checks its model.
    If its page says that a part failed, press the button there again.
    Setup asked weaver-admin to validate the agent <agent>. It answers config_invalid, naming loop: the agent has no loop yet.
    A new agent answers so. Its state and its loop come from Weaver Web's pages.
    The agent <agent> is set up.

**Before the model step, the name.** The pairing admits names that `create-agent.sh`
does not take. A paired name that is not 2 to 16 lowercase letters and digits beginning
with a letter, or that is `gatecon`, `admincon`, `stack` or begins with `admin`
(`create-agent.sh`'s own rule), stops the walk before the model step tells the operator
to press the button. So no model moves onto a machine that has to be made again, Weaver Web
is not asked, and the name never reaches a command line: "This machine is paired as the
agent `<agent>`, a name create-agent.sh does not take, so setup cannot set the agent
up." "It takes 2 to 16 lowercase letters and digits that begin with a letter, and no
reserved word. Make this machine again from the appliance file, and pair it under such a
name."

**1. The wait.** `admin-con setup describe --config
/etc/weaver-web/connectors/<agent>/admin/admin-con.toml`, as `weaver-admincon`, every 15
seconds, or at once at Enter, until Weaver Web answers with the confirmed choices. It
writes nothing. Weaver Web writes the choices once the model's move is done, so the wait
lasts as long as the person takes and the move after it (WeaverWeb `f8fe7f9a`,
`src/store/tuple.rs` and `src/surfaces/setup/workbench/build.rs`). While it waits it says
once each, with "Setup asks again every 15
seconds, or at once when you press Enter.":
- "The agent's model is not in place yet.", for an answer with no choices;
- "Weaver Web did not answer.", for `unreachable`;
- "Weaver Web is answering another question about this setup.", for the refusal `busy`;
- "Weaver Web cannot read its own records at this moment.", for the refusal
  `store_unavailable`, which Weaver Web answers where the question meets a write of the
  agent's row. Any other answer starts the count of these anew.

It stops the walk, exit status 1, on:

| What Weaver Web answered | What the walk says, then what to do |
|---|---|
| an answer that names another agent | "Weaver Web answered for another agent, not `<agent>`." "Its answer is in /var/lib/weaver-setup/describe.log. Make this machine again from the appliance file, and pair it again." |
| `store_unavailable` 20 times in a row, five minutes of asks | "Weaver Web could not read its own records, 20 times in a row." "Setup changed nothing at this step. Its reason is in /var/lib/weaver-setup/describe.log. Wait a few minutes, then type weaver-setup to ask again." |
| any other refusal but `busy` | "Weaver Web would not say how to set up the agent: it refused the question (`<reason>`)." "Its reason is in /var/lib/weaver-setup/describe.log. Type weaver-setup to try again." |
| anything outside the grammar | "Setup cannot read what Weaver Web said about the agent." and the same second line |
| the console's input ending | "Setup stopped waiting for the agent's model." "Type weaver-setup to wait again." |

**2. The check.** `read-lines.py describe <agent>`, as `nobody`, reads the one line and
its exit status. The answer must be `described`, for this agent by name, and its choices
must each be a value `create-agent.sh` takes: the choices' identity (`dt-` and sixteen
hex digits), the model's path inside its snapshot
(`models--<owner>--<name>/snapshots/<commit>/<path>`, with no `.` or `..`), one to 64
SHA-256 digests, a file type of `bf16`, `f16` or `q8_0`, one to 64 device ordinals, a
context capacity, a turn context of `continuous` or `independent`, and, where an adapter
is chosen, its path, its SHA-256, the base's BLAKE3 and its scale. Each number is held to
what `create-agent.sh` takes: no ordinal twice, a capacity of at least 4096, the bound it
writes for one turn, and a scale from 0 to f32's largest finite. The tests run its own
judgment beside the reader's over the same values, so the two cannot part unseen. The
bounds of 64 are the walk's own. A choice outside that
stops the walk before `create-agent.sh` runs, with nothing written:
- "The confirmed choices name no file type that create-agent.sh takes, so the agent
  cannot be set up from them."
- "The confirmed model's path is not one setup passes to create-agent.sh, so the agent
  cannot be set up from it."
- "The confirmed choices hold a value that create-agent.sh does not take, in
  `<member>`."

Each is followed by "Make a new setup in Weaver Web, then type weaver-setup."

**3. The making.** In this order:
- **A config root that stood before this run is never run over.** Where
  `/etc/weaver/admin/<agent>` stands, the walk stops: "The agent's config root,
  /etc/weaver/admin/`<agent>`, stood before this run, so setup did not run
  create-agent.sh over it." "To set it up again, take the agent down first, by
  WeaverAgent's deploy/HowToDeployANewAgent.md section 7. Then type weaver-setup." Where
  an earlier run of the walk stopped while `create-agent.sh` ran, it says so first, and
  names `create-agent.log`.
- **The person is asked which tools the agent may use** ("The agent's tools",
  below), and the answer is recorded.
- **The files it runs are compared again.** The start check compares the appliance's
  files in a first run alone, and this step also runs in a second run and in a walk
  resumed after the pairing, perhaps long after. So `create-agent.sh`, the four files
  it sources and `weaver-admin` with its libraries are compared with the MANIFEST here,
  before anything is written for the agent, and again before validate is asked. A file
  that differs stops the walk: "The agent's programs are not as this appliance was made,
  so setup does not run them." "Each file is named in /var/lib/weaver-setup/files.log.
  Make this machine again from the appliance file." Where the MANIFEST is gone or cannot
  be read whole: "This appliance's record of its files, /etc/weaver-appliance/MANIFEST,
  is missing or damaged, so setup cannot check the agent's programs." "Make this machine
  again from the appliance file." Where the comparison itself fails: "Setup cannot check
  the agent's programs against the appliance's record." "Its reason is in
  /var/lib/weaver-setup/files.log. Type weaver-setup to try again."
- **Where the agent goes:** the stack's `agent-directory` is written as the state disk's
  place, root's, 0644, renamed into place, so each agent's folder is on the state disk
  (the layout the operator picked on 2026-12-12, and WeaverAgent's
  `deploy/HowToDeployANewAgent.md`, its head). The walk says "The agent's folder goes on
  the state disk, at `<place>`." It is never moved while any agent's config root stands
  under `/etc/weaver/admin/`: "An agent already stands on this machine, under
  `<folder>`, so setup does not move where agents go." "To set up this agent here, take
  that agent down first, by WeaverAgent's deploy/HowToDeployANewAgent.md section 7. Then
  type weaver-setup." Where the key cannot be written, the walk stops and leaves no file
  of its own beside it: "Setup cannot record where the agent's folder goes." "Type
  weaver-setup to try again."
- **Where its model is read:** the stack's `models-root` is written as the models' place,
  the same way, before `create-agent.sh` runs, which writes it into the agent's root for
  `check-model` to read the model beneath. With no such key it takes
  `/mnt/weaver/models`, whatever place was typed. The walk says "The agent's model is
  read from the models' place, `<place>`." The place is judged again here, since an
  earlier setup's question did not judge it: "The models are at `<place>`, which
  create-agent.sh does not take: `<its reason>`." "Make this machine again from the
  appliance file, and choose another place for the models." It is never moved while any
  agent's config root stands: "An agent already stands on this machine, with its models
  under `<folder>`, so setup does not move where models are read." Where the key cannot
  be written: "Setup cannot record where the models are read." **Who reads the key:**
  `create-agent.sh` alone. `bootstrap-stack.sh` and `install-carry.sh` write it, from
  their `--models-root`. `update-stack.sh`, `decommission.sh`, `verify-load.sh` and
  `verify-lifecycle.sh` neither read nor write it, and admin reads the agent's root and
  never the stack's list.
- **The run:** `<prefix>/deploy/create-agent.sh <agent> --artifact <the models
  place>/<path> --sha256 <digests> --file-type <type> --devices <ordinals>
  --context-capacity <n> --turn-context <word>`, the adapter's four options where one is
  chosen, then `--no-schema --connector-role operator --apply`. **`--no-schema`** makes
  the agent with no state schema: its state comes from Weaver Web's pages, and the walk
  lays no template. The person's tools go before it as `--tools`, with `--shell-con`
  where they hold `run_python` or `write_file` ("The agent's tools", below), and no tools
  pass neither. From root's own login it runs as root with `--root-operator`, with
  `WEAVER_ADMIN_CONFIG` and `WEAVER_STACK_RECORD` cleared, so the agent is made where
  the walk looks. Through `sudo` it runs as the person who ran the walk (`SUDO_USER`),
  with their groups and a new environment and without `--root-operator`, which
  `create-agent.sh` refuses under sudo from another account, and the walk says
  "create-agent.sh runs as `<account>`, and asks for that account's password through
  sudo where sudo needs it." Its standard input is `/dev/null`. Its two streams are kept
  apart, and both go whole into `create-agent.log`, with the shell's own notice of a
  death by a signal. It keeps the walk's lock while it runs, so a walk typed again while
  a `create-agent.sh` an ended walk left still runs is refused as already running.
- **The outcome is judged by the look, not the status.** The walk shows
  "create-agent.sh ended with `<status>`. Its last words:" and the last 12 lines of its
  standard output (status 0) or standard error, each byte outside printable ASCII as
  `?`. Then:

| The config root | The status | What the walk does |
|---|---|---|
| stands, a folder and no link | 0 | goes on to the service and the link |
| stands | any other | says "The agent `<agent>` stands, and create-agent.sh stopped before its last steps. All it said is in /var/lib/weaver-setup/create-agent.log.", and goes on to the service and the link |
| does not stand | any | stops: "The agent was not set up: create-agent.sh made no config root for it." "What stopped it is above, and all of it is in /var/lib/weaver-setup/create-agent.log. Correct it, then type weaver-setup, and setup asks Weaver Web again." |

**4. The link, left as it is** (the operator's ruling of 2026-12-25). `create-agent.sh`
starts the weaver-admin service again, which the management link asks, so the walk looks
at the service's two units as after the pairing, in the run that made the agent. It does
not start admin-con's instance again, and neither stops it nor waits for it. No model
moves by then, since the choices the walk waited for are written after the move. In every
run that comes to this part, where the link's service runs, it says: "Weaver Web finds the
agent by itself, in about a minute, and then checks its model." "If its page says that a
part failed, press the button there again." Where the service does not run by then, the
walk says so instead, with "Type weaver-setup again once this run has ended, and setup
starts it." It starts nothing itself, and exits as it would have.

What that leaves to wait for, as WeaverWeb's text and source have it at `f8fe7f9a`
(`weaver-web-Spec` section 7.2, `src/link/admin_con.rs`, `src/link/listener.rs`):
- admin-con asks the weaver-admin service for the agent's grants at its hello alone. It
  said hello at the pairing, before the agent's sudo rule stood, so it declared none.
  Until its next hello it answers every ask of Weaver Web's about the agent as outside
  what it declared, and runs nothing: checking the model, laying the state, installing
  the loop and loading the agent all wait for it.
- The next hello comes by itself: where the service answered admin-con with no grant,
  Weaver Web closes the link and admin-con dials again. While a build of the Workbench
  waits for the agent, it does so every 30 seconds, for up to an hour. Otherwise it does so
  after 30 seconds, then after 60, 120 and so on to at most 10 minutes between. It does
  not while a transfer runs. The Workbench has no button for it. The older pages have one,
  "Read the grants again".
- Nothing waits for a start of admin-con. Its account gains no group from
  `create-agent.sh`, which refuses one that holds any but its own, and its unit names no
  dependency on the weaver-admin service, so the service's own start leaves it running.

**5. validate.** `weaver-admin validate <agent>`, as root, as an operator's root shell
runs it, with `WEAVER_ADMIN_CONFIG` cleared, reading `/dev/null`, within 60 seconds.
`weaver-admin` ignores SIGTERM from its first instruction, so the bound ends it with
SIGKILL five seconds after: validate only reads. `read-lines.py validate`, as `nobody`,
reads its one line and its exit status, and the walk shows the answer:

| validate's answer | What the walk says | Then |
|---|---|---|
| the refusal `config_invalid` naming `loop` | "Setup asked weaver-admin to validate the agent `<agent>`. It answers config_invalid, naming loop: the agent has no loop yet." "A new agent answers so. Its state and its loop come from Weaver Web's pages." | goes on |
| the refusal `config_invalid` naming `state-schema` | "... It answers config_invalid, naming state-schema: the agent has no state schema yet." "An agent with a loop and no state answers so. Its state comes from Weaver Web's pages." | goes on |
| `validated` | "... It answers validated, so the agent can be loaded." | goes on |
| any other refusal | "Setup asked weaver-admin to validate the agent `<agent>`, and it refuses: `<kind>`, naming `<field>`." "Its reason is in /var/lib/weaver-setup/validate.log, or in the agent's own admin.log. Correct it, then type weaver-setup, and setup asks again." | stops, exit status 1 |
| no line (a validate ended at its bound among them), two lines, or a line outside the grammar | "Setup cannot read what weaver-admin answered when asked to validate the agent `<agent>`." "Its reason is in /var/lib/weaver-setup/validate.log. Type weaver-setup to ask again." | stops, exit status 1 |

The first is what a new agent owes: it holds no loop and no state schema, and validate
judges the loop first (`weaver-admin-operator-contract` section 8, version 8). The
second and third are what it answers once Weaver Web's pages have brought a loop, or a
loop and the state. Then the walk writes its record `made`, and says "The agent
`<agent>` is set up.", or, where `create-agent.sh` stopped before its last steps, "The
agent `<agent>` stands, as create-agent.sh left it." Its last screen says where the
agent's folder is, and that the agent's state and its loop come from Weaver Web's pages.

**A rerun goes on at the first part whose result is absent, and never makes the agent
twice:**

| What an earlier run left | What this run does |
|---|---|
| `made` | says "The agent `<agent>` was set up on `<date>`.", and nothing more of the step |
| `making` with an outcome, the config root standing | says "Setup made the agent `<agent>` before, and stopped before its last step. Setup goes on from there.", then what is said of the link, then asks validate |
| `making` with an outcome, the config root gone | starts at the wait, and takes the tools the record holds |
| `making` with the tools alone | waits, shows those tools and asks again, and runs `create-agent.sh`. Where a config root stands, refuses: it stood before this run |
| `making` with the choices' identity and no outcome, the config root standing | waits, then refuses: the root stood before this run, and an earlier run stopped while `create-agent.sh` ran |
| `making` with the choices' identity and no outcome, no config root | starts at the wait, takes the tools the record holds, and runs `create-agent.sh` |

**Read, not measured.** No run of this step has met a real Weaver Web or a real
`create-agent.sh`:
- **`setup describe`, its answer and its refusals** are WeaverWeb's, read at its main
  of 2026-12-12 (`a90b3854`) and again at `63354bf5`. The step asks beside the live link,
  and Weaver Web admits a describe there (its `weaver-web-Spec` section 8.3), one for a
  machine at a time, a second one refused `busy`. The live trial is to show it.
- **The model's move going on, and the grants after it.** That a move under way is not
  touched by the step, and that Weaver Web's pages take the agent up after the move, at
  the link's next hello or at the press, is read in WeaverWeb's text and source (above).
- **A kept state disk that holds this agent's folder.** A state disk is kept only where
  it holds an agent's folder, and `create-agent.sh` refuses an agent's folder that
  stands. So a machine made again, keeping its state disk, and paired under the same
  name stops at the making with `create-agent.sh`'s own words. What keeping means for
  the agent of the same name is not ruled.

## The agent's tools

**Setup asks which tools the agent may use** (the operator's approval of 2026-12-31),
once Weaver Web's confirmed choices are in, no config root stands, and nothing is made:

```text
The agent can only talk, unless you give it tools. Once it is made, it keeps what you choose here.
  shell    it may run commands in this machine's shell
  python   it may write files and run Python programs
  both     it may do both
Type shell, python or both, or press Enter for no tools:
```

| The answer | The tools | What `create-agent.sh` is given |
|---|---|---|
| Enter alone | none | neither option |
| `shell` | `sh` | `--tools sh` |
| `python` | `run_python`, `write_file` | `--tools run_python,write_file --shell-con` |
| `both` | all three | `--tools sh,run_python,write_file --shell-con` |

Setup shows the answer back and asks "Is this right? Type yes to make the agent so, or no
to choose again:". Enter alone answers nothing there, so an Enter typed while setup waited
for Weaver Web never settles the tools by itself.

- **The answer is recorded at the yes,** in `making`, before anything is made, and `made`
  keeps it. What a later run does with it turns on one line, whether an agent stands or
  may stand:

  | What `making` holds, with no config root standing | What it means | What the run does |
  |---|---|---|
  | the tools alone | `create-agent.sh` was not started, or made no config root | says "The tools recorded before: `<tools>`. No agent was made with them.", and asks. The newest yes counts, and with no answer the record stands |
  | the tools and the choices' identity | `create-agent.sh` was started. The walk ended before its end was recorded, or the agent stood and its config root is gone | says "An earlier run of setup recorded the agent's tools: `<tools>`.", takes them and does not ask |
  | the choices' identity and no tools | an earlier setup began the making, and gave no tools | says so, gives none, and does not ask |

  A person who wants other tools for an agent that stands makes the machine again.
- **A tool whose parts this machine lacks is not offered**, and setup says which part
  before it asks: "This machine lacks `<part>`, so the agent cannot be given the shell.",
  or "... given Python." Where it lacks both, it asks nothing and says "The agent is made
  with no tools." Where a tool that is not asked again has lost its part, or the machine
  holds no part any more for an answer recorded before, the run stops and says so.
  `write_file` and `run_python` are offered together alone, so a machine without
  shell-con's Python is offered neither.

| Tools | The parts, by the stack's list |
|---|---|
| `sh` | `shell-binary`, with `<shell-binary>.applets` beside it |
| `run_python`, `write_file` | `shell-con-binary`, `python-interpreter`, and `lib/weaver-shell-con-python.manifest` under shell-con's prefix |

Setup looks whether each stands as a regular file. Who may write each, and where the
Python tree lies, `create-agent.sh` judges before it makes anything. No project quota is
asked for: shell-con counts what its folder holds itself
(`weaver-gate-shell-con-contract`).

**The question stands in for the walk's fixed set** that the operator's approval of
2026-12-24 named as the first of two steps. The second is the member below: once the
laying carries it, it takes the question's place.

### The member `tools`, not built yet

This section is text for WeaverWeb to build from. The laying is the agent's confirmed
choices as `admin-con setup describe` answers them, and WeaverWeb owns it. It carries no
tools yet, and nothing in this repository reads such a member until the walk's act takes
it.

**The member:**

| | |
|---|---|
| Name | `tools` |
| Type | a list of strings, each a tool's name |
| Allowed names | `sh`, `run_python`, `write_file`: the registered names of `weaver-types-Spec` section 2, each at most once |
| Order | carries no meaning: two orders of the same names are one tool set |
| Absent | allowed, and means no tools, as an empty list does |

**What its reader refuses**, before it runs `create-agent.sh`: a `tools` that is not a
list, `null` included; an item that is not a string; a name outside the allowed names;
and a name given twice. The refusal names `tools`.

**What its reader does with it:** a list with names goes to `create-agent.sh` as
`--tools`, the names joined by commas, with `--shell-con` where it holds `run_python` or
`write_file`. An absent or empty one passes neither option. The act that takes the
member also retires the walk's question, since an absent member would otherwise mean
two things.

**Open, for WeaverWeb to settle: the tool set in the tuple's identity.** A changed tool
set makes a new agent, as a changed schema does (`weaver-types-Spec` section 2). The
laying's `tuple` is WeaverWeb's identity of the confirmed choices, and this repository
does not define its recipe. So WeaverWeb says whether `tools` enters that identity, and,
if it does, that an absent member and an empty list give one identity, and two orders of
the same names do too.

## Recovery: the model by hand

`admin-con setup pull` is a recovery only, for when the transfer at Confirm cannot run.
The walk never calls it. Three rules hold:

1. `--into` is exactly the `models_dir` the config names.
2. It runs as admin-con's account, `weaver-admincon`, under `umask 022`, so every file is
   readable and every folder searchable by the agent's account.
3. Weaver Web refuses a pull asked by hand while the agent's admin credential is
   connected (`already_connected`), so admin-con's instance is stopped for the pull.
   **The link is started again before Confirm**, which needs it live.

As root, for the agent `<agent>`, whose name as written is its unit's instance. This
exact form has not been run:

    systemctl stop 'weaver-web-admin-con@<agent>.service'
    setpriv --reuid=weaver-admincon --regid=weaver-admincon --init-groups -- \
        sh -c 'umask 022; exec /opt/weaver-web/bin/admin-con setup pull \
            --config /etc/weaver-web/connectors/<agent>/admin/admin-con.toml --into <models_dir>'
    systemctl start 'weaver-web-admin-con@<agent>.service'

It writes one JSON line per file, then one for the whole: `pulled` 0, `fault` 1, `usage`
2, `unreachable` 3, `refused` 4. A run again skips what is right and resumes a cut file.
Confirm afterwards hashes what the pull laid before it shows progress.

## Who runs what

Root runs the walk, admin-con's request, which runs as root, and,
at the agent's step, `weaver-admin validate` and, from root's own login,
`create-agent.sh`. Every other command runs under its own account through `setpriv`
(no privilege kept, environment cleared), in a session of its own through `setsid`, reading
`/dev/null`, or for `read-lines.py` the lines it is handed, never the terminal:

| Command | Account |
|---|---|
| the survey, once at W6, and again on a second run | `nobody` |
| `admin-con request`, which makes a key root's of admin-con's group | root |
| `admin-con adopt`, which never opens the key | `weaver-pair` |
| `admin-con` itself, resident, started by systemd from its unit after the pairing | `weaver-admincon` (the unit's `User=`) |
| `admin-con pair` | `weaver-pair` |
| `admin-con setup describe`, at the agent's step | `weaver-admincon` |
| `create-agent.sh`, at the agent's step | root from root's own login, with `--root-operator`; through `sudo`, the person who ran the walk, whose own sudo grants its root steps |
| `weaver-admin validate`, at the agent's step | root |
| `read-lines.py`, over every command's output that carries what the console sent, the MANIFEST and the files it names, the survey file, and validate's answer | `nobody` |

Root acts only on the values `read-lines.py` prints, with one exception: the journal is
root's to read, not `nobody`'s, so root reads admin-con's lines there itself, and only
asks whether one holds the fixed words of the admission for the agent's name. Each command's standard error goes to
a log in the walk's record, so the screen shows setup's own sentences.

## What the walk keeps

The walk keeps its own record in `/var/lib/weaver-setup/`:
- `disk-state` and `disk-models`: each disk's name, UUID and size, or, for a use in a
  folder, `shape=folder` and `on=system` or `on=state`, and for one on the state disk,
  `host=` that disk's UUID. `disk-state` holds `quota=project` where this walk formatted
  the disk with project quotas, and its mount line follows that.
- `formatted`: each UUID this walk formatted, with its use, and `quota=project` for a
  state disk formatted with project quotas.
- `directories`: each use's place.
- `planes`: `management=` and `data=`, each an address with its prefix,
  `management_card=` and `data_card=`, the card that holds each, and `layout=separate` or
  `shared`.
- `cards`: each card the walk gave an address, as `<card>=dhcp` or `<card>=typed`.
- `lock`: held while a walk runs.
- `answered`: the agent, its identity, the box and the console, once the pairing's answer is
  checked. A rerun with it goes on after the pairing and never pairs again.
- `paired`: written last, once Weaver Web has admitted the management link, with
  `console=`, `agent=` and `since=`. W0 and W9 read it.
- `making`: the agent's step, as far as it came. `tools=` is written at the person's yes:
  `none`, `sh`, `run_python,write_file` or `sh,run_python,write_file`. It is also written
  as `none` with no question asked, where the machine holds no tool's parts and where an
  earlier setup began the making. `confirmed=`, the confirmed choices' identity, is added
  just before `create-agent.sh` starts. `exit=` and `outcome=`
  (`made`, or `stopped` where `create-agent.sh` ended with another status than 0 and the
  agent stands) are added once it ended with the config root standing. It holds `tools=`
  alone again where `create-agent.sh` made no config root, and is removed once `made` is
  written.
- `made`: written last, once validate's answer is shown, with `tools=`, `confirmed=`,
  `exit=`, `outcome=`, `validate=` (`loop`, `state-schema` or `validated`) and `since=`. A rerun
  with it says when the agent was set up and does nothing more of the step.
- `create-agent.out` and `create-agent.err`: the two streams of `create-agent.sh`'s last
  run. `create-agent.log`: its whole output, each run's, with its arguments and status.
- `network.log`, `keys.log`, `pair.log`, `adopt.log`, `service.log`, `link.log`,
  `survey.log`, `files.log`, `describe.log`, `validate.log`, `places.log`: each
  step's commands' standard error. `files.log` also holds what the check of W3 printed. `pair.log` also holds Weaver Web's fingerprint as the
  call saw it.

A rerun verifies each result before it trusts it: the recorded disk must be attached, and
its fstab line present and mounted, or for a folder, its bind line present and the place
and the folder one file. It goes on at the first result that is absent.

**What the walk changes on a machine:**
- each use's chosen disk, erased and formatted as ext4 (labels `weaver-state` and
  `weaver-models`, the state disk with project quotas) only after its name is typed. The
  system's own disk is never erased,
  nor is the state disk where the models go in a folder on it. Before the name is asked,
  a disk whose filesystem holds an agent's folder is named by whose, with the words that
  erasing removes what that agent keeps. A disk holding partitions is not looked into.
  The disks are read again just before the erase, and a disk whose name, size, serial,
  filesystem, partitions or use is not as shown is not erased. A disk whose filesystem's
  UUID any other block device shares, another disk, a partition, a volume or a loop
  device, is not kept, and both are named. Each refusal of a disk offers `stop`, which
  ends the walk where no disk fits;
- one NetworkManager connection, `weaver-<card>`, for each card the operator asked it to
  set, added as `setup-new-<card>`; an older one of that name steps aside as
  `setup-old-<card>`, the new one takes the name, and only then is the older one deleted.
  A step NetworkManager refuses puts back the steps before it, and where putting back is
  refused too the walk says so. Every connection is named by `id NAME`, since nmcli reads
  a bare `--` as a connection's name (W2);
- two lines per disk in `/etc/fstab`, by UUID with `nofail`, and with `prjquota` for the
  state disk the walk formatted, and two per folder,
  `# weaver-setup: the <use> folder` and `<folder> <place> none bind,nofail 0 0`;
- for a use in a folder, the folder, root's, 0755: `/srv/weaver-<use>` on the system's
  own disk, or `<the state disk's place>/.weaver-models` on the state disk. The models'
  folder is handed to `weaver-admincon` with its place;
- the two places, made and mounted, the models disk's handed to `weaver-admincon`, 0755,
  right after its mount, so admin-con's service can write the model there. The state
  disk's stays root's;
- admin-con's key, made by root in `pairing/admin/`, then moved by rename into
  `/etc/weaver-web/connectors/<agent>/admin/`, and its config, adopted into the exchange,
  given `local_address`, `admin_socket` and `models_dir`, and laid beside the key (W7);
- the weaver-admin service's two units, enabled and started (W7);
- `/etc/weaver/survey.json`, the survey's report, root's and 0644, written whole (W6);
- admin-con's request file and the answer in `pairing/exchange/`. An answer the walk does not use is set aside as
  `answer.set-aside.<n>`, never removed;
- admin-con's instance for the agent, enabled (one link in
  `/etc/systemd/system/multi-user.target.wants/`) and started, after the pairing and on a
  second run where it is not running;
- the stack's `agent-directory`, written as the state disk's place, and its
  `models-root`, written as the models' place (the agent's step);
- the agent itself, made by `create-agent.sh`: its accounts, its config root and its
  folder, with no state schema.

**What it does not change:** nothing else on the machine. Of the installed stack's
record it writes `agent-directory` and `models-root` alone, and it writes nothing into
the agent that `create-agent.sh` made: no state schema, no loop and no prompt.

## Making the appliance by hand: `make/`

For the person who makes the January appliance once, by hand, from a clean Fedora 45
machine. **It rests on decision 48 on the operator's list, which the operator has not
confirmed:** "The January appliance file is made once, by hand, from the clean VM. No build
step for it yet."

**The connectors come with the stack's set**, and its install writes the sha256 and the
path of the two programs and the three units in `/etc/weaver/stack/connectors`. F1 and I6
read the files against that record. A set that holds no connectors leaves no record, so
an image made from one reads F1 and I6 missing. **No unit is changed by hand**: the
templates read the agent's name as written, so the units that the install lays are the
ones the walk needs. I6 also reads in the laid admin-con unit
what the walk rests on: admin-con runs as `weaver-admincon`, in its group, on the config
at `/etc/weaver-web/connectors/%i/admin/admin-con.toml`, the instance as written. It reads
the plain spelling alone (one assignment of each key, the command with no prefix, no line
continued), and refuses anything beside the unit that would change how systemd runs it:
another file of its name or an instance's, a drop-in folder that applies to it, and a
folder of every service's drop-ins anywhere but the distribution's `/usr/lib`, whose
drop-ins may set `TimeoutStopFailureMode` and nothing else, as Fedora 45's own does. I11
reads the two units of the weaver-admin service the same way.

**`make/check-parts`** prints one line for each part of the appliance's list of parts,
A1 to I13, and for each item of list 2, 2.1 to 2.25. A4 runs the kit's own program check,
`deploy/program_check.py` of this checkout (or the copy `finish-copy` stages beside it in
its run folder), never the copy inside the root it reads, whose deployed files it reads as
data:
- `ok`, the part stands as the list says;
- `missing`, and what is missing or wrong;
- `waits`, the part is the operator's, so nothing is checked (B, C2, C3, D4, I2 and I3,
  G2 while a setting is empty, and I13 where SELinux is off);
- `not run`, the check is marked `#` in the list and this account is not root;
- `unread`, the check needs a program the machine reading lacks (`rpm`, `systemctl`,
  `systemd-analyze`, `sshd`, `ssh-keygen`, `python3`, `visudo`, and `ss` on the running
  machine),
  so nothing it names was read, and the line names the program. In I13 it also stands for
  a label that was looked for and not read, with the look's exit status, so a look that
  failed never reads as a label that is not there. A line with something
  missing beside says `missing`, naming what it could not read. The five package lines
  (A1, A5, 2.6, 2.7 and 2.25, which reads root's skeleton against rootfiles' record) are `unread` too on a root that holds no rpm database, "since the
  root holds no rpm database", and rpm is not run there;
- `last`, on the running machine alone: 2.2's random seed, 2.13 and 2.16, which
  `make/finish` does at the power-off. 2.2's credential secret is still checked. Where
  `MAKE_ROOT` names another root, all three are checked. The root is the running machine
  where it is the same folder as `/` itself.

**What rpm leaves.** `check-parts` writes nothing itself, but `rpm --root`, run as root,
writes under the root it reads (measured with rpm 6.1.0 on the build target,
2026-11-27). On a root with no rpm database it makes a new and empty one under
`usr/lib/sysimage/rpm`, under which every package reads as not installed, so
`check-parts` does not run rpm there. On a root that holds one, a query rewrites
`rpmdb.sqlite-shm`: its sha256 was the same after, and its time was new. That file is
under `/usr`, so it is in the MANIFEST's scope, and a query after the seal can change its
time and, where SQLite rewrites its index, possibly its bytes. One query measured none.
The walk's W3 compares only the files it names, and the rpm database is not one, so no
query can make the walk refuse. A check of the whole MANIFEST would see such a change. No
such check exists, and whether `seal` should leave the database's `-shm` and `-wal` out of
its scope is an open question.

It exits 0 only when no line says `missing` or `unread`, 1 when one says `missing`, 3
when none does and one says `unread`, and 2 when it cannot run. The last line counts each
state but `ok` and `waits`. It
changes nothing: the tests set every file's type, mode, owner, size, link target and
digest under the root before and after a run, as root and not, and find them equal.
Where a part holds `seal`, `finish` or `finish-copy`, each also prints what `check-parts`
said beside its parts' lines, such as a program's own error.

- **It reads under `MAKE_ROOT`**, `/` where it is empty. Files are read under it, and
  `rpm`, `systemctl` and `systemd-analyze` are given it with `--root`. So it can read a
  disk mounted from another system as well as the running machine.
- **Where the list names a live command, the line reads a file in its place:**
  - `getent` reads the root's `passwd` and `group`, and so sees no account from another
    name service;
  - `getenforce` reads `/etc/selinux/config`;
  - `findmnt -T` reads the folder's filesystem by `stat`, against the root's;
  - `nmcli` reads whether NetworkManager is enabled.
- **`sshd -T`** (H2) is given a throwaway host key, made in `MAKE_SCRATCH` (`/run`
  where it is empty), not in `/tmp`, which list 2 reads. On the running machine it reads
  `/etc/ssh/sshd_config` in place. Where `MAKE_ROOT` names another root, sshd takes no
  root, so it is given a scratch copy in `MAKE_SCRATCH` of the root's `sshd_config` and
  every file its `Include` lines name, to any depth, each at its own path, each `Include`
  pointed into the copy (a relative one under `/etc/ssh`), and each link followed under
  the root. sshd then applies its own rules to the copy: the files of a pattern in
  lexical order, and a `Match` block ending with its file, which pasting the files' text
  in place of each `Include` would not keep (measured with OpenSSH 10.5p1 on
  2026-11-27). A pattern that matches nothing adds nothing, as for sshd. A file named
  that cannot be read under the root, or includes deeper than sshd's 16, read missing.
  The key and the copy go after. The six settings it wants are the Arch build's.
  Where `ssh-keygen` does not make the key, or `sshd -T` does not run, H2 reads missing
  with the first line the program said, or its exit status where it said nothing.
- **A program** is a file under the root's `/usr/local/sbin`, `/usr/local/bin`,
  `/usr/sbin` or `/usr/bin`. A link with an absolute target resolves on the machine that
  runs the check.
- **A2 reads the walk's own program list** from `walk/weaver-setup`, so the two cannot
  drift.
- **A5 reads one library beside its packages**: `/usr/lib64/libgomp.so.1`, a 64-bit
  file, which shell-con's Python needs from the machine (`weaver-gate-shell-con-contract`
  section 9). The image must hold Fedora's package `libgomp`, which a clean Fedora 45 may
  lack: `dnf install libgomp`. The check reads the file and not the package, since rpm
  says `libgomp` is installed where only its 32-bit build is, or where its file is gone.
  Without it A5 reads missing, so `finish-copy` and `finish` refuse the image at its
  making, not shell-con's install on the machine made from it. A5 reads the file's
  first six bytes alone, so a file cut short after them passes. The tree's `libgcc_s`,
  `libstdc++`, `libz` and `libexpat` are not read here, and shell-con's install refuses
  where one is missing.
- **G1 and G4 compare** the installed walk and prompt with this repository's `walk/`.
- **C1 reads the install as `deploy/install-carry.sh` lays it**: its record, each program of
  the stack, and the loop runner's folder, `/opt/weaver/lib/weaver-loop`, with its grant. The
  grant holds the digest of the machine's Python, so an image whose Python was updated after
  the install reads missing, since no loop would load on it. `install-carry.sh` refuses a
  machine that holds a stack, so the way to a fresh grant is the take-down and a fresh
  install (`deploy/REDEPLOY.md` section 3a).
- **I2 waits, and a released image has its firewall active**, by the operator's words of
  2026-12-28. It is left open while the appliance is developed.
- **I4, I5 and I7 rest on leans** of 2026-11-24, not rulings. The hostname
  it wants is `weaver-appliance`, and 2.15 reads the same file.

**`make/seal VERSION WEAVERAGENT-COMMIT WEAVERWEB-COMMIT`**, as root, last:
- **No argument has a default.** The version is two numbers with a point between, the
  survey's grammar (the Arch seal holds a stricter one, `[1-9][0-9]*\.0`). Each commit is
  40 lowercase hex digits, as the Arch seal requires.
- **It refuses unless `check-parts` finds nothing missing or unread in list 2**, naming
  each item that is not done or could not be read, and writes nothing. A line that reads `last` does not hold it: those
  three are written again by the running machine itself, so `make/finish` does them after
  the seal.
- **One run at a time on a root:** from before the stamp until the MANIFEST stands, the run
  holds a lock on `/etc/weaver-appliance` itself, so no lock file is left to be sealed. A
  second run then refuses, and writes nothing.
- **The stamp first:** `sealed`, then the records sorted by key (the version, the two
  commits, and `sha256.<path>` for each file in `/opt/weaver/bin`, `/opt/weaver-web/bin`,
  `/opt/weaver-appliance/bin` and the walk's folder), then `manifest.scope`.
- **The MANIFEST last**, in the build Spec's form: each regular file under `/usr`,
  `/etc`, `/opt`, `/boot` and `/boot/efi` with its sha256, less the MANIFEST and
  `/boot/grub2/grubenv`, then the marker, then each link's path and target, every path as
  the appliance names it. `/boot/efi` is its own start, since on this base it is its own
  vfat filesystem and `find -xdev` from `/boot` stops at it (measured 2026-11-24).
- **Each is written whole and renamed into place.** If the MANIFEST cannot be written,
  the stamp goes too.
- **Run again where nothing changed, it leaves both files as they stand**, the stamp's
  `sealed` time included. A change in scope writes the MANIFEST again. A new version
  or binary writes both.

**Why there is a last step, measured on this base on 2026-11-24:**
`/var/lib/systemd/random-seed` stands while the machine runs, and systemd writes it again
at the power-off. journald and auditd write under `/var/log`, and running services keep
their private folders in `/var/tmp` (chronyd, dbus-broker, NetworkManager and logind
here). So 2.2's seed, 2.13 and 2.16 cannot read done on a running machine. The Arch seal
does those three itself in its last step, then powers off. None of the three is in the
MANIFEST's scope. This follows the lean on decision 48 (c), not a ruling.

**`make/finish`**, as root, with no argument, on the running machine:
- **It refuses** with an argument, not as root, where `MAKE_ROOT` names another root,
  without the stamp or the MANIFEST, where `check-parts` reads any part `missing` or
  `unread`, where `check-parts` does not run to its end, or where the machine is not as
  its MANIFEST says: a file whose contents changed or that cannot be read, or a link
  whose target changed, each named, before anything changes. A file added to the scope
  after `seal` is not read, as the walk's W3 reads none.
- **Then, in the Arch seal's order:** it stops `systemd-random-seed`, whose stop saves a
  seed, and removes the seed, and refuses with systemctl's words where the stop fails,
  since a running service saves a seed at the power-off. It removes the temporary files.
  It stops auditd, and refuses with auditctl's words where that fails, before any log is
  emptied, since a running auditd writes its log until the power-off, after the reading
  below. It moves journald to `/run`, and refuses with journalctl's words where that
  fails, before the journal's files go. It removes the journal's files and the rotated
  logs, empties the other logs, and removes `wtmp`, which the power-off appends to where
  it stands.
- **Where any of these still stands, it says which and does not power off.** A folder
  `find` could not read whole stands too, so a scan that did not finish never reads as
  empty. Otherwise it powers off, with one call, `systemctl poweroff`.
- **It writes nothing in the MANIFEST's scope.** The tests check every file line of the
  MANIFEST after it, and the scope's files, modes and digests.
- **Its tests' stand-ins write what a real power-off writes** where nothing stopped it:
  a seed, journal lines, audit lines and a `wtmp` record. After `finish`, `check-parts`
  reads `ok` on all three under the scratch root.

**Guesses in `finish`, each unmeasured:**
- That `auditctl --signal stop` stops Fedora's auditd, whose unit refuses a manual stop
  (`RefuseManualStop=yes`, measured). It is auditctl(8)'s own way. Fedora's legacy
  `service auditd stop` action is root's to read, and was not read.
- That NetworkManager writes nothing under `/var/lib/NetworkManager` at the power-off,
  after 2.8 is done.

**`make/finish-copy plan|start ACCOUNT VERSION WEAVERAGENT-COMMIT WEAVERWEB-COMMIT`**, as
root on a copy of the build target, over SSH, by the preparing account `ACCOUNT` through
sudo. The making's "Finishing a
copy" gives the procedure.
- **Both verbs refuse** when used wrongly (exit 2), not as root, where `MAKE_ROOT` names
  another root, where `ACCOUNT` does not stand, is root, is the starting account or has a
  system uid, where another person's account stands beside it, where a group or a home
  `/home/weaver` stands with no starting account, where `check-parts` reads a part
  `unread`, and where it does not run to its end or gives no line for list 2. A starting account the job's record
  (`/var/lib/weaver-finish`) names by its uid is the job's own, made by an earlier run
  before its cut, and passes.
- **`plan` reads the parts as the job will.** It runs `check-parts` in a transient system
  unit, `weaver-finish-read`, with the job's own options, and waits for it. The job's
  unit and this one both take `--expand-environment=no` and the SELinux context
  `system_u:system_r:unconfined_service_t:s0`. A unit started from a root shell takes
  `initrc_t` under the targeted policy, where `ssh-keygen` may not write H2's throwaway
  key under `/run` and `sshd` may not read it, so the job read H2 missing where the shell
  read it ok (measured on the first copy, 2026-11-27, with the audit log's
  denials). In a unit given `unconfined_service_t` the parts read as from the shell. A
  check the unit's context refuses so refuses at `plan`, while `ACCOUNT` is logged in.
  systemd ignores the context where SELinux is disabled (systemd.exec(5)), and a policy
  that does not authorize it fails the unit, which `plan` refuses with systemd-run's
  words. `--expand-environment=no` keeps systemd from reading `$` and `%` in the words it
  is given: without it a unit's `$$` reaches the program as `$` (measured with systemd
  262 on 2026-11-27).
- **`plan` refuses where a part is missing that the job does not do**, naming each, and
  changes nothing. The job's parts are F3, H1, H3, 2.1 to 2.6, 2.8, 2.12, 2.14 and 2.17
  to 2.25. A copy on which some of them already stand passes. **`plan`, `start` and the
  job refuse where an account's SSH folder is a link**, naming where it leads: the cut
  removes a link at its name alone, so what it leads to would be sealed into the image.
  **Other homes are read for their SSH folder alone**: the preparing account's home goes
  whole, the starting account's is made new by the job, and no system account's home is
  read beyond its SSH folder. **An entry in `/home` that no account names refuses**,
  hidden ones and files too, since an account taken out without its home leaves one and
  the cut reads no home but an account's. `lost+found` is the filesystem's own only as a
  real folder of root's with mode 0700, the preparing account's name is no exemption where
  `/etc/passwd` names another home for it, and a `/home` that is a link is read through.
  Each entry and each named home is compared by the folder it stands in, resolved, and its
  name, so a `/home` that leads to `/var/home`, with its homes named there, reads as one,
  and a name holding a line break is one name. **Every home `/etc/passwd` names under
  `/home` or `/var/home` is a real folder directly inside one of them**, its name no `.`
  or `..` and no link, the preparing account's included, whose home the cut removes whole:
  a home that is not refuses, naming it. **A kept home holds nothing but copies of
  `/etc/skel`'s entries** at any depth, its SSH folder and the histories at its top
  aside: one that holds more refuses, naming what stands, and the job removes nothing
  from it, as for a folder no account names. The job reads the homes again before the
  cut, since the account could change them while its sessions ran. **A home that
  leads out of the copy refuses** where the job runs over a mounted copy, since the cut
  would remove an SSH folder outside it.
- **Every refusal for a program that failed names it** with the first line the program
  said, or its exit status where it said nothing: `useradd`, `chpasswd`, `chage`,
  `usermod`, `userdel`, `dnf`, each `systemctl stop`, `systemd-run`, the reading and
  the writing of `/etc/hosts`, the machine identity and the job's record, the removals of the home and
  the mail spool, the kit's copy, and a `check-parts` that stops, whose first line that
  is not a part's is told. `finish` tells a stopped `check-parts` the same way.
- **`start`** reads as `plan` does, refuses where the unit `weaver-finish` reads
  anything but inactive or failed, copies `make/`, the kit's program check and `walk/` into `/run/weaver-finish`
  (0700), and starts `finish-copy job` from there as the transient system unit
  `weaver-finish`. The operator then logs out.
- **The job** reads the parts again, waits up to 120 seconds for every session of
  `ACCOUNT` to end, ends its user manager, and waits up to 30 seconds for its processes.
  Then, before the cut, everything that can refuse while `ACCOUNT`, its key, its sudo
  rule, the host keys and the connection files stand: step 18, with the starting
  account's sudo rule read by `visudo` (below), the package caches,
  `/etc/hosts`, `lastlog2`'s record, cloud-init's sshd drop-in, every shell history, and
  every timer stopped. It reads `check-parts` again and refuses where a part is missing
  that neither the cut nor `seal` does, after reading the homes again as `plan` does. Then the cut: `userdel` first, without `-r`, then
  the home and the mail spool, the account files' backups, the sudo rules, then the
  starting account's own laid (below) and the job's record,
  step 2's files, every authorized key, every account's SSH folder and every one
  in a folder of `/home` (2.24), everything in root's home but its skeleton, a skeleton
  file `rpm -V` reads as changed from rootfiles' copy (2.25), read before the cut, which
  refuses where rpm cannot answer and where `/etc/skel` itself is not its packages' copy
  (a file no package owns, or one `rpm -V` reads changed), the
  host keys, the machine identity,
  NetworkManager's and chrony's state, and the timers' stamps. A removal of an SSH folder,
  an entry in root's home or a skeleton file that fails refuses, naming what still stands. Then SSH off:
  `sshd.service` and `sshd.socket`, each disabled where it is enabled (2.23). `dnf clean
  all`, each `systemctl stop` and each disable run under `timeout 120`, killed 10 seconds
  after where one does not end at the TERM. Then `seal` and
  `finish`, which powers off. Each line goes to `/dev/ttyS0`, where it stands, and to the
  unit's output. A refusal says the copy stays running, and whether the cut is made.
  Before it, every step is safe to run twice, and a second `start` finishes the copy.
  After it, no account can log in over SSH, and `start` refuses, since `ACCOUNT` is gone.
  A copy refused after the cut is discarded, and a new copy is made from the build target.
- **Its tests' stand-ins** keep the accounts in the scratch root's `passwd`, `shadow`
  and `group`, writing each file's backup first as the real ones do, count down two
  sessions of one login and the processes, and have NetworkManager and chronyd write
  their state as they stop, as at a power-off where nothing stopped them. A timer not
  stopped writes its stamp as `finish` rotates the journal. After the job, `check-parts`
  under the scratch root reads every part `ok` but the operator's. Two rows run in a mount
  namespace of the test's own, with `/home` and `/var` each a tmpfs, as the build target
  mounts them on subvolumes of their own.
  `systemd-run` runs a waited unit itself and answers its status, with no environment but
  the `-E` settings, `PATH` and the world's own. A world can model the targeted policy's
  refusal of H2's throwaway key in a unit not given the job's context, and a refusal in
  any unit, which a reading made outside a unit would not see. Where SELinux is disabled
  systemd ignores the context, and the stand-in does too unless the world models a
  refusal.
- **The starting account's sudo rule** (the operator's ruling of 2026-12-22): its sudo
  asks no password once the first login has changed the expired password. The rule is
  one file, `/etc/sudoers.d/90-weaver`, root's, 0440, saying
  `weaver ALL=(ALL) NOPASSWD: ALL` alone, and after the cut it is the one file the
  folder holds (2.5). Step 18 writes it into the job's record and has `visudo -cf` read
  it, so a rule visudo refuses refuses while the way in stands. The cut empties the
  folder as before, then writes the rule as `90-weaver.new`, a name sudo does not read
  since it holds a dot, has `visudo -cf` read it again, and renames it into place, so
  the folder never holds a rule visudo did not take. Root's password is locked, so a
  folder sudo could not parse would leave no way in but the hypervisor's boot menu. A
  rule refused there refuses after the cut, and the copy is discarded. `check-parts` 2.5
  reads the file's owner, mode and text, and `visudo -cf`, and reads it `unread` where
  `visudo` is not on the machine.
  - **The rule counts only where sudo reads the folder.** `visudo -cf` parses the one
    file alone, so 2.5 also reads the root's `/etc/sudoers` and wants its last line that
    is no comment or blank to be the folder's include, `#includedir /etc/sudoers.d` (the
    `#` there is no comment) or `@includedir`. A rule after it could take the starting
    account's back, and a line such as `#1000 ALL=(ALL) ALL` is a rule for a numeric
    user, not a comment. Step 18 reads the same before the cut. Fedora's own file ends
    so; the build target's is not read here.
  - **Made by hand,** after the preparing account and its rules are gone, as root:

        printf '%s\n' 'weaver ALL=(ALL) NOPASSWD: ALL' >/etc/sudoers.d/90-weaver.new
        chmod 0440 /etc/sudoers.d/90-weaver.new \
            && visudo -cf /etc/sudoers.d/90-weaver.new \
            && mv /etc/sudoers.d/90-weaver.new /etc/sudoers.d/90-weaver

    Then `sudo -k && sudo -n true` as `weaver`, once its password is changed, asks
    nothing.

**Guesses in `finish-copy`, each unmeasured** (a live run on a copy measures
them):
- That `systemd-run --wait --pipe` as a system unit, through sudo over SSH, hands
  `check-parts`'s lines and exit status back as it does for a user unit: measured on
  2026-11-27 as a user unit alone (status 3 came back as 3, stdout and stderr apart, and
  no environment inherited but the `-E` settings). `plan` on a copy measures it.
- **Keep `systemd-run --pipe`'s output through a pipe, never a file redirect.** `--pipe`
  hands the caller's output file to systemd. With the output redirected to a file under
  `/tmp`, the unit did not start: "Failed to start transient service unit: Failed to set
  unit properties: Bad message", and the audit log showed systemd denied the write
  (measured on 2026-11-27). Through a pipe it runs, so a person who keeps
  the output writes `sudo systemd-run ... --pipe ... | tee <file>`. `finish-copy` reads
  through a pipe.
- **Measured on the first copy, 2026-11-27, SELinux enforcing**, each as
  the job calls it, in a plain unit (`initrc_t`) and in one given `unconfined_service_t`:
  `loginctl show-user`, `useradd --create-home`, `chpasswd`, `chage --lastday 0`,
  `usermod --password '!'`, `userdel` and the home's removal, `dnf clean all`, `systemctl
  stop` of a timer and `is-active`, `journalctl --rotate`, `sha256sum` of the shadow
  files and a host key, and `auditctl -s` and `--signal state` all exit 0 in both. In the
  plain unit `auditctl` runs as `auditctl_t` and draws a denial on the audit log's
  folder, and in the unit given `unconfined_service_t` none. `chpasswd` says "BAD
  PASSWORD: The password is shorter than 8 characters" and exits 0 with the password
  set, so the job reads its status alone, and its stand-in says the same.
- That the steps the copy could not run without changing for good do in
  `unconfined_service_t` what they do in a shell: `journalctl --vacuum-time` and
  `--relinquish-var`, `auditctl --signal stop`, the stops of NetworkManager and chronyd,
  `systemctl poweroff`, and `seal` as a whole. `auditctl --signal stop` refuses where it
  exits non-zero. Whether it exits non-zero where a denial keeps the signal from auditd
  is not measured, and the stand-in's words for that refusal are its own.
- That a transient system unit started through sudo from an SSH session goes on after the
  session ends and `loginctl terminate-user` ends the account's manager.
- That `loginctl show-user ACCOUNT --property=Sessions --value` answers empty, or fails,
  once the last session has ended.
- That a write to `/dev/ttyS0` does not block where nothing reads the serial line.
- That `userdel` succeeds once `pgrep -u` finds no process of the account, and that
  where it exits non-zero after writing the account files, the account is gone from
  `passwd` (the job reads `passwd` to tell the two apart).
- That `systemctl stop '*.timer'` stops every loaded timer, as systemctl(1) documents
  for a pattern, and that none starts again before the power-off.
- That `systemctl is-active weaver-finish.service` reads `inactive` or `failed` once a job
  started with `--collect` has ended.

## Running the tests

```bash
tests/test-walk.sh [TRANSCRIPT-FOLDER]   # 0 when every check passes
[JOBS=n] tests/perturb-walk.sh [NAME]    # 0 when every perturbation is caught
tests/page-names.sh WEAVERWEB            # the names of Weaver Web's pages, before an image is made
tests/test-make.sh                       # make/: check-parts, seal, finish and finish-copy
[JOBS=n] tests/perturb-make.sh [NAME]
```

They need bash, python3, flock and awk, and the suite's tripwire, named by `TRIPWIRE` (the folder whose `bin` holds it). They run as an account,
not as root, and refuse root: their cases of files and folders a mode closes need an account
the mode stops. `test-walk.sh` reads and counts only the transcripts it wrote, so a folder
named for them may hold others. Given no folder, it writes them in its scratch folder and
compares them with `transcripts/` by `diff -r`, and any difference fails: a changed
sentence fails the suite until its transcripts are written again, by a run given a
folder, and copied into `transcripts/`. A perturbation driver's NAME is a row's exact
name, and runs that row alone. Before any row runs, each driver refuses every row whose
text to change does not stand exactly once in the file it perturbs, naming the row and
the count, and runs none. `PERTURB_ANCHORS_ONLY=1` runs that check alone.

A driver runs one row at a time. `JOBS=n`, a whole number from 1 to 16, runs up to n
rows at once, each in its own copy, and any other value is refused before any row runs.
The lines still come in the rows' order, so a row's line waits until every row before it
has printed. A row beside others has 45 minutes, since it waits for the processor, and one
alone has 15 in `perturb-make.sh` and 20 in `perturb-walk.sh`. A row the cap ends beside
others runs once more, alone, after all the others, and that verdict counts; its line says
so. The first row of each table plants nothing, and its suite must pass: where it does
not, no `CAUGHT` of that run is proof. An interrupt or a termination of the driver ends
every row that runs and removes its copy. A driver killed with `SIGKILL` can do neither.

**One check has
no test**: the walk's read of adopt's config refuses a file another account owns than the
exchange's owner (`weaver-setup`'s `s.st_uid != x.st_uid`, read by `fstat` of the open file
and the open exchange), and a suite run without privilege cannot make a file another
account owns: it cannot change a file's owner, and a second name for a file of another
account's is refused first by the one-name check. So neither `test-walk.sh` nor a
perturbation row reaches that branch. `test-make.sh`
also needs `unshare --map-root-user --mount`, which takes no privilege where the kernel
allows unprivileged user namespaces, as Fedora does, and fails a row where it cannot run.
They touch no disk, no fstab and no mount of the machine they run on: the two tmpfs
mounts stand in the test's own namespace and end with it. Every file the walk writes sits
under a scratch folder in `runs/`, which is removed afterwards.

The test data uses documentation values alone: addresses from 192.0.2.0/24,
198.51.100.0/24, 203.0.113.0/24 and 2001:db8::/32, the name `weaver-web.example`, the account `someone`, the agent `first`,
the box `appliance-one`, and a made-up SSH key.

**The agent's step runs against three stand-ins**, each under the scratch root where the
walk looks for the real one, and none reaches a program of the machine:
- `create-agent.sh` in the deploy copy records its account, its arguments, what it reads
  and the two settings the walk clears. It ends as the world's file `create` says: it
  makes the config root and ends 0, makes it and fails as the real script's exit trap
  ends it, with the weaver-admin service left stopped, refuses before it makes anything,
  ends 0 with nothing made, or is killed after the root is made. Another file has it
  kill the walk that started it, as a walk killed outright ends.
- `weaver-admin` beside the worker answers `validate` from the world's file `validate`,
  one status and one line a row, and as a new agent's owes where there is none. The row
  `hang` ignores SIGTERM and waits past the bound, as a validate behind another verb.
  For that case the `timeout` stand-in, the system's own program otherwise, cuts each
  bound to one second where the world's file `quick-bounds` stands.
- `admin-con setup describe` answers from the world's file `web/describe`, one status
  and one line a row, the last kept, and with Confirm standing where there is none.
No test runs the real `create-agent.sh` or the real `weaver-admin`: what they do on an
appliance is the live trial's to show.

**Guesses, each to be measured before it is trusted:**
- **Project quotas on the state disk.** That `mkfs.ext4 -O quota,project` alone gives
  the filesystem a project quota inode (read at e2fsprogs 1.47.4), that the mount takes
  `prjquota` at once and from fstab at the next start, and that the survey then reports
  `project_quota` true for the state drive. The tests' `mkfs.ext4`, `mount` and survey
  stand in for all three: the stand-in mount refuses `prjquota` on a disk formatted
  without the feature, as ext4 does. A walk on a copy, then `findmnt -no OPTIONS` at the
  state place and a restart, measures it.
- **The console's level, written as root.** That one number written to
  `/proc/sys/kernel/printk` sets the console's level alone and leaves the other three
  fields, and that level 1 keeps a disk's mount line off the console. No test reaches
  `/proc`, and writing it needs root. A walk at a copy's console measures it.
- **What reached the walk at the console on 2026-11-28.** A space, a tab or a carriage
  return around an address makes the address check refuse, and the refusal printed it
  back unseen. The prompt overwritten from its first column needs the cursor moved up a
  row, which an escape printed back does, and neither a carriage return nor a line wider
  than the console does. Which keys were pressed is not measured. A walk at a copy's
  console, with the same keys, measures it.
- **admin-con's admission as the journal holds it.** The walk looks for
  "`<agent> (admin): admitted by `" in `journalctl -a -o cat` of the run standing, found by
  `systemctl show -p InvocationID --value` and the field `_SYSTEMD_INVOCATION_ID`. The
  line's words are those of `crates/weaver-connectors/src/link/client.rs`, held by a test,
  and the operator saw "admitted by" at a copy's console on 2026-11-28. The lookup by invocation
  was measured on systemd 262 for a user unit only, and the colour escapes that make `-a`
  needed are read, not seen. The same holds for the second run's search of the journal
  (`--grep`), measured on a user unit whose line carried escapes. A walk on a copy, then `journalctl -u` on the instance,
  measures it.
- **The 30 seconds.** Enough for admin-con's first dial and four retries, and for a
  Weaver Web that answers at once. Not measured against a real Weaver Web.
- **Weaver Web's page names**, as its `main` has them at `f8fe7f9a`. They are set once, at
  the top of `walk/weaver-setup` (`PAGE_*`), so one edit changes every sentence that names
  them, and `test-walk.sh` holds that none is typed elsewhere. **Before an image is made,
  run `tests/page-names.sh WEAVERWEB`** on a checkout of WeaverWeb at the commit whose
  release the image meets: it names each button and page the Workbench there does not
  show. No test here reads that checkout, so nothing else tells of a renamed button.
- **Where an unfinished pairing shows.** After an answer lost on the way, the walk sends
  the person to the agent's Pair page to compare this machine's fingerprint. That is the
  older page. The Workbench does not show a paired machine's fingerprint.
- **The connectors' source moved into this repository**, to `crates/weaver-connectors` and
  `crates/weaver-link`. The three points below were read before that, at the WeaverWeb
  commits that they name.
- **`admin-con pair`'s shape**, read from WeaverWeb's survey reader head
  (`4c76a06690fea62ee56dfb58f713efc6e678bcd4`, `src/link/box_commands.rs`:61-85 and
  :251-282, `src/link/frames.rs`:686-712), not from its `main`: its six options, the
  report read before any dial, and the nine refusals. The stand-in follows that head.
- That the survey answers on every machine whose appliance file is complete. The walk runs
  it once, at W6, after the disks are formatted. A survey that fails there stops the walk
  with "The survey of this machine did not finish", and its reason is in `survey.log`. The
  disks stay as they are, and a rerun goes on at W6. Its stamp, its MANIFEST and the
  driver are checked at W3, before any disk. A CUDA runtime not known to the loader
  (the hand-made parts, section 1.1) is met at W3 too, before any disk: `ldd` on the SPU names
  its CUDA libraries "not found". Measured on the build machine with the loader's cache
  ignored, as `ldd` calls it (`LD_TRACE_LOADED_OBJECTS=1`, `--inhibit-cache`): the carry
  SPU's `libcudart.so.13`, `libcublas.so.13` and the rest were each "not found", exit 0.
- The remedy printed for `request_refused`, "Make this machine again from the appliance
  file." WeaverWeb's source gives the reason as a certificate request that is not ECDSA
  P-256 with SHA-256, or whose own signature does not verify (`src/link/frames.rs`:646-649).
  Whether a new machine cures that is not measured.
- **The box commands' lines that need a console** are read from WeaverWeb's source, not
  measured: `pair`'s `waiting`, `paired`, `expired`, `refused` and `unknown`; `adopt`'s
  `adopted` and `refused`. So is the order in which the stand-in prints `waiting` before a
  refusal.

**Measured** on the real `gate-con` and `admin-con`, built from WeaverWeb at 4263a2db with
no console: the `usage` lines (missing arguments, a config that stands, a request file
that is not one, an answer that stands, a box name outside the grammar, `adopt` without
its answer, `setup report` and `setup describe` on a config holding its key alone),
`request` and its line, which passes the walk's own form check, `pair`'s `unreachable` at a
closed port, and its `fault` on an address with no port. Each equals the stand-in's line
on standard output. The reasons on standard error now match too.

**The box commands' stand-ins** (`gate-con`, `admin-con`, in `tests/test-walk.sh`) print
the lines and take the exit status WeaverWeb's own commands do on its `main` at
4263a2dbd0f0c6e5cf81f029c1cb0d984fb375be, and each line they print cites its file and
line there, but for `pair`, which follows the survey reader head above. **The `ip route get` and `getent ahosts*`
stand-ins** print the shapes the real commands printed on the build machine on
2026-11-25: the route as a one-element JSON list with `dst`, `from`, `dev` and, off the
card's network, `gateway`; this machine's own address as `type` `local` on `lo`; "Network
is unreachable" with status 2; and `getent`'s STREAM, DGRAM and RAW lines per address,
status 2 for a name it does not hold. The survey's stand-in takes version 2's arguments as
WeaverTools' draft pull request 57 has them, and prints the members the walk compares.
The `ldd` stand-in prints glibc's lines as `ldd` printed them on the build machine on
2026-11-26, a refused library's line among them, and logs each call. The `setpriv`
stand-in gives `--reset-env` the PATH a world names, so a world can put another `ldd`
first on `nobody`'s PATH. Each world's MANIFEST is written before each walk in the seal's form.
