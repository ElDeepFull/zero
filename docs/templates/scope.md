# Scope Template

File path: `docs/scope/scope.md` (or `docs/scope/index.md` + `docs/scope/<epic>.md` for large products)

---

# Scope: <Product name>

<One or two plain sentences: what the product is and who it serves.>

**Build approach:** <Tracer Bullet | Skateboard | Facade | Journey> (<one-line principle>)
**Workflow:** <Prototype | Alpha | Beta | GA> (<what runs after develop>)

> These are recommendations to keep your build orderly, not requirements. Skip anything that does not fit. You decide when a feature is `done`.

## At a glance

| # | Feature | Phase | Status |
|---|---------|-------|--------|
| 1 | Stack & architecture | Foundation | planned |
| 2 | Coding standards & tooling | Foundation | planned |
| 3 | Data model | Foundation | planned |
| 4 | Design system & UI foundation | Foundation | planned |
| 5 | Core feature (Slice 1) | Slice 1 | planned |
| 6 | Next feature (Slice 2) | Slice 2 | planned |
| … | … | … | … |

## Foundations

### 1. Stack & architecture
Decide the stack and scaffold a runnable project so every later slice builds on real structure.
**Done when:** the stack is recorded in a spec and the empty scaffold boots locally and passes build.
- [ ] Decide the stack (spec): `/architect stack & architecture`
- [ ] Scaffold from the decision: `/develop stack & architecture`
- [ ] Smoke-check it runs: `/test`
Spec <NNNN> · code in `./`

### 2. Coding standards & tooling
Capture conventions, then install lint, format, and pre-commit enforcement from the real scaffolded project.
**Done when:** root `AGENTS.md` reflects the real stack, and lint/format/pre-commit run clean.
- [ ] Capture conventions + tooling choices: `/audit`
- [ ] Install the tooling: `/develop tooling`
- [ ] Check it runs clean: `/test`

### 3. Data model
Core entities every feature builds on: <entities>.
**Done when:** entities and relationships support later slices without a breaking migration.
- [ ] Design it (spec): `/architect data model`
- [ ] Build it: `/develop data model`
   - [ ] Schema + constraints: tables, keys, unique/check, cascades
   - [ ] Row-level security: per-table policies + helpers
   - [ ] Apply migration, confirm live, generate types
- [ ] Verify it: `/check verify data model`
- [ ] Test it: `/test data model`
Spec <NNNN> · code (filled by develop)

### 4. Design system & UI foundation
Visual language, layout primitives, and base components so the flows feel cohesive and accessible.
**Done when:** `design.md` covers type/color/spacing/components, and base components handle focus and keyboard.
- [ ] Design it (spec): `/architect design system & UI foundation`

## Slice 1: <Slice name>

### 5. <Feature name>
<One sentence: what this slice delivers. Walking skeleton.>
**Done when:** <observable outcome, testable>.
- [ ] Design it (spec): `/architect <feature name>`

## Slice 2: <Slice name>

### 6. <Feature name>
<One sentence.>
**Done when:** <observable outcome>.
- [ ] Design it (spec): `/architect <feature name>`

## Deferred
Out of scope for the current build pass, kept so the plan stays honest.
- **<Feature>**: <description> · needs a decision
- **<Feature>**: <description> · needs a decision · GA

## Legend

**The decision box.** Every feature carries exactly one, the sub-task whose label ends with `(spec)`. Its wording varies (`Design it (spec)` normally, `Decide the stack (spec)` on Stack & architecture). Skills locate it by that `(spec)` suffix.

**Feature lifecycle**:

| State | Set by | The feature shows |
|---|---|---|
| `planned` · needs a decision | scope | one box: `Design it (spec): /architect <feature>` |
| `in-progress` (designed) | **architect at spec capture** | `Design it` ticked; spec linked; `Build it: /develop <feature>` + **2-5 milestones**; tier's closing boxes (`Verify it` Alpha+, `Test it` Beta+, `Review it` + `Document it` GA); follow-ups enrolled |
| `in-progress` (building) | develop | milestone sub-boxes tick one by one; code pointer filled |
| `in-progress` (verified) | check verify | `Build it` + milestones ticked; `Verify it` ticked |
| `done` | **you, when you decide** | boxes you ran ticked, skipped ones marked skipped; tier's last stage suggested point to call done; sync captures conventions |

- **Next step** = first unticked box (always a command or tracked milestone)
- **needs a decision** = run `/architect` first; otherwise straight to `/develop` (or `/audit` for standards & tooling). Tag drops once spec captured.
- **Atomic build tasks live in the spec's `## Build plan`, not here** — scope carries only milestone rollup.
- **Status**: `planned` → `in-progress` → `done`, plus `existing` (pre-workflow) and `dropped` (de-scoped, kept for history).
- **Approach tag** beside heading (e.g. `· Facade`) overrides project default for that feature.
- **Workflow tier tag** beside heading (e.g. `· GA`, `· Prototype`) sets that feature's rigor.
- **Pointer line** (`spec <n> · code in <path>`): spec link added by architect, code path by develop.

## Brownfield enrollment

Already built features enrolled **for context**, above planned ones, with status `existing` (complete, no task list) or `in-progress` (partial, finish via develop), each with a code pointer. Also appear in At a glance table.

```markdown
### A. Auth · existing
Pre-workflow auth: sign in, sessions, reset. code in `src/auth/`

### B. Product catalog · in-progress
Partial catalog; finish remaining pieces via develop. code in `src/catalog/`
```

`existing` ≠ `done`: predates workflow, so develop and sync leave it alone.

## Large product: epic split

When `scope.md` outgrows comfortable scan (~12+ features across distinct areas), split by epic:
- Rename `scope.md` → `docs/scope/index.md` (At a glance across all epics + 1-line rollup per epic linking its file)
- Move each area's feature sections into `docs/scope/<epic>.md`
- Promote **on demand**; don't split early. File names semantic (`scope.md` / `index.md` / `<epic>.md`), never numbered.
- Monorepo: each workspace gets `docs/scope/<workspace>/` same way, top-level `docs/scope/index.md` maps workspaces.

## Completion report block

Lead with what the pass produced and the first step; approach, tier, full list in scope file itself.

```
## /scope <plan | replan | add> · <product, one line>

**<N> features planned (<M> already on scope, <K> deferred), build approach <name>, workflow <tier>.**
Next: /clear, then <first unticked box, usually `/architect <first feature>`, or `/audit` if brownfield has no root AGENTS.md>
Heads up: <feature bumped to higher tier, a `needs a decision` foundation, or genuine risk>   (omit if none)
Scope written to <docs/scope/scope.md>.
```

**Context hygiene:** scope, specs, and `AGENTS.md` are durable state → handoff through files, not chat. Advise `/clear` between units (after scope, after each architect, between features). On Claude Code use `/clear` / `/compact`; use your agent's fresh session equivalent elsewhere.