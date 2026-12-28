# The rules in force

One page for each topic: what a change must respect, why, and what was refused. It is the only layer of rules: no other record is written, and Git keeps what a page said before.

- `scripts/rules.py <path>` names the pages that concern a file. `scripts/rules.py` alone, which `scripts/check.sh` runs, checks each page's form and length, and that the files and
  the names that its rules cite still exist.
- What an item of the API promises, its figures and its errors are in the rustdoc, not here.
- An *ADR* that a page cites is a record of a past decision, kept in [SlimeEngine's repository](https://github.com/Slime-Corp/SlimeEngine/tree/main/docs/adr), where uwui was
  written until 2026-12-28. No new one is written.

## Changing a rule

- **The page changes in the commit that changes the rule:** the new one in the place of the old one, never beside it. The commit's message says what changed, and why.
- **`(owner)` after a rule:** the owner decided it, and alone changes it. On a page that does not mark them, a rule about architecture, a format, a look, a platform or a dependency is the
  owner's.
- **A decision of the owner's** is put with its options and a recommendation; once taken, it goes on its topic's page, in the commit that applies it, or at once under *Not built yet*.
- **A decision that binds SlimeEngine too** is written in the repository whose check holds it; the other links to it.
- **Two rules that contradict each other:** the later is right when that is plain; else ask the owner. Those known are in [`debt.md`](../debt.md#decisions-left-open).
- **A rule that a type, a test or a lint holds leaves the page.** No number of pages is aimed at.

## Pages not checked yet

These pages were written from SlimeEngine's [ADRs](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/README.md), and nobody checked them since. **For a topic of this list, the
ADRs that the page cites rule, not the page;** a milestone that touches one checks its page first, ADRs in hand, then takes away the page's note and its name here.

- Written, not reread by another agent: [dock](dock.md), [public](public.md), [time](time.md).
- Drafts, which their author did not finish:
  [accessibility](accessibility.md), [agent-interface](agent-interface.md), [agent-protocol](agent-protocol.md),
  [agent-rights](agent-rights.md), [budgets](budgets.md), [canvas](canvas.md), [clipboard](clipboard.md),
  [desktop](desktop.md), [documents](documents.md), [fields](fields.md), [frame-bar](frame-bar.md),
  [frames](frames.md), [host-api](host-api.md), [input-methods](input-methods.md), [input](input.md),
  [linux](linux.md), [macos](macos.md), [mcp](mcp.md), [measures](measures.md), [motion](motion.md),
  [offer](offer.md), [parts](parts.md), [platforms](platforms.md), [preferences](preferences.md),
  [reload](reload.md), [resume](resume.md), [scope](scope.md), [screens](screens.md), [stages](stages.md),
  [start](start.md), [state](state.md), [styles](styles.md), [targets](targets.md), [text](text.md),
  [themes](themes.md), [tree](tree.md), [windows-bar](windows-bar.md), [windows-input](windows-input.md),
  [windows](windows.md), [yuna-failures](yuna-failures.md), [yuna](yuna.md).

## Writing a page

```markdown
# When a window draws

Concerns: `crates/uwui-desktop/src/pacing.rs`

Which question this page answers, in a sentence or two.

- **A hidden window holds its frames.** Only what asks from outside gets one, every 100 ms at most: a visible window must stay in step with its display. Refused: a slower timer, which still
  wakes the processor. Checked by `tests/hidden.rs`.

## Not built yet

- **The display's rate** replaces the cap of 60 images a second, with a milestone named here. Until then the cap holds.
```

- **A rule is what a change must respect,** and what a newcomer would undo: what holds, with its conditions; why; what was refused, when someone would try it again; what checks it. One to four
  sentences. Groups of rules take `##` headings.
- *Not built yet* says what brings the rule, and what holds until then. An idea is not a rule.
- A page answers one question, in about 1,000 words. Past 1,200, which the check refuses, cut it by question. A rule has one page; a page that needs another's links to it.
- Not on a page: how the code does it, a contract or a figure that the rustdoc states, history, milestones done.
- The links to ADRs, on the pages written before 2026-12-28, tell where a rule comes from. They go as each page is checked, once the page itself says why.
