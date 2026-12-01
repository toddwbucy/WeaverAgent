# The clone proof: a carried loop laid and run on a fresh appliance clone

A runbook for one proof: on a fresh clone of the blank agent appliance, a carry set
built elsewhere lays the agent's loop, the run box computes the loop runner's grant,
`create-agent.sh` lays the default loop through the real `weaver-admin install-loop`,
the load's trace event names the wire file and its sha256, and a turn is answered
through the Python loop.

**Every line below is not tried.** Each command is followed by what it should print,
read from the scripts at the carry set's commit, not from a run. A line that prints
something else stops the proof there, and the output is the finding.

## The set

Carry set 3, built on 2026-12-01 by `bootstrap-stack.sh --carry` from `act/carry` at
`f4b8ff42b388779d8580b371429f244a4e61829b`, on a build box with the CUDA toolkit and no
card:

| What | Reading |
|---|---|
| The manifest's sha256 | `a7cf1a5d9f0f33faa47a8cfab9c0ec3fff8eb70f6317e98f2cf6bb2e5dafe80f` |
| Entries | 52, in 54 manifest lines |
| Size | 882M (924,046,556 bytes) |
| Cold build | 628 s, 2868 tests passed, 0 failed |
| nvcc, cccl, ccbin | 13.4 (V13.4.92), 3.3.4, g++ 16.2.1 |
| Compute capability | 86 |
| `loop/` | `runner.py`, `weaver_board.py`, `default-wires.py`, each 0644 |
| `loop.runner.py` | `f953c3fe6ad536fa1394f57620a25949827524e4e0678d577441ff730a5a7510` |
| `loop.weaver_board.py` | `9cf95f62b54a3d8ec4028b429653ffb63c750760962b61827874bbd36814b3c7` |
| `loop.default-wires.py` | `db2c85b3b186da9ed63634dc3f8430f8b53a48b70409066ee0d61f9402709ce7` |

Each `loop.` digest equals `sha256sum` of the file at that commit. `install-carry.sh`'s
plan on the build box exits 0. That says nothing about the clone, whose interpreter the
grant is computed from.

## Words used below

| Word | Meaning |
|---|---|
| `SET` | the carry set, copied to the clone, for example `~/set-3` |
| `SHA` | the sha256 of the set's `MANIFEST`, which names the set: set 3's above |
| `AGENT` | a throwaway agent's name, for example `proof` |
| `MODEL` | the model file in the storage the operator attached for it |
| `TEXT` | one turn's text |

Every command runs as the operator's account with sudo on the clone, never under
`sudo` itself, unless the line shows `sudo`. `install-carry.sh` and
`create-agent.sh` refuse root and call `sudo` themselves.

## Step 0. Read the clone, change nothing

1. `sudo -n sed -n 1p /etc/weaver/stack/install-tuple`
   Should print "No such file or directory" on a clone with no stack. A
   `commit = ...` line means a stack stands: step 4 takes it off.
2. `sudo -n ls -A /etc/weaver/admin`
   Should print nothing, or "No such file or directory". **If it lists anything, an
   agent stands: stop.**
