# weaver-shell-con - PRD (crate charter)

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-19
**Document ID:** `weaver-shell-con-PRD`
**Parent:** `weaver-agent-PRD`
**Seam:** `weaver-gate-shell-con-contract`
**Editorial:** Per the Working Rules.
**Landing PR:** #858

---

## 1. What this crate is

`weaver-shell-con` is **the gate's first registered tool**: the process that runs the
agent's Python and writes the agent's files, on the agent-opened seam
`weaver-gate-PRD` section 2 charters. It is the first part of the first working agent,
a coding agent measured on a Python benchmark (the operator's goal of 2026-12-17, the
brief of 2026-12-19).

shell-con is **external to the agent** (#172): it stands past the gate, under its
own account, and the agent reaches it only through the gate's two tools, `run_python`
and `write_file`. Every fact of its seam is `weaver-gate-shell-con-contract`'s, and this
charter states what the crate is accountable for beside that contract, not the
seam again.

On the operator's approval of 2026-12-29 this crate is shell-con, the one program
through which the model works on the machine and its files, and it saves those files
with the agent's memory. `weaver-shell-con-amendment`, beside this charter, says what of
that is not yet built.

## 2. What this crate owns

- **One process for each loaded agent that elects it**, `weaver-shell-con`, which admin's
  start step stands under the account `weaver-<agent>-shellcon` (the operator's ruling of
  2026-12-19, `weaver-admin-Spec` section 6). It serves one request at a time, from the
  gate alone.
- **The requests and their answers** (contract sections 2 and 3): a program run by the
  pinned interpreter in a cgroup of its own, ended whole at every end, a file written
  whole or not at all into the agent's folder, and the folder laid from the store at the
  raise and saved to it.
- **The store**, where the folder is saved (`weaver-shell-con-Spec` section 11). No
  request's domain grants anything beneath it.
- **Its own checks before it stands** (contract section 8.2), its domain, and each
  request's layers (contract section 8.3). A check that fails stands no shell-con.
- **The kill and wait of each request's cgroup** before any answer (contract section
  3). shell-con never answers a request it cannot contain.

## 3. What this crate must not hold

- **No edge to an interior crate.** shell-con speaks its contract's JSON lines, not the
  interior's wire, so it links no `weaver-*` crate, not even the floor, and its manifest
  test pins that. Every crate may link at most the floor, and this one needs none of it.
- **No socket but its one listener**, and no network socket at all (contract section
  8.3). No exchange it opens: the gate opens every one.
- **No privilege.** Every capability set is empty and locked before its exec, and it
  holds no group but its own. Everything root does for it, admin's start step does
  before the drop (contract section 8.1).
- **No reach into the agent's record or state.** The trace, the state member's room and
  the declaration are beyond its account, its namespace and its domain (contract
  section 6).
- **No knowledge of the model, the loop or the turn.** A request is a program or a
  file. What it is for is the agent's.

## 4. Raising and lowering, from this crate's side

shell-con stands at each load where `tool-set` elects `run_python` or `write_file`,
before the worker, and its readiness line is the one fact admin waits on (contract
section 8.4). It ends at the run end: `SIGTERM` first, then the kill of the agent's
cgroup, which holds shell-con's (`weaver-admin-Spec` sections 6 and 6.1). It is not
stood again inside a load. A shell-con lost inside a load ends the run (contract section
7).

## 5. Failure

The failures shell-con meets are the contract's, each with its answer: refused and
errored words for a request it judges, a killed answer for each end it causes, and its
own exit, unanswered, where it cannot contain a request. **It fails closed**: a kernel
below the Landlock floor, a capability set not empty, a cgroup out of place, or an
interpreter's tree, manifest or closure out of shape stands no shell-con. Each of its eleven
start words refuses the load `BoundaryUnverified`, naming the word (`weaver-shell-con-Spec`
section 4, `weaver-admin-Spec` section 6). Its own standard error is
`shell-con.log`, written at its start and at its end (`weaver-admin-Spec` section 8).

## 6. Identity and process boundaries

shell-con runs as `weaver-<agent>-shellcon`, its own uid and group, in no other
account's group and with no sudo. That uid is what the gate admits as shell-con
(contract section 1), what owns the agent's folder (contract section 6), and what every
request runs as. A request runs under the same uid as shell-con, so **shell-con's
layers, not its uid, are what hold a request apart from shell-con**: the request's
Landlock domain grants nothing beneath `/run/serve` or the cgroup filesystem, and its
filter refuses every socket but `AF_UNIX` (contract sections 1 and 8.3).

## 7. Enforcement posture

shell-con's claims are behaviours, held by perturbation-verified tests (apex section
11): each layer of contract section 8.3 is watched to fail when the layer is dropped,
the kill and wait of section 3 when the kill is dropped, and the write's atomicity when
the rename is replaced. Its edges are a compile-time fact, held by its manifest test.
The kernel's facts the contract cites (the Landlock ABI, the project quota, the mount
locks) are measured on the test machine in the shell-con act's live session, never
assumed.

## 8. Open cells

The contract's section 10 carries it, and this charter rides it rather than opening a
twin:

- **A memory controller** on shell-con's cgroups.

`weaver-shell-con-amendment` answers it, and the answer is not built yet. **The folder
across loads** is closed: it is saved to the store and laid again at a load
(`weaver-shell-con-Spec` sections 5 and 11).

## 9. Edits owed

None outside this act. `weaver-gate-shell-con-contract` section 14 names every document
shell-con changes, and R2 (#862) landed them.

## 10. Children

`weaver-shell-con-Spec`, beside this charter.
`weaver-shell-con-amendment`, beside it.
