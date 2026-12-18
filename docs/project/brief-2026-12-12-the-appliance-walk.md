# Brief: the appliance's setup walk moves into this repository

Written 2026-12-12 for the act's first pull request, P1. The second, P2, adds the walk's
step that lays the agent after Weaver Web's Confirm, and has its own brief.

## Why

The appliance's console setup walk, `weaver-setup`, lives in a local repository with no
remote, and nothing reviews it. By the operator's ruling of 2026-11-25 the setup script
lives in this repository for now. On 2026-12-12 the operator approved its missing step:
after the pairing, it waits for Weaver Web's Confirm, reads the confirmed choices, and runs
`deploy/create-agent.sh`. That step changes the walk, so the walk first moves here as it
stands, where review reaches it.

## What moves, to `deploy/appliance/`

- `walk/`: the walk (`weaver-setup`), its three readers, the prompt, the address issue
  and its two units, and its settings.
- `make/`: `check-parts`, `seal`, `finish` and `finish-copy`, which make and check an
  appliance.
- `tests/`: `test-walk.sh`, `perturb-walk.sh`, `test-make.sh`, `perturb-make.sh` and the
  survey fixture.
- `transcripts/`: what `test-walk.sh` prints for each case. A run given no folder compares
  its own with them by `diff -r`, and any difference fails it.
- `README.md`.

A subfolder of `deploy/` keeps the walk out of `deploy/test_plans.py`'s sweeps of
`deploy/*.sh` and `deploy/*.py`, whose rules govern this repository's deploy scripts. The
walk's own four suites judge it.

## What does not move

- **The connectors' three units** (`weaver-web-admin-con@.service`,
  `weaver-web-gate-con@.path`, `weaver-web-gate-con@.service`) are WeaverWeb's, rendered
  from its templates, and this repository never carries a connector's part.
- **The appliance's making documents**, which describe how an appliance is made and
  hardened, stay with the making.

## What changes

1. **`check-parts` I6** compared the laid units with this folder's copies. It now compares
   them with the folder `WEAVER_WEB_UNITS` names, and reads I6 as missing where none is
   named. `finish-copy` names that folder to the unit that reads the parts, and carries it
   into the job's run folder beside `make/` and `walk/`.
2. **The suites** lay stand-in units. Four perturbations of the admin-con unit's own text,
   and the half of one test-walk check that read that text, leave with the unit: they test
   WeaverWeb's file. Two perturbations cover the new refusal and the units' copy.
3. **Words**: process words become plain dates and rulings, and references to the making
   documents become plain words. Every change is in the pull request's table.

## The proof

The four suites run at the walk's last commit and again from `deploy/appliance/`. Every
count matches, except the deltas item 2 names, and `test-walk.sh`'s transcripts are
identical, by the suite's own comparison.

## Not in this act

The new step, its Weaver Web ask (a `laid` stage for the setup report), and the three
rulings it waits on. No behaviour of the walk changes here.
