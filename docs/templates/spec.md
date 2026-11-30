# Spec Template

File path: `docs/specs/NNNN-kebab-case-title.md`

---

# NNNN. Title (concise, noun-phrase form, e.g. "Adopt a relational database for primary storage")

**Date**: YYYY-MM-DD
**Status**: Proposed

## Summary

<Plain language overview in 2-4 short sentences. What this decision is, why it was made, what it means for building. Explain technical terms in parentheses. No dashes of any kind.>

## Context

<What is the problem or decision? What forces are at play (technical constraints, team capabilities, cost, performance, compliance)? Consequence of not deciding? 2-4 paragraphs. No options here, only problem space.>

## Requirements

**User stories**:
- As a <role>, I want <capability> so that <outcome>.

**Acceptance criteria** (the contract, each independently checkable):
- **AC-1**: <observable, testable outcome that must hold>
- **AC-2**: <key edge case or failure that must be handled>
- **AC-N**: …

> Every task in ## Build plan references the AC(s) it satisfies. No AC without a build task; no build task without an AC.

## Options considered

### Option 1: <Name>
<One paragraph describing this option.>

**Pros**:
- <benefit>

**Cons**:
- <drawback or tradeoff>

### Option 2: <Name>
<One paragraph describing this option.>

**Pros**:
- <benefit>

**Cons**:
- <drawback or tradeoff>

<!-- Add Option 3/4 if relevant. Max 4. Omit only when documenting already-made decision. -->

## Decision

**Chosen option**: Option N: <Name>

<One sentence stating the decision clearly.>

**Implementation skills**: `<skill-name>` (`<owner>/<repo>`, `<skills-dir>/<skill-name>/`)
<!-- Every installed community skill that informed this design. Omit if none. -->

## Rationale

<Why this option over others? Reference specific constraints from Context. Don't repeat pros/cons. 1-3 paragraphs.>

---

### Feature design mode only (FEATURE specs)

## Feature design

**Data model sketch**:
<Entities, key fields, nullable/required, FK relationships, unique constraints>

**State transitions** (if applicable):
<e.g. order: draft → submitted → paid → fulfilled>

**API surface**:
| Endpoint | Method | Key inputs | Key outputs | Auth | Key errors |
|---|---|---|---|---|---|
| /resource | POST | field:type (req) | id, status | bearer | 409, 422 |

**Value sourcing** (every value each action produces names its source):
| Action | Value produced / displayed | Source |
|---|---|---|
| <action> | <the value> | <input param · DB column · derived from X · decided in spec N> |

**Key invariants**:
<Rules that must always hold, enforced at app or DB layer>

**Security model**:
<Who can read/write what. Roles, ownership, public/private. Compliance scope if applicable.>

**Configuration required**:
- `ENV_VAR_NAME`: purpose

**Critical test scenarios** (each maps to an AC in ## Requirements):
- Happy path: <main flow end to end>, verifies **AC-N**
- Failure case: <most important failure: concurrency, timeout, invalid state>, verifies **AC-N**
- Auth/permission: <who is denied and what they receive>, verifies **AC-N**

---

### Architecture mode only (ARCHITECTURE specs)

## Proposed stack

| Layer | Choice | Reason |
|---|---|---|
| Language | | |
| Framework | | |
| Primary DB | | |
| Auth | | |
| Hosting | | |
| Observability | | |

---

## Build plan

<!-- Ordered tasks derived from surface (data model, API, stack) + acceptance criteria.
     Each task names the AC(s) it satisfies. Order reflects build approach
     (Tracer Bullet, Skateboard, Facade, Journey). -->

1. <Build task, e.g. "Create the migration for the confirmed data model">, satisfies **AC-1**
2. <Build task>, satisfies **AC-2**, **AC-3**
N. <Build task>, satisfies **AC-N**

---

## Consequences

**Positive**:
- <what improves>

**Negative / tradeoffs**:
- <what gets worse or costs more>

**Neutral**:
- <notable side-effects, migrations needed, new patterns to learn>

---

## Follow-up

- [ ] <Action item or open question>
<!-- Omit if no follow-up actions. -->

---

## References

<!-- Included only when engineer opted in (REFERENCES_LEVEL = sources or sources+links).
     At `none`, omit this whole section and no (basis: ...) citations anywhere. -->

**Project sources** (verifiable, in this repo):
- <e.g. `AGENTS.md`, auth convention · spec 0003 · installed community skill · already on project's BaaS>

**Practices & standards**:
- <named practice/principle, e.g. idempotency keys for money ops · strangler pattern · OWASP session guidance>

**Links** (web verified only, `sources+links` level only):
- <Title: https://real-fetched-url> · <or "none verified">

---

### Enhancement mode only (ENHANCEMENT specs, when migration non-trivial)

## Migration plan

**Strategy**: <strangler | big bang | feature-flagged | no migration needed>
**Phases**:
1. <Phase 1>
2. <Phase 2>
**Rollback**: <how to revert if a phase fails>
**Risks**: <what could go wrong>

---

### Cross-cutting mode only (CROSS-CUTTING specs)

## Standard definition

**Canonical pattern**:
```<language>
// The one right way, concrete example
```

**Replaces**:
- <Pattern that is now wrong>

**Enforcement**:
<Lint rule / compile-time type / other, and where it is configured>

**Rollout**:
<New code immediately | single migration PR | gradual migration schedule>

**Exceptions**:
<When the standard does not apply, or "None">

---

## Spec shape variants

### Single file spec (default)
All sections above in one file: `docs/specs/NNNN-title.md`

### Directory spec (umbrella or heavy decision)
```
docs/specs/NNNN-title/
├── index.md          # Build spec: Summary, Requirements, Decision, Feature design/Proposed stack, Build plan, Consequences, Follow-up, one-line Rationale pointer
├── rationale.md      # Decision record: Context, Options considered, Rationale, References, evidence
├── verify.md         # Optional: verify steps
└── NNNN-child.md     # Child specs (umbrella only), each self-contained with inline rationale
```
- Only `index.md` carries `**Status**:` (mirrors feature lifecycle)
- Child specs omit `**Status**:` — governed by umbrella

---

## Status values

| Status | Meaning |
|---|---|
| `Proposed` | Spec written, decision agreed, feature NOT yet built. Set by architect at creation. |
| `In Progress` | Feature governed by this spec is being built. Set by develop when feature goes in-progress. |
| `Accepted` | Feature built and verified (scope `done`). Set by develop on completion or sync. |
| `Superseded by [NNNN](NNNN-title.md)` | Replaced by newer spec. |
| `Assumed` | Built on undeliberated decision (via develop's override). Records assumption. Stays `Assumed` until architect ratifies (sets `Accepted`) or supersedes. Only develop creates; only architect clears. |

**Behavior depends on scope link:**
- **Feature linked spec** (scope row `spec` cell points here) → mirrors feature: `Proposed` → `In Progress` → `Accepted`
- **Standalone decision spec** (no linked feature) → `Proposed` when written, `Accepted` once engineer ratifies
- **Already shipped** → born `Accepted`

---

## Writing rules

- Be concise: state each point once. Words cost tokens every build.
- Summary = human quick read: plain words, 2-4 sentences, no dashes
- Context = problem, not solution; only forces that shaped the choice
- Options considered = fair but compact, 1-2 sentences + tight pros/cons of load-bearing tradeoffs only
- Rationale = references specific Context forces, not just pros/cons; few sentences
- Consequences must include negatives; spec with only positives is not credible
- Follow-up items optional but recommended for high-risk/foundational decisions
- One decision per spec. If multiple independent decisions → umbrella + child specs