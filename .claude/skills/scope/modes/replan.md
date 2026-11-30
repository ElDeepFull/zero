# Scope Mode: replan

## Replan (the living rhythm, run after a feature or phase ships)

The default cadence, not rare: run each time a feature or phase lands, keeping the scope matching reality and queueing the next slice. Reconciles in place, surgically, never a new file.

1. Read the whole scope again (single file, or `index.md` + epics; the workspace's in a monorepo) and the code/specs for what just shipped.
2. Reconcile what shipped: list features that look complete (from code/spec, don't stamp) and ask once, multi select, which to mark `done`; tick nothing unconfirmed; leave rows `/develop`/`/sync` already advanced. A feature on an `Assumed` spec keeps its `assumed decision (spec NNNN)` note; reconcile its status from what shipped.
2a. Surface assumed decisions in the readout and report: for each feature with an `Assumed` spec, list it as "built, awaiting ratification (spec NNNN)" and point to `/architect <feature>`; the flag never blocks `done`.
3. Promote the `## Deferred` items other skills appended (`from /<skill>`): ask once which become rows. Enroll needs surfaced during the build: read shipped features' spec `## Consequences` and `## Follow-up` sections; a follow-up (e.g. "add rate limiting") not yet a scope row becomes a new `planned` row with intent, tier, `Needs spec?`; the scope grows from real build feedback.
4. Reprioritize / reorder: sequence `Order` again, adjust `Phasing` for work not yet built; foundations stay first; work dropped from scope → `dropped`. Risk profile clearly shifted (e.g. payments or auth added) → recommend the `**Workflow:**` default again (plan Step 5b).
5. Queue the next slice: which feature(s) are next (lowest `Order` `planned` rows), each `Needs spec: yes` (→ `/architect` next) or `no` (→ `/develop`).
6. Report via the completion block (mode: replan).
