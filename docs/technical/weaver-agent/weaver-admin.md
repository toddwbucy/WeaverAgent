---
title: weaver-admin
summary: lifecycle authorization, boundary verification, and custody of the sink
version: v0.1
date: 2026-08-24
commit: unreleased
parent: WeaverTools Technical Documentation
---

# weaver-admin

**Status:** technical documentation. Describes, decides nothing.

**Rough draft, first pass.**

The code described here is unreleased and is scheduled for release in the first
quarter of 2027.

## What it is

**One agent's lifecycle driver and management plane, run by the operator with
root.** One crate, one agent, and a constituent organ of that agent - its
management plane, beside the gate as its data plane. Managing several agents
belongs to WeaverWeb or a separate application, not here. Two facts put
lifecycle here: an engine cannot drive the early steps of its own creation,
because the worker spawn runs before the engine exists at all - and the acts a
verb performs, starting a worker under another identity, opening a sink the
agent could not, are root's acts, belonging to the one seat that holds root.

It is not a daemon, and a reader expecting one should spend that assumption
here. The crate is an invocation rather than a resident: it runs
when the operator runs a verb, exits when the verb answers, and holds nothing
between verbs. What persists across invocations is what the filesystem and the
kernel already hold: a running worker holds a lock the kernel releases at its death.
Since 2026-10-03 (#50) no init system stands in the agent's lifetime: the agent starts
like an appliance, and supervision belongs to whoever packages and deploys it.

**It verifies the agent's boundary and authors none of it.** The regulation
model rests on the agent being an operating-system user whose reach the kernel
bounds, and that model has a writer - the operator, by whatever means their
site already admits a principal. Creating an agent is not creating a user:
admitting a principal is administrator authority over the operating system's
own trust model, and a program that took it would be raising a second trust
model above the one it claims to inherit. So the program ships a check rather
than a constructor, and the cost is stated rather than glossed - a boundary
that passes verification is the operator's artifact, and the charter defends a
property it only confirms.

## What it owns

**Authorization of lifecycle intent.** Whether this operator may run this verb
against this agent - settled before anything is touched, the agent named as a
name rather than a path and admitted by its own root-owned configuration root
existing, and a refusal leaving the system exactly as it found it. The kernel
admits the invocation as root, and a delegated caller, WeaverWeb's admin-con,
reaches it only through the service `weaver-admin-service` and a strict sudo
rule the operator installs: the agent's fixed command lines for the weaver-admin
account, nothing taken from the caller, the cause recorded being the uid sudo
reports (#50, and the operator's rulings of 2026-11-26).

**Verification of the boundary.** The identity resolves, the home directory
exists with the ownership and modes a load requires, and the agent's
territory is owned by root or the admin principal and not searchable by the
agent's identity. A weaver-admin service that does not open the record's
intake refuses the load `DescriptorsUnusable` before any process forks. Any
failure refuses the load, and nothing is repaired - a verb that found a
boundary missing does not build one.

**Validation of the declaration, before a process exists.** A file that is
absent, missing a required field, or leaving the model binding's artifact unnamed
fails at the cheapest possible moment, and whether the artifact resolves is the
SPU's to answer at admission.

**Custody of the sink.** The invocation opens the record's intake, a connection to
the weaver-admin service that the service admits for root alone, and passes the
descriptor to the worker - so the worker writes a stream it could not have opened for
itself, and reads back only the service's flow lines (weaver-admin-Spec section 5). A passed descriptor is a
capability: it installs against the same open file description with no
permission recheck, which is the whole of the agent's access and is revocable
by closing it.

**A log of its own privileged acts.** A completed rollback or a refused load
whose invocation was interrupted has no reader otherwise, so admin keeps its
own file, as its sole author. **It records acts of the supervisor and never
conduct of the supervised** - the moment it carried a fact about what an agent
did, it would be a second record of the agent with a second author, which is
the arrangement the record's single writer exists to prevent. It is the
agent's own, one log per agent, owned by root, and the agent's identity is
excluded twice over - neither owner nor group, and the directory withholds the
search bit.

## Seams

**One internal seam, to the engine** - the coordination socket, which the
engine binds inward inside its own sandbox and which admits root alone. **And
one external contract**, the operator surface: the invocation itself - a verb and
an agent name in, a typed answer or a typed refusal out, the exit status
agreeing - and the sink, the record's intake on the weaver-admin service's socket. The
init-system contract retired when the
agent left systemd on 2026-10-03. Both are on [the contracts page](../contracts.md).

## How it works

**A load, in order - and the order is the substance.**

1. **Authorize the intent.** The invocation runs as root or performs nothing,
   so what remains to authorize is the name, and the agent's own
   configuration root existing is its admission.
2. **Validate the declaration.** Before any process exists.
3. **Verify the boundary the operator wrote.** Refuse or proceed - never
   repair.
4. **Resolve the session.** Which session is being loaded is admin's decision - the
   engine is structurally unable to make it, never learning a path.
5. **Run the start step**, root's act since 2026-10-03 (#50): under the invocation
   lock, take the run lock before forking anything, make the agent's runtime directory,
   open the record's intake to the weaver-admin service as root (weaver-admin-Spec
   section 5), stand the state member, and start the worker in its own session under
   the agent's account, every child inheriting the run lock, so the agent runs while
   either holds it. The worker
   starts bare of the sink, and its first act is to bind the coordination socket in
   its runtime directory.
6. **Dial the channel, direct enter, receive the aggregate.** The directive
   carries the session identity, the run reference minted for this load, the
   binding's kind, the trace descriptor, the model binding, and - where the
   kind declares one - the gate instruction. The engine fans it out, and the
   transition publishes only after every component the binding declares has
   confirmed. A refusal names
   where the fan-out stopped, so rollback undoes what admin's own acts built
   without asking a second question.

**The stop is one bit and no work.** The operator's intent to stop crosses the
seam, the abort itself is the engine's, and the agent returns to loaded and
idle. Unload waits on rest rather than racing it. Closing a session is load,
stop, unload - the close is content, and the engine authors content, so the
agent must be standing for its session to be closed.

**The agent has no path to its own supervisor, structurally and twice.** The
coordination channel refuses every principal that is not root at the
credential check, so an elected tool at the agent's identity reaches a refusal
rather than a supervisor. And admin's code is never linked into the worker's
address space, so no build exists in which the worker contains supervisory
code a bug or a tool could reach - which is what stops the shortcut where
someone adds a repair path to the worker because the function was already
compiled in.

## What it refuses

**The turn, in any part.** No prompt, turn, task, or run enters through this
crate. The line is stated in its live form because the operator surface is
where it will be tested: reporting state and driving a verb are in bounds -
carrying a prompt to a loaded agent is out, however convenient a menu makes
it.

**Provisioning, in every part.** It creates no principal, changes no
ownership, and edits no account.

**Authoring any part of the record.** Its own first contact is recorded by the
engine as the opening line of the session's first run, not by an entry of its
own.

**Reading the stream as content.** Custody is not comprehension - parsing
events is the operator's tooling's business on the other side of the sink, and
admin interprets nothing in either direction.

**Reasoning about the device.** The decoder's component admits, holds, and
releases - a conflict is discovered at admission, refused there, and the
refusal travels back inside the enter aggregate. Admin arbitrates no hardware
at any point.

**Network ingress.** There is none, here or anywhere in the program. A verb
arrives as a command line run on the host, never over a socket. Admin listens on
no socket of its own, and its start step binds none: the record's intake is a
connection to the weaver-admin service's local socket, which binds no port - and a
network-attached surface on the admin side would be the
first thing in the architecture arguing against the kernel bounding reach.

**Repair.** Admin repairs nothing, adjudicates nothing, and calls nothing
good, over any artifact it touches.

## What is not built

- **The log's format and retention.** Deferred on stated grounds: a format
  decided before a rollback has run is a format decided from no measurement.
  The artifact is named regardless, so the privileged half of the lifecycle
  is not invisible to the map while its shape waits.
- **What cues the session close.** The close requires the agent standing, and
  what cues the authoring inside that window is an open cell, deliberately
  unclosed by wording.