3. `getent passwd weaver-admin weaver-admincon weaver-gatecon`
   Should print one line for each account that stands, as
   `<name>:x:<uid>:<gid>::<home>:/usr/sbin/nologin`, and nothing for one that does
   not. Each that stands must be a system account (its uid below the box's
   `UID_MIN`, and not 0), with a no-login shell, no home on disk, and its own group
   held by no other account. `create-agent.sh` judges each that way and refuses one
   that is not (`judge_box_account`), so an account that fails it stops the proof:
   it is not the proof's to change. **An account that is absent needs no step of
   its own**: `create-agent.sh --apply` (line 20) lays each of the three that is
   absent before anything of the agent's, as a system account with no login shell,
   no home and its own group (`deploy/create-agent.sh`, "The box's three accounts
   are laid where absent, once per box"), printing `laid <name>, the box's
   account`. It starts the weaver-admin service's units at its end
   (`deploy/admin-service.sh`), which `install-carry.sh` leaves laid and not
   started where `weaver-admin` and `weaver-admincon` do not stand.
4. `systemctl is-active weaver-admin.socket weaver-admin.service`
   Should print `inactive` twice where no set was installed.
5. `/usr/bin/python3 --version`
   Should print `Python 3.12` or later. The loop runner needs 3.12, and the install
   refuses an older interpreter before it uses sudo.
6. `ldd --version | head -1`
   Should print glibc's version. The grant is read with `ldd`.
7. `cat /proc/driver/nvidia/version; nvidia-smi -L`
   Should name the driver and list the cards. Without a driver the install refuses at
   `libcuda.so.1 => not found`.
8. `findmnt -T "$(dirname MODEL)"; df -h "$(dirname MODEL)"; ls -l MODEL`
   Should show the attached storage and the model file.
9. `free -m; nproc`
   The memory and the cores the load runs in.

## Step 3. Copy the set and check it

10. Copy `SET` onto the clone with `scp`, then `sha256sum SET/MANIFEST`.
   Should print `SHA`.

## Step 4. Take a standing stack off (only where step 0 found one and no agent)

11. `sudo -n rm -rf -- /opt/weaver/bin /opt/weaver/lib /opt/weaver/deploy /etc/weaver/stack`
    Prints nothing. Skip it on a clone with no stack.

## Step 5. The plan

12. `bash SET/deploy/install-carry.sh SET SHA`
    Should print, among its sections:
    ```
    == box
       ...
       loop python   /usr/bin/python3
    == set
       commit        f4b8ff42b388779d8580b371429f244a4e61829b
       entries       52, each equal to its manifest row
    == plan
       ...
       install -d /opt/weaver/lib/weaver-loop (root:root 0755): runner.py weaver_board.py default-wires.py from the set's loop/ and grant (root:root 0644), the grant computed from <the resolved interpreter>
       install -d /opt/weaver/lib/weaver-loop-pycache (root:root 0755), empty
       ...
       judge the deploy copy against the programs in /usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
       ...
    == plan only. rerun with --install
    ```
    Exit 0. A `REFUSED:` line names its cause, and nothing is placed.

## Step 6. The install

13. `bash SET/deploy/install-carry.sh SET SHA --install`
    Should print, in order, under `== install`:
    - `checked root's copy`
    - `placed the set's entries under /opt/weaver, and laid /opt/weaver/lib/weaver-loop (runner.py weaver_board.py default-wires.py grant) and /opt/weaver/lib/weaver-loop-pycache`
    - `weaver-spu resolves its engine and runtime from /opt/weaver/lib, each runtime file the build's`
    - `the deploy copy calls only programs this box carries`. This is the measure of
      whether the image carries every program the deploy copy calls.
    - `== stack record`, one line per key, then `== tuple` and the tuple
    - `admin base /etc/weaver/admin (empty)`
    - `== admin service`, the two units laid, and enabled and started where the
      `weaver-admin` and `weaver-admincon` accounts stand
    - `== installed carry set a7cf1a5d9f0f at f4b8ff42b388779d8580b371429f244a4e61829b`
    A refusal removes what it placed and names why.
14. `sudo -n grep -E '^(loop\.|carry )' /etc/weaver/stack/install-tuple`
    Should print the three build-half lines `loop.runner.py = ...`,
    `loop.weaver_board.py = ...` and `loop.default-wires.py = ...`, then
    `loop.grant = <hex>`, then `carry = SHA`, in that order.
15. `ls -la /opt/weaver/lib/weaver-loop/ /opt/weaver/lib/weaver-loop-pycache/`
    Should list `runner.py`, `weaver_board.py`, `default-wires.py` and `grant`, each
    `-rw-r--r-- root root`, in a `drwxr-xr-x root root` folder, and an empty
    pycache folder of the same mode.
16. `sha256sum < /opt/weaver/lib/weaver-loop/grant`
    Should print the hex of the tuple's `loop.grant`.
17. `head -1 /opt/weaver/lib/weaver-loop/grant`
    Should print `interpreter <sha256> <the resolved interpreter>`: the clone's own
    interpreter, not the build box's.
18. `systemctl is-active weaver-admin.socket weaver-admin.service`
    Should print `active` twice where `weaver-admin` and `weaver-admincon` stood at
    line 3. Where either was absent, both read `inactive` here, and line 20 lays the
    accounts and starts the units.

## Step 7. One throwaway agent

19. `bash /opt/weaver/deploy/create-agent.sh AGENT --engine sqlite --artifact MODEL --devices 0,1 --turn-context continuous`
    The plan. Should print, under `== plan for agent 'AGENT'`:
    `agent's loop    /etc/weaver/AGENT/loop/wires.py  the default loop /opt/weaver/lib/weaver-loop/default-wires.py (sha256 db2c85b3b186da9ed63634dc3f8430f8b53a48b70409066ee0d61f9402709ce7), laid through install-loop after the admission`,
    the digest the tuple's `loop.default-wires.py` names.
20. The same with `--apply`.
    Should end its `== admission` section with
    `/etc/weaver/AGENT/loop/wires.py laid through install-loop: the default loop, sha256 db2c85b3b186da9ed63634dc3f8430f8b53a48b70409066ee0d61f9402709ce7`,
    then `== made`. This is the real path: `create-agent.sh` handing the default loop
    to the real `weaver-admin install-loop` through the real sudo.
21. `sudo -n sha256sum /etc/weaver/AGENT/loop/wires.py`
    Should print `db2c85b3b186da9ed63634dc3f8430f8b53a48b70409066ee0d61f9402709ce7`.

## Step 8. Load, then one turn

An agent `create-agent.sh` lays has no seeding sender: its gate rule names the
gate-con account alone, so no `turn.py --system` line reaches the harness, and the
agent serves with no prompt seeded (`HowToDeployANewAgent.md`, the turn section).
The turn goes as the gate-con account.

22. `sudo bash /opt/weaver/deploy/verify-load.sh AGENT --keep`
    Should print the event count and kinds, among them one `load`, the load event
    (cut after its stack map), the constituents each in the agent's cgroup, and leave
    the agent serving. The first load's wall time is measured here.
23. `sudo -n -u weaver-gatecon python3 -I - AGENT "TEXT" < /opt/weaver/deploy/turn.py`
    Should print the model's answer.
24. `sudo -n grep -c -E '"loop": ?"(refused|not-started)"' <territory>/worker.log`
    Should print `0`. `<territory>` is the agent root's `territory` key:
    `sudo -n cat /etc/weaver/admin/AGENT/territory`. It should print
    `<agent-directory>/AGENT/weaver-AGENT`, with `<agent-directory>` the stack record's
    key of that name (`sudo -n cat /etc/weaver/stack/agent-directory`), which
    `install-carry.sh` writes from `WEAVER_AGENT_DIR`, by default
    `/var/lib/weaver-agent` (`deploy/install-carry.sh`, the environment list), and
    `create-agent.sh` makes the agent's folder `<agent-directory>/AGENT/` and the
    territory `weaver-AGENT/` in it (`deploy/create-agent.sh`, `AGENT_FOLDER` and
    `HOME_DIR`). An agent directory on a drive other than the root disk is named by
    `WEAVER_AGENT_DIR` on both `install-carry.sh` lines (12 and 13), before any agent
    is made.

## Step 9. Read the trace

25. Read the sink's last load event's composer. The sink is `<territory>/trace.ndjson`:
    `create-agent.sh` declares it as the trace sink's `path` and makes it before the
    first load, root-owned in the agent's trace group, 0640 (`deploy/create-agent.sh`,
    the declaration's `[trace-sink]` and the `territory` section).
    ```
    sudo -n python3 -I -c 'import json,sys
    last=None
    for line in open(sys.argv[1]):
        e=json.loads(line)
        if e.get("kind")=="load": last=e
    print(json.dumps(last["payload"]["composer"]))' <territory>/trace.ndjson
    ```
    Should print `{"binary": "...", "file": "/etc/weaver/AGENT/loop/wires.py", "sha256": "db2c85b3b186da9ed63634dc3f8430f8b53a48b70409066ee0d61f9402709ce7"}`,
    the digest of line 21. The relay refuses a loop whose `hello` names another
    digest and the load rolls back, so a served turn shows the runner ran this file.
26. The kinds after that load event:
    ```
    sudo -n python3 -I -c 'import json,sys
    ev=[json.loads(l) for l in open(sys.argv[1])]
    i=max(n for n,e in enumerate(ev) if e.get("kind")=="load")
    print([e.get("kind") for e in ev[i:]])' <territory>/trace.ndjson
    ```
    Should show `turn.started`, `message.user`, `model.request`, `model.output`,
    `model.measurement`, `message.assistant` and `turn.closed`, with no `refusal`.

## Step 10. The flush under `independent`

27. `sudoedit <territory>/agent.toml`, setting `turn-context = "independent"`. The
    declaration is the territory's `agent.toml` (`deploy/create-agent.sh`, `DECLARATION`),
    root-owned in the agent's access group, 0640, which `sudoedit` keeps.
28. `sudo /opt/weaver/bin/weaver-admin unload AGENT`
    Should answer `{"kind":"state","state":"unloaded"}`.
29. `sudo bash /opt/weaver/deploy/verify-load.sh AGENT --keep`, then line 23 again.
30. Line 26 again.
    Should show a `flush` before `turn.started`: the default loop's cut before every
    turn under `independent`.

## Step 11. Take the agent down, or leave it

31. `sudo /opt/weaver/bin/weaver-admin unload AGENT`, then the take-down of
    `HowToDeployANewAgent.md` section 7, or leave the clone standing. Which is the
    operator's.

## Later, not in this proof: the trace out to Weaver Web (9a)

The trace's relay through the admin-con connector needs the clone paired with Weaver
Web, which is its own proof once this one stands. Unrun, its shape is:

32. Pair the clone with Weaver Web, as Weaver Web's runbook says.
33. Load the agent and send one turn, as lines 22 and 23.
34. Read the same load event on Weaver Web's side: its composer should equal line 25's,
    byte for byte.
