# The agent's boundary

**Status: a stub, holding notes until the documentation pass (issue #67).** Written
2026-10-03 from the operator's rulings of 2026-10-02 and 2026-10-03.

## What the boundary is

The boundary is who and what may reach the agent from outside. It is distinct from the
agent's constitution, which is what shapes what happens inside it: the model, the system
prompt, the state-management settings, the elections and the save point it came from.

- **The constitution** lives in the declaration and at the top of the trace, on the load
  event, and it is part of the deployment tuple.
- **The boundary** lives in the agent's root and in admin's log. It is separate from the
  constitution, so changing who may reach the agent does not make it a different agent.
- **The boundary must be declared.** It is explicit and visible, so it never fails
  silently: a missing or malformed piece of it (an account, a group, the territory's
  owner and mode, the agent's root) refuses by name, and nothing is ever admitted
  because a piece was absent.

## Notes to expand

- **One agent, not a fungible instance.** A WeaverAgent is built as itself, with its own
  identity, state, trace and trust, even when several share a box (#63's rationale).
- **The agent's OS identity:** its users, groups, territory and modes.
- **The gate's allow-list:** today it sits in the declaration, where admitting a
  connector moves the digest. It is proposed to move to the root as boundary (#61).
- **The door admin offers a connector** (#50). The agent's fixed `weaver-admin`
  command lines, run through a strict sudo rule that names the weaver-admin account,
  under which the service `weaver-admin-service` runs them for admin-con, taking nothing
  from the caller, the cause recorded being the uid sudo reports
  (weaver-admin-operator-contract section 8). Admin listens on no socket of its own, and
  its start step binds none: it connects to the service's socket for the record's
  intake and hands that connection to the worker (weaver-admin-Spec section 5). A load
  moves the agent into its own scope, so the service's containment ending does not kill
  the agent's processes, though the service's end ends each loaded run, whose record it
  holds (weaver-admin-Spec sections 2 and 6.1, weaver-admin-operator-contract section
  8.5.5).
- **Trace custody:** the trace is no file on the agent's machine. The worker writes its
  record into the intake and reads back only two flow lines, so the agent cannot read
  its record, and the custody is the service's process boundary and its account
  (weaver-admin-Spec section 5).
- **The box's accounts:** three system accounts per box, `weaver-gatecon` for gate-con,
  `weaver-admincon` for admin-con and `weaver-admin` for the service, on the operator's
  rulings of 2026-11-10 and 2026-11-26. None reaches another's door, and admin-con holds
  no group of an agent's (weaver-gate-world-contract section 1, weaver-admin-Spec
  section 2).
- **The operator's directory and the `operator` uid** (#57).
- **Host tools and OS-level grants** made by the operator (#22).
