# Develop: build flow (Steps 1-4, after the Step 0 spec gate passes)

Read this once the Step 0 gate in `SKILL.md` clears. Tracks are additive: a feature can be UI, Logical, or both (and may also carry a tooling sub task); classify in Step 1 and run each part.

Guide paths below are relative to the develop skill folder (the parent of `flow/`).

### Step 1: Classify the track

| Signals | Track |
|---|---|
| "page", "component", "screen", "layout", "ui"; a screenshot is attached; visual work against `design.md` | **UI** → `ui-guide.md` |
| "api", "endpoint", "service", "functionality", "logic", "data", "job", "webhook", "integration" | **Logical** → `logical-guide.md` |
| Both present (e.g. "auth": pages + session logic) | **Both**: run each track for its part |

If genuinely ambiguous, it is asked in the `SKILL.md` Step 0 round: "Is this the UI, the logic behind it, or both?"

### Step 2: Load the decision and conventions (both tracks)

Read:
1. **The governing spec** (feature's `spec` pointer, or Step 0), build spec sections only: `## Requirements` (user stories + IDed acceptance criteria `AC-1…`; the contract, and the source of the Step 4 verify steps), `## Decision`, the design/spec section (`## Feature design` / `## Proposed stack` / spec table), `## Build plan` (ordered tasks tagged "satisfies AC-N"; the data model migration sized to the feature), `## Consequences` (constraints). Skip `## Context`, `## Options considered`, `## Rationale` (decision history, not build input) unless a constraint needs the reasoning. Umbrella `index.md` → read the index (decision, the `## Structure` child map, any cross child contract), then only the child spec(s) this sub task touches (never all), build spec sections only. Never read the spec's `rationale.md` for a build. **Check the `Status`** (single file, or umbrella `index.md`; children carry none): `Proposed` → normal (agreed, not yet built; `Accepted` means shipped): build it and advance to `In Progress` (Step 3). Pause to confirm only for a clearly unconfirmed draft (no scope link) or an unratified standalone decision spec. `Superseded` → use the superseding spec; `Assumed` → expected on a resumed build (Step 0 escape hatch): build against the recorded assumption and carry the ratify reminder into Step 4.
2. **The nearest `AGENTS.md`** to the target code area. It carries decisions synced from earlier features: don't ask again what's settled.
3. **`design.md`** (UI track only): the visual source of truth.
4. **The build approach**, precedence: the feature's scope row `Approach` override if declared, else the project default in root `AGENTS.md`, else the scope file's header. Strategies: vertical end to end slice, thinnest usable whole, UI shell first prototype wired later, full user journey per phase. Governs *how you assemble* the slice in Step 3, not *what* it contains (the spec fixes that). None recorded → default to a coherent end to end slice, every layer the feature spans (data → logic → interface → UI).
5. **Tool skills**: the spec's `## Decision` **Implementation skills** field names them (e.g. an ORM, an auth library); `AGENTS.md`'s `## Agent skills` section lists what's installed, one bullet per skill with its location. Open the `SKILL.md` of each one materially governing the code you're about to write and follow its conventions. On demand only: just the skills this sub task touches, not all. Unreadable → build from the spec plus knowledge, note it.
6. **Acceptance tests** (`/test first`): a test file whose first line is `acceptance: <this spec's path>` is the build target (Step 3). None while `Write the tests first` is unticked → mark it skipped, build on.

**Monorepo: work inside the target workspace.** Workspaces config or `apps/*`/`packages/*` manifests → identify the feature's workspace (code pointer, or task path) and operate there: its nested `AGENTS.md` and `design.md`, its `package.json`/stack, write into its tree, run its commands (`dev`/`build`/`test`, scoped to that workspace, e.g. `<pkgmgr> --filter <workspace> …` or the monorepo task runner's filtered command). The checks before you start apply to that workspace; its scope is `docs/scope/<workspace>/`.

**Precedence on conflict:** the spec wins for the feature it governs (a feature specific override beats the project default); `AGENTS.md` is the general convention. Flag the conflict ("spec <NNNN> diverges from `AGENTS.md` on X, `/sync` should reconcile") rather than silently picking. spec silent on a point → `AGENTS.md` governs.

**Spec completeness check (before any code, not partway).** Two passes:

