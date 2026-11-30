# Engineering Workflow — DSH Native

**Durable state lives in files:** `docs/scope/`, `docs/specs/`, `AGENTS.md`, `design.md` — not in chat. Survives sessions, works for a team.

---

## The Loop

```
idea → scope → architect → develop → check verify → test → check review → document → sync
                          ↑              ↑
                          └──── debug ───┘ (anytime something breaks)
```

Run only what a change needs. Skip freely. **You decide when `done`.**

---

## Phase 0: scope — Plan what to build

**When**: New product, next slice, or replan.
**Input**: Idea (1-2 sentences).
**Output**: `docs/scope/scope.md` (or `index.md` + `<epic>.md`)

### Steps
1. **Enroll existing** (brownfield): what's already built → `existing` / `in-progress` with code pointers
2. **Group into phases**: Foundations → Slice 1 → Slice 2 → Deferred
3. **Each feature gets**:
   - 1-2 line **intent**
   - **Done when:** (acceptance criteria seeds)
   - **One decision box**: `Design it (spec): /architect <feature>` (or `Decide the stack (spec)`)
4. **Set project defaults**:
   - **Build approach**: `Tracer Bullet` (thin end-to-end thread first) | `Skateboard` (thinnest usable whole) | `Facade` (UI shell first) | `Journey` (complete one user path)
   - **Workflow tier**: `Prototype` (just develop) | `Alpha` (+ check verify) | `Beta` (+ test) | `GA` (+ check review + document)
5. **Write At a glance table** (quick scan)

### Template
`docs/templates/scope.md`

### Key rules
- Atomic tasks stay in **spec's `## Build plan`** — scope only has milestone rollup (2-5 boxes)
- `needs a decision` tag = run architect first; drops once spec captured
- Feature can override approach/tier via tag: `· Facade` `· GA`

---

## Phase 1: audit — Seed AGENTS.md

**When**: Brownfield first, or greenfield after scaffold.
**Input**: Real project (source tree, configs, package.json, etc.)
**Output**: Root `AGENTS.md` + nested `<area>/AGENTS.md`

### What AGENTS.md contains
- **Stack**: language, framework, DB, auth, hosting, observability
- **Commands**: build, test, lint, dev, migrate
- **Conventions**: naming, file structure, error handling, logging, auth patterns
- **Agent skills**: installed skills + what they govern (bullet per skill)

> `/sync` keeps it current after changes.

---

## Phase 2: architect — Decide & write spec

**When**: A load-bearing decision is unmade (stack, data model, API, auth, cross-cutting pattern) OR develop says a decision is owed.
**Input**: Feature topic + linked scope row (if any)
**Output**: `docs/specs/NNNN-title.md` (or directory spec)

### 4 Modes
| Mode | When |
|---|---|
| `FEATURE` | New feature from scratch |
| `ARCHITECTURE` | Stack/foundational choice (greenfield) |
| `ENHANCEMENT` | Improve/replace/scale existing |
| `CROSS-CUTTING` | Standardize pattern across codebase |

### Process
1. **Pre-flight**: git freshness, resolve `SPEC_DIR`, read `AGENTS.md`, find linked scope, list existing specs, detect mode
2. **Design conversation** (staged, only for create/supersede):
   - **a. Acceptance criteria** — seed from scope, refine with engineer
   - **b. Data model** — entities, fields, relationships, state machine
   - **c. Stack/tools** — recommend aligned to AGENTS.md stack; web fetch if new tool needed
   - **d. API surface** — endpoints, inputs, outputs, auth, errors
   - **e. Authz/edge cases** — roles, ownership, failure modes
   - **f. Value sourcing** — every produced value names its source (no gaps)
3. **Write spec** (main thread):
   - Read templates: `spec.md` + mode-specific sections
   - Render all sections (Summary, Context, Requirements, Options, Decision, Feature design/Proposed stack, Build plan, Consequences, Follow-up, References)
4. **Post-write**: self-check, engineer confirmation, status ratification, link to scope row

