# `@args` — argument specs for help and shell completion

Date: 2026-11-11 · Status: awaiting approval · Size: small change

## Intent and why

A task's arguments are invisible today: `runt test src/` is documented only if the
author wrote prose, and TAB never completes a path past the task name because the
completion function knows nothing about arguments.

The author wants to declare arguments once, above the function, and have two things
read it: `runt --help` and the shell. Not validation — a wrong arg count is the
task's business, not runt's.

```bash
# Run tests
# @args NAME [PATH]
test() {
	echo "$1" "${2:-.}"
}
```

## Goals

- `# @args NAME [PATH]` renders as `Usage: runt test NAME [PATH]` in `runt --help`.
- `@args` never appears as task text again (today a lone one becomes the task's
  description in the listing — `src/parser.rs:69` treats every `#` line as prose and
  strips only `@doc`).
- zsh and bash complete **files** for `PATH`/`FILE` slots and **directories only**
  for `DIR`/`DIRS` slots, at the right argument position.
- Declaring nothing keeps today's behaviour: files for anything past the task name.

## Non-goals

- Any runtime check of the arguments passed — not warn, not refuse (decided).
- fish awareness — fish completion stays as it is today: task names only, no file
  completion at any position (the last change made that position-based file fallback
  zsh-only).
- Argument kinds beyond `PATH FILE DIR DIRS`: no `choice:a|b`, no `=kind` suffix.
- `runt <task> -h` per-task help (that `-h` goes to the task today).
- Changing `--complete`'s output format, or the short task list.

## Anti-goals

- A Runtfile that runs today must run identically after this.
- TAB must never wait on stdin or print an error into the user's buffer.
- Existing dotfiles copies of `--complete` consumers must not break.

## Constraint

No new dependencies (`regex` is already a dependency). Completion scripts stay
hand-written strings in `src/cli.rs`. The 69 existing tests keep passing.

## Approaches

| | | |
|---|---|---|
| A | describe + complete only | **chosen** — no run can be refused, so nothing existing breaks |
| B | warn on mismatch, run anyway | rejected: stderr noise on every intentional short call |
| C | refuse the run | rejected: breaks tasks with optional args, and `runt a,b` has one spec for two tasks |

Tag naming: `@usage test NAME [PATH]` (repeats the task name) vs `@args NAME [PATH]`
(args only). **`@args` chosen** — the function name already is the task, so the
repeat is a copy-paste hazard waiting to go stale. Kind vocabulary: exact
`PATH FILE DIR DIRS` chosen over "any ALL-CAPS word" (which would make `NAME`,
`DEST`, `TARGET` silently complete files) and over `TOKEN=kind` (verbose in every
Runtfile for kinds nobody asked for yet).

## How

**Parser** (`src/parser.rs`, `src/task.rs`). While collecting the comment block,
pull out the `@args` line the way `@doc` is already pulled out; store its tokens on
`Task`. Every other comment line behaves exactly as now, so description and
long-help rules are untouched for tasks without the tag.

**Grammar** — whitespace-separated tokens; `NAME` required, `[NAME]` optional;
kinds compared case-sensitively against `PATH`, `FILE` (files and dirs) and `DIR`,
`DIRS` (dirs only). `@args:` with a colon is accepted too. Nothing about this line
can fail: an unbalanced bracket or an unknown word is just a token that is not a
path. No new error paths in runt.

**Shell lookup** — `runt --complete-args TASK`, one line per declared argument:
`file`, `dir`, or `word`. Same name resolution as running a task (kebab-case,
`ns:task`); unknown task exits 1 with no output. A separate flag because
`--complete` output is consumed verbatim by `_describe` and by copies of it already
installed on machines.

**zsh** — `CURRENT == 2` → task names (unchanged). Later: ask runt for the kind of
argument `CURRENT - 2` and run `_files`, `_files -/` for `dir`, `_files` for `word`.
**bash** — same shape, indexing `COMP_CWORD - 2` into `runt --complete-args` and
using `compopt -o filenames` (`-d` for dirs). Both fall back to files on any error.

**Delivery** — without both of these, nothing changes in the shell: reinstall
(`runt install`), and refresh the stale hand-copied
`~/lab/homebase-repo/packages/dotfiles/runt/_completion.zsh` (118 B, still the
pre-fix version) plus its `.zwc`, which shadows it.

## Left to the builder

- Non-path slots (`NAME`, `TARGET`, unknown kinds) complete files, not nothing —
  never worse than what ships now.
- Past the last declared token: if that token was optional, keep its kind (so
  `[PATH]` at the end completes the 3rd and 4th arg too); otherwise files.
- Tests: parser unit tests (tag stripped from description and long help, colon
  form, brackets, namespaced task), `--complete-args` output and unknown-task exit,
  and the zpty zsh harness extended to dir-vs-file slots, with a bash driver added
  for `COMP_CWORD`. Shell tests use `-y` / `RUNT_DANGEROUSLY_BYPASS_SCRIPT_HASH=1`
  so they never block on a captcha.