1. **Sections present:** logical → data model, API surface, security model, key invariants; UI → screens and their states. Missing or placeholder → ask (panel below).
2. **Input coverage:** the Step 0 input coverage test, now against the full spec (including its **Value sourcing** table). A required value with no named source is a load bearing gap; never invent the source.

A gap → ask, in the `SKILL.md` Step 0 round. Options depend on whether it is **load bearing** (data model, API surface, security model, provider, feature behavior, or an unnamed source for a required value) or a **local detail** the spec already governs (pagination size, sort order, label):

- **question**: "The spec for this is missing `<section>`. How do you want to proceed?"
- **header**: "spec gap"
- **Load bearing** → `Update the spec first` (recommended: paste ready `/architect <feature>: fill in <section>`) · `Tell me the answer now` (persist it before building, below). Never `Use your best judgment` here.
- **Local detail** → the above two, plus `Use your best judgment` (proceed on a stated assumption, surfaced in the report). Local only, never the load bearing list.

**Persist a load bearing answer before building** (`Tell me the answer now`), so a known decision never stays only in chat: deliberated spec (`Proposed`/`In Progress`/`Accepted`) → `/develop` can't write its content, route to `/architect <feature>: fill in <section>` and resume. Already `Assumed` → append to its `## Assumption built on` (the one write `/develop` owns), then build. No spec (you passed Step 0 as "no real decision") → a decision is owed after all: back to the Step 0 panel (`Architect it first`, or `Build now, record it as an assumed spec` folding this answer in).

### Step 2.5: Explore before building (isolate the reading)

Skip it for a tiny change in a known file, or when context is light. Run it when the reading would bloat the main context (large repo or monorepo, many files, unfamiliar area): a read only exploration subagent (Claude Code: `scout`, which pins a low cost model; else Cursor `Explore`, Antigravity `research`, Codex `spawn_agent`, a plain subagent set to a low cost model, or inline). Tools `Read`/`Grep`/`Glob` only. Brief: workspace, exact sub task, the spec's key interfaces. It returns a compact map (~1 to 2k tokens): files to create or edit, patterns to match (`file:line`), helpers to reuse, gotchas; never file contents. Deciding and writing stay on the main thread.

**Large repos & monorepos:** hold the Step 0 read scope, one sub task per run, build inline.

### Step 2.6: Doc check (only when needed): offload current usage lookups to a web subagent

Only when you need the current usage of a tool the spec already decided (fast moving or new) and doubt your knowledge; on a stable stack the typecheck/build/lint loop catches a stale API. Look up *how* to use the decided tool, never *whether* (`/architect`'s job); docs showing it can't work → the "spec is wrong" path (Step 3), never a silent swap. Never a refetch of the spec's reference links.

**How:** a read only web subagent (Claude Code: `researcher`, which pins a low cost model; else your agent's web tool on a low cost model, never the session model), briefed with the spec's exact tools and versions and the one question. It returns a compact usage summary (call, config, version notes, gotchas), never raw pages. No web capability → build from knowledge, note the assumption.

### Step 3: Resume check, then build

**Task source.** Governing spec → its `## Build plan` is the atomic checklist (tasks tagged with their AC; the data model migration sized to the feature, one or sliced per slice): build from it and tick progress there, the resume trail. The scope carries only the milestone rollup under the feature's `Build it: /develop <feature>` box (2 to 5 sub items), updated per Step 4; `Verify it` and `Test it` belong to `/check verify` and `/test`. No spec → the scope checkboxes are the tasks.

**Build the coherent slice the approach calls for; don't silently skip surface.** Assemble per the Step 2 approach and let it visibly shape the slice (none recorded → the Step 2 end to end default). Cross check the task list against `## Requirements` (`AC-1…`) and the spec's API/UI surface before building: required but uncovered → flag it and add the task. Every `AC-N` is satisfied by a task you build, or explicitly deferred with the engineer's agreement.

**Acceptance tests are the target, not yours to change.** Run them first (expect red) and after each milestone; the build lands when they pass. Never edit, skip or weaken one, nor special case code for it. One looks wrong (contradicts the spec, pins what it never named) → load bearing surprise: stop and ask, showing the expectation: `Fix the test as shown` · `Spec is wrong: /architect <feature>: <what>` · `Test is right, keep building`. **TDD per task** only on request (`/develop <feature> tdd`, or `AGENTS.md`): pure logic tasks go red, green, refactor.

**Resume first; never rebuild what's done.** Use the Step 0 scope file only (the workspace's, in a monorepo). Status **`existing`** (shipped) or **`dropped`** (dropped from scope) → not active: don't build it automatically; say it's marked `<status>` and confirm reviving/modifying (a new task, possibly needing a spec). Else find the first unchecked `[ ]` in the spec's `## Build plan` (or the scope checkboxes, no spec); `[x]` tasks are already built, don't redo them. **An unchecked mockup task (`Mockup: …`, or legacy `Maquette : …`) is not a mockup to make**: it was made and validated during `/architect`. List the engineer's published mockups first (Claude Code: the Artifact tool's list) and find it by title; found → tick the task, add its `Reference mockup` line to the spec (link plus the published version) if missing, and resume at the next task without asking. Create a mockup only when none exists for it. Say where you pick up: "This feature is 4/10 done, resuming at *data integration*." Set the feature's status to `in-progress` (At a glance table and heading); a governing spec's `**Status**:` line advances `Proposed` → `In Progress` per Artifact ownership (an `Assumed` spec stays `Assumed`). No scope → just build the requested task.