### Key rules
- **Engineer decides, AI recommends**: every RECOMMEND = pick + 1-line why + runner-up; never neutral menu
- **Stack-aligned**: reuse what project has (BaaS, ORM, provider); note better option as Follow-up
- **Community skills via AGENTS.md** — not hardcoded
- **Assumed spec**: develop may create `Assumed` spec when building before decision; architect ratifies (fill real content → `Accepted`) or supersedes (wrong assumption)

### Template
`docs/templates/spec.md`

---

## Phase 3: develop — Build from spec

**When**: Spec exists (`Proposed` or `Assumed`).
**Input**: Spec + linked scope feature
**Output**: Code changes + updated scope milestones + code pointer

### Process
1. **Read spec** (build spec sections only: Requirements, Decision, Feature design/Proposed stack, Build plan, Consequences)
2. **Gate check**: if a build task needs an undecided value → stop, route to architect (or engineer overrides → creates `Assumed` spec)
3. **Execute build plan** in order (respects build approach: Tracer Bullet, Skateboard, Facade, Journey)
4. **Run migrations**, generate types, update scope milestones (tick sub-boxes), write code pointer

### Key rules
- Never invents undecided values — either in spec or escalates
- Advances spec status: `Proposed` → `In Progress` → `Accepted` (on scope `done`)
- Creates `Assumed` spec only on explicit engineer override

---

## Phase 4: check verify — Run the real app

**When**: After develop (Alpha+ tier).
**Input**: Spec + running app
**Output**: Pass/fail per AC + evidence

### Process
1. Start app (dev server, docker, etc.)
2. For each **AC-N** in spec's `## Requirements`:
   - Execute the observable scenario
   - Record: pass/fail + evidence (screenshot, log, curl output)
3. Report: all ACs met? gaps? regressions?

### Key rules
- Tests **behavior**, not implementation
- Reports to engineer — never auto-fixes
- Skippable (but recorded as skipped)

---

## Phase 5: test — Write test suite

**When**: After check verify (Beta+ tier).
**Input**: Uncommitted changes + spec ACs
**Output**: Test files in project's test dirs

### Process
1. Detect test framework (from AGENTS.md or project config)
2. Write **senior-level** tests covering:
   - Happy path per AC
   - Failure cases (concurrency, timeout, invalid state)
   - Auth/permission boundaries
   - Critical invariants
3. Save framework choice for future runs

### Key rules
- Monorepo: resolves framework per package
- Tests are **durable** — survive sessions, run in CI

---

## Phase 6: check review — Senior code review

**When**: Before PR (GA tier).
**Input**: Diff + spec + AGENTS.md
**Output**: `docs/reviews/NNNN-title.md`

