# runt v0.0 — script task runner

Dynamic polyglot task runner. Builds tasks from functions in a `Runtfile[.ext]`.

Why not `just`? I prefer BASH or Python for scripts.

## Install

```sh
cargo install rwx7-runt
```

## Quick start

```sh
runt
```

## Runtfile

Create `Runtfile.sh`, `Runtfile.py`, `Runtfile.js`, or a shebanged `Runtfile` in any directory. Override with `RUNT_FILE` env var:

```sh
export RUNT_FILE=Taskfile
runt build   # looks for Taskfile.sh, Taskfile.py, etc.
```

```sh
#!/bin/bash
# @doc Day-to-day tasks

# Build the project
build() {
    echo "build"
}

# Print hello
# Example: runt hello you
# @args NAME [PATH]
hello() {
    echo "Hello, ${1:-world}!"
}
```

Public functions, not prefixed with underscore `_`, become tasks. Name serves as description when no comment precedes.

`# @args` declares a task's arguments: `NAME` is required, `[NAME]` optional. `runt --tasks` shows them, and zsh/bash complete files for `PATH`/`FILE` slots, directories for `DIR`/`DIRS` slots, and anything for the rest. runt never checks what you pass.

## Namespaced tasks

`Runtfile-NAMESPACE.ext` in the same directory.

```sh
# Runtfile-docker.sh
build() { echo "building docker image"; }
```

```
> runt docker:build
```

## Usage

```
runt v0.0 - script task runner

Usage: runt [OPTIONS] [TASK[,TASK...]]

Options:
  -h, --help        This help
  --tasks           Detailed task list with examples and usage
  -v, --version     Version
  -l, --lang LANG   Language override (sh, bash, zsh, py, js, ts)
  -b, --bin PATH    Script runner binary (overrides default interpreter)
  -f, --file PATH   Use alternate task file (default: Runtfile, or $RUNT_FILE)
  -d, --directory WORK_DIR  Working directory for all tasks
  --complete        List available task names (for shell completion)
  --completion SHELL Generate completion script (bash, zsh, fish)
  --complete-args TASK INDEX  Print the kind (file|dir|word) of argument INDEX (for shell completion)
  --no-kebab-case   Use original task names (skip kebab-case conversion)
  -y, --yes         Bypass warnings

Set RUNT_DANGEROUSLY_BYPASS_SCRIPT_HASH=1 to skip the script whitelist captcha (CI/agent runs).

Tasks are comma-delimited; extra arguments go to the task itself.
With multiple tasks only -h/--help are accepted.

  runt hello world   # `world` is an argument to task hello
  runt build,test    # run build then test
```

```
> runt hello world
Hello, world!

> runt build,test
-> build
...

-> test
...
```

Old `runt hello -- world` still works (a leading `--` is ignored) but is no longer needed.

## External directory access

| Directory               | Reason                                                                                               |
| ----------------------- | ---------------------------------------------------------------------------------------------------- |
| CWD and all ancestors   | Walk up to discover `Runtfile[.ext]` (use `-d` to run tasks from a different directory)              |
| Runtfile directory      | Task file location; also contains namespace `Runtfile-*.ext` files                                   |
| `-d, --directory` value | Working directory for task execution (defaults to Runtfile directory)                                |
| `$XDG_STATE_HOME/runt/` | Global whitelist store (`runt.json`), state dir: `$XDG_STATE_HOME` → `$HOME/.local/state` |
| OS temp directory       | Temporary wrapper scripts for Python and JavaScript adapters                                         |

## Testing

Test from any directory. `runt` walks up to find the Runtfile.

```sh
cd /path/to/project
runt              # list tasks
runt build        # run task
runt build,test   # run several tasks
runt --tasks      # detailed task list with examples
```

`runt test` runs the Rust tests. The shell completions are exercised by
`zsh tests/shell/zsh_driver.zsh` and `bash tests/shell/bash_driver.sh`; both need
zsh/bash and a built binary (`cargo build`).

All external access is read-only except:

- Whitelist store (`runt.json`) — write for whitelist persistence
- Temp directory — write/delete for Python/JS wrapper scripts

Set `RUNT_DANGEROUSLY_BYPASS_SCRIPT_HASH=1` to skip the script whitelist captcha (for CI scripts).

## AI Disclaimer

Project is VIBE CODED (AI ASSISTED).

AI "learns" from millions of public projects, many of which may contain outdated, sloppy, or broken code. Because AI can't understand intent, it may apply insecure, or even worse malicious, patterns/algorithms to code it writes.

Use at your own risk.