**Every answer the build needs is in hand** (asked in the `SKILL.md` Step 0 round: the Step 2 spec gap answer, UI asset and design direction questions, an ambiguous business rule) before you write code; they need the engineer.

**The build is written inline on the main thread**, never by a subagent, however large. Tracks:

- **UI** → `ui-guide.md`.
- **Logical** → `logical-guide.md`; a very large build goes in ordered chunks, ticking `## Build plan` tasks as each lands and typechecks (`/compact` partway if it runs long).
- **Logical: big rollout of a decided pattern** (e.g. "swap inline inputs across 17 files"), sequenced to stay safe:
  1. **Primitive first**: build the shared thing (helper/module/schema) and confirm it typechecks before touching call sites.
  2. **Apply site by site**: work through the files in turn, applying `<primitive>` per the pattern the spec fixes, preserving exact behavior; tick each as it lands.
  3. **Gate once at the end**: package wide typecheck/lint and `/check verify` after all sites are migrated, not after each. Remove the superseded code only on this green sweep (ALL sites migrated AND typecheck/lint passing).
  4. **Partial progress; don't migrate only halfway**: if you stop before every site is done, keep the old code, leave the feature `in-progress`, report migrated versus pending sites explicitly (which files landed, which remain), and say running `/develop` again resumes the pending sites (idempotent). The old code comes out on the run where the last site lands green.
- **Both** → track order follows the build approach, not a fixed rule. Default (and for an end to end / tracer bullet slice): logical interface first so the UI binds to something real, then UI. Facade (UI shell first): UI on placeholder data first, wire the logical layer after.

