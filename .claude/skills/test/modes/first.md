# /test first: acceptance tests before the build

Read this only on `/test first <feature>`. It writes the failing acceptance tests `/develop` builds to, from the spec's acceptance criteria, before any feature code exists. It replaces Steps 1, 1b, 3, 7.5 and 8 of `SKILL.md`; Steps 2 and 5 (preferences, installation) still run first, and `RUN_COMMAND` comes from Step 7's last bullet.

1. **Governing spec.** Find it as in Step 7 and read its `## Requirements` (the `AC-N` list) its design section (API surface, routes, commands, screens and states) and its `## Migration plan`. No spec, or no `AC-N` → stop: "There is no contract to test yet. Run `/architect <feature>` first." Code for this feature already built → say so in one line and recommend `/test <feature>` instead.
2. **One test per automatable `AC-N`, black box.** Drive the public surface the spec names (HTTP call, CLI invocation, rendered page or flow, exported module the spec names), never an internal function, file layout or selector the spec does not name. Title or comment each test with the `AC-N` it covers. One file per feature in `testDir`, named by `filePattern` with `acceptance` in it (`test_<feature>_acceptance.py`, `<feature>.acceptance.test.ts`) so the project's normal test run collects it, never a name it skips. Its first line is the comment `acceptance: <spec path>`: that line, not the name, is how `/develop` and `/test` find it.
3. **Never invent the surface.** An `AC-N` whose surface the spec does not name (no route, no command, no signature) is an owed decision: write no test for it and list it under Heads up as `AC-N → /architect <feature>: name the <surface>`. A detail the spec leaves open (a field's place in a response, a status code, an error shape): follow the code's existing convention and list it under Heads up as `pinned from <file:line>`; no convention → owed, as above. Test harness choices (fixtures, where to intercept an email) are yours. A criterion that can't be automated (visual, manual, environmental) → `NOT_COVERED`, deferred to `/check verify`.
4. **Shipped callers check, one line per `AC-N`.** For each `AC-N` that changes a surface already in the code (a route, field or rule an installed app, public API or webhook relies on), find the `## Migration plan` line or the `AC-N` that says what an old caller gets. None → Heads up `AC-N changes <surface>; what does an old caller get? → /architect <feature>`, never a guessed answer. A purely additive change (a new optional field, a new route) needs no line.
5. **Run them; every one must be red for the right reason.** Expected: an assertion on the missing behavior, or the named route or module not existing yet. A syntax, import path or setup error is the test's own bug → fix it and run again. A test that passes now proves nothing (the behavior exists, or the assertion is vacuous) → fix it, or report it under Heads up.
6. **Scope.** Tick the feature's `Write the tests first` box if it has one. Git: offer the commit as in *After writing the suite* (`test(<scope>): acceptance tests for <feature>`), on the feature's branch only: red CI there until the build lands is the point; never on a branch that deploys.

Report:

```
## /test first <feature> · <N> red, ready to build

**Wrote <N> acceptance tests for AC-<list>, all failing as expected via `<RUN_COMMAND>`.**
Next: read the tests (they are the contract; fix a wrong one now, before the code), then `/develop <feature>`
Heads up: <AC-N with no named surface, or no answer for old callers → /architect> · <detail pinned from file:line> · <a test that passed before the build> · <AC-N deferred to /check verify>   (omit if none)
```