### Process
1. Fresh model reads the diff (not the author's context)
2. Checks:
   - Spec compliance (every AC addressed?)
   - Correctness, security, performance, maintainability
   - Convention adherence (AGENTS.md)
   - Test coverage gaps
3. Reports findings with severity — engineer decides fixes

### Key rules
- Different model than author (cross-model)
- Reports, never auto-fixes
- Findings surfaced honestly

---

## Phase 7: document — Write human-facing prose

**When**: Change is done.
**Input**: Real diff + spec + scope
**Output**: PR body, CHANGELOG.md, `docs/releases/`, `docs/postmortems/`

### Process
1. Read the actual diff (not the plan)
2. Write:
   - **PR body**: what changed, why, how to verify
   - **Changelog**: user-facing changes grouped by type
   - **Release note** (if release): narrative + migration steps
   - **Postmortem** (if incident): timeline, root cause, action items

### Key rules
- From **real diff**, not intent
- Skippable but recorded

---

## Phase 8: sync — Reconcile state

**When**: Last step before merge.
**Input**: Repo state
**Output**: Updated `AGENTS.md`, scope statuses, spec statuses

### Process
1. Update root + nested `AGENTS.md` (stack, commands, conventions, skills)
2. Reconcile scope: feature statuses, code pointers, tier tags
3. Reconcile specs: statuses mirror feature lifecycle
4. Monorepo: reconciles target workspace only

---

## Phase D: debug — Root cause loop

**When**: Anytime something fails, throws, behaves wrong.
**Input**: Symptom (error, failing test, wrong behavior)
**Output**: Fix + regression test (handed to test)

### Process
1. **Reproduce** reliably (minimal test case)
2. **Hypothesize** causes (ranked by likelihood)
3. **Test hypotheses** (bisect, logs, traces, data inspection)
4. **Identify root cause** (not symptom)
5. **Fix minimally** (address cause, not symptom)
6. **Hand regression test to test** — ensures it never regresses

### Key rules
- Disciplined loop, not random poking
- Regression test = durable artifact

---

## Workflow Tiers (default rigor after develop)

| Tier | Runs after develop | Use for |
|---|---|---|
| `Prototype` | (nothing) | Throwaway, spikes, internal tools |
| `Alpha` | `check verify` | Internal features, low risk |
| `Beta` | `check verify` → `test` | Customer-facing, needs reliability |
| `GA` | `check verify` → `test` → `check review` → `document` | Production, compliance, high risk |

**Tier is a default per project/feature — override anytime.** Feature tag `· GA` in scope = that feature runs GA tail.

---

## File Map

| Artifact | Path | Owner |
|---|---|---|
| Scope | `docs/scope/scope.md` (or `index.md` + `<epic>.md`) | scope |
| Specs | `docs/specs/NNNN-title.md` (or `NNNN-title/`) | architect |
| Context | `AGENTS.md` + `<area>/AGENTS.md` | audit, sync |
| Design system | `design.md` (tokens in CSS) | develop |
| Reviews | `docs/reviews/` | check review |
| Tests | Project test dirs | test |
| App code | Source tree | develop |
| Human docs | PR, CHANGELOG.md, `docs/releases/`, `docs/postmortems/` | document |

> If `docs/` is a published docs site → use `.workflow/` instead (`.workflow/specs/`, `.workflow/scope/`).

---

## Quick Reference Commands

| Action | Command |
|---|---|
| Plan next slice | `/scope <idea>` |
| Seed context (brownfield) | `/audit` |
| Design a decision | `/architect <feature>` |
| Build from spec | `/develop <feature>` |
| Run app & verify ACs | `/check verify <feature>` |
| Write test suite | `/test <feature>` |
| Senior review | `/check review <feature>` |
| Write PR/changelog | `/document <feature>` |
| Reconcile state | `/sync` |
| Debug a failure | `/debug <symptom>` |
| See where things stand | `/scope` (bare) |

> These are **conceptual commands** — run the steps manually or via DSH skills you create.

---

## Principles (Non-Negotiable)

1. **Engineer decides; AI recommends** — every AI-initiated check is offered, never run/skipped on your behalf
2. **Suggestions, never gates** — you run/skip any step; `done` is your call; skipped = recorded honestly
3. **One decision per spec** — keep it focused and scannable
4. **State in files** — durable, shareable, survives sessions
5. **Acceptance criteria = contract** — develop builds to them, check verify checks them, test covers them
6. **Stack-aligned** — reuse what you have; note better options as Follow-up
7. **Assumed specs flagged, not blocked** — build now, ratify later; never silently lost

---

## Templates

- `docs/templates/spec.md` — full spec template with all modes
- `docs/templates/scope.md` — scope template with lifecycle tables

---

## Getting Started

### Greenfield (new product)
```bash
# 1. Plan the idea
/scope "A team standup app: sign in, create team, daily updates, reminders"

# 2. Architect the stack
/architect stack & architecture

# 3. Scaffold from spec
/develop stack & architecture

# 4. Seed AGENTS.md from real scaffold
/audit

# 5. Loop: architect → develop → check verify → test → check review → document → sync
```

### Brownfield (existing codebase)
```bash
# 1. Seed context from real project
/audit

# 2. Plan next slice on top of what exists
/scope "Add email reminders for unsubmitted standups"

# 3. Loop from architect
```

---

*Adapted from [jsmastery-pro/skills](https://github.com/jsmastery-pro/skills) — workflow kept, verbose Agent Skills format dropped.*