**Spec wrong partway through the build → update the spec before patching; never silently diverge.** The spec proves wrong or incomplete partway through the build (e.g. the decided data model can't hold, or an acceptance criterion contradicts the API surface): if building correctly means deviating from the spec, STOP before coding the deviation, route to `/architect` to update or supersede the spec (paste ready `/architect <feature>: <what the spec got wrong>`), resume once the spec reflects reality.

**A data layer build isn't done until its migration is applied and verified**: generate the migration, run it against the target DB, confirm the schema is live (tables/columns/relationships exist; query the DB or its introspection, not just the migration file) before ticking. Generated but unapplied = not done. (`logical-guide.md`, Phase 2.)

**Remove superseded code; old and new must not coexist.** A build that replaces an existing pattern or implementation (a refactor, or an approach swapping rollout) includes the deletion: remove dead functions, unreachable branches, orphaned files, unused imports; verify nothing still references them (search for callers/imports; typecheck/build/lint clean with the old code gone). Old and new side by side = not done. Timing: single site → delete the moment the new code is in and typecheck is green; multi site rollout → per rollout points 3 and 4 above.

**Follow the spec's verify protocol.** If the spec specifies how to verify (common with no test runner, e.g. "`<pkgmgr> -F <pkg> typecheck` must pass after every sub task", or "diff API responses before/after"), run exactly that after each sub task/batch; a sub task isn't done until it passes. Don't assume a test suite exists.

### Step 4: Update the scope and report

- **Only mark what actually landed.** Confirm first: files written, code present and typechecking; data layer task → migration applied and schema confirmed live, not merely generated. Acceptance tests still red → `Build it` stays unticked; report the failing `AC-N`. Interrupted or half done sub task → leave the task unchecked, keep the feature `in-progress`, report exactly what's incomplete and why.
- **Tick atomic tasks in the spec, milestones in the scope** (only what you verified built, only in the Step 0 scope file): each completed `## Build plan` task in the spec; a milestone sub box when its spec tasks are done; the `Build it` box when all milestones are done; fill the pointer line (`code in <path>`). No spec feature → tick its scope checkbox(es) directly. **Closing gate: report what you ticked in each file** (scope boxes + spec tasks/status), or say no scope row matched; never finish silently.
- **`done` is the engineer's call, never yours to gate.** Once it landed and self checked (typecheck/build green; UI rendered if you could; migration applied and schema live), offer: mark it `done` now, or take the suggested next step first (below). No `Verify it`/`Test it` box (a foundation or scaffold feature, a `Prototype` build) → `done` is the natural next move. Set `done` when the engineer says so; record any skipped step as skipped. An `Assumed` governing spec never blocks `done` (`/scope` lists it for ratification). Work you found beyond this feature's `AC-N` never holds `done`: offer to defer it to the scope's `## Deferred` list in one multi select, `Defer` recommended (`from /develop <feature>`).
- **Mirror `done` onto the governing spec.** When the engineer marks the feature `done`, advance the `**Status**:` line `In Progress` → `Accepted`, per Artifact ownership. Whichever skill sets `done` mirrors this; if the engineer runs verify/test after `/develop`, that skill does it instead.
- **Emit verify steps, then place them as the engineer chose in the `SKILL.md` Step 0 round** (`Save to verify.md`, recommended for data, auth, or higher risk features, or `Just show in summary`; never save without that answer). Derive concrete steps from the ACs, specific and each tied to its `AC-N` (e.g. "visit `/signup` → sign up → expect redirect to `/auth/verify-email` → AC-1"). **Also one step per row of the spec's Value sourcing table**, so the behavioral layer exercises each value's source, especially the edge that breaks if it is wrong (vary the input, timezone, locale, currency, or tenant and check the output); this catches a mis sourced value the gate missed.

  On **Save**, write/append `verify.md` beside the spec. Single file spec → promote it to a directory, `docs/specs/NNNN-feature.md` → `docs/specs/NNNN-feature/{index.md, rationale.md, verify.md}` (split the decision record sections Context/Options considered/Rationale/References into `rationale.md`, keep the build spec in `index.md`, never double the name), and repoint the scope feature's `spec` link to the new `…/index.md` path. Directory spec → drop `verify.md` in. Existing `verify.md` → append, don't clobber. Format (so `/check verify` can consume it and `/test` can lock the durable steps):

  ```markdown
  # Verify: <feature> · spec NNNN · updated <date>
  _Steps derived from spec NNNN acceptance criteria. `/check verify` runs these; `/test` locks the durable ones._
  ## UI / manual
  - [ ] <action> → <expected>        → AC-N
  ## Commands
  - [ ] `<command>` → <expected>     → AC-N
  ## Acceptance-criteria coverage
  - AC-1 … covered by step … · AC-2 … · …
  ## Evidence
  <!-- /check verify fills this: one line per behavior, the capture or command, the device, the date. -->
  ```

  Leave the `## Evidence` heading empty: `/check verify` appends to it.
- Relay the track's report (the `## /develop complete` block from `ui-guide.md` and/or `logical-guide.md`).
- **Suggest the next step from the scope, as an option** (e.g. "Suggested next: `/check verify <feature>`, or mark it done and move on, your call."): this feature's **first unticked box**; all boxes ticked → the next feature; no `Verify it`/`Test it` box → none. Never suggest a stage whose box is not on the feature.
  - **No scope at all** (a one off `/develop`) → there are no boxes to read, so infer the tail from the effective tier (feature tier tag, else project `**Workflow:**` default, else the risk of the change): stop after the build for a throwaway change, else point to `/check verify`, and to `/test` and a fresh model `/check review` as the risk rises.
  - `/sync` at merge promotes new area conventions into `AGENTS.md`.

  Always advise `/clear` before the next feature (state lives in files; long sessions cost more even when cached). Suggest `/compact` mid build if this feature runs long.

`/develop` builds; it does not run `/check verify`, `/test`, `/sync`, or `/architect` for you, it points; you decide.
