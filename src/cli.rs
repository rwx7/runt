use std::path::PathBuf;

use anyhow::{bail, Result};

pub fn generate_completion_script(shell: &str) -> Result<String> {
    match shell {
        "bash" => Ok(bash_completion()),
        "zsh" => Ok(zsh_completion()),
        "fish" => Ok(fish_completion()),
        _ => bail!("Unknown shell: {shell}. Supported: bash, zsh, fish"),
    }
}

fn bash_completion() -> String {
    String::from(
        r#"# runt bash completion
_runt_completions() {
    local cur="${COMP_WORDS[COMP_CWORD]}"
    if [ "$COMP_CWORD" -eq 1 ]; then
        mapfile -t COMPREPLY < <(compgen -W "$(runt --complete)" -- "$cur")
        return
    fi
    local kind
    kind="$(runt --complete-args "${COMP_WORDS[1]}" "$(( COMP_CWORD - 1 ))" 2>/dev/null)"
    if [ "$kind" = "dir" ]; then
        mapfile -t COMPREPLY < <(compgen -d -- "$cur")
    else
        mapfile -t COMPREPLY < <(compgen -f -- "$cur")
    fi
    compopt -o filenames 2>/dev/null
}
complete -F _runt_completions runt
"#,
    )
}

fn zsh_completion() -> String {
    String::from(
        r#"#compdef runt
# runt zsh completion
_runt() {
    # only the first argument is a task name; the rest follow its @args spec
    if (( CURRENT > 2 )); then
        local kind
        kind="$(runt --complete-args "$words[2]" "$(( CURRENT - 2 ))" 2>/dev/null)"
        if [[ "$kind" == dir ]]; then
            # _path_files, not _files: _files keeps an all-files group, so -/ does
            # not restrict and regular files still complete.
            _path_files -/
        else
            _files
        fi
        return
    fi

    local -a tasks
    tasks=("${(@f)"$(runt --complete)"}")
    tasks=("${(@)tasks:#}")
    (( ${#tasks} )) && _describe 'task' tasks
}
compdef _runt runt
"#,
    )
}

fn fish_completion() -> String {
    String::from(
        r#"# runt fish completion
complete -c runt -n '__fish_use_subcommand' -a '(runt --complete)'
"#,
    )
}

pub struct Args {
    pub lang: Option<String>,
    pub bin: Option<String>,
    pub file: Option<PathBuf>,
    pub directory: Option<PathBuf>,
    pub show_version: bool,
    pub help: bool,
    pub show_tasks: bool,
    pub show_complete: bool,
    pub gen_completion_shell: Option<String>,
    pub complete_args: Option<(String, usize)>,
    pub no_kebab_case: bool,
    pub yes: bool,
    pub tasks: Vec<String>,
    pub task_args: Vec<String>,
}

pub fn parse_args() -> Result<Args> {
    let raw: Vec<String> = std::env::args().collect();
    parse_raw(&raw)
}

pub fn parse_raw(raw: &[String]) -> Result<Args> {
    let mut i = 1;

    let mut lang = None;
    let mut bin = None;
    let mut file: Option<PathBuf> = None;
    let mut directory: Option<PathBuf> = None;
    let mut show_version = false;
    let mut help = false;
    let mut show_tasks = false;
    let mut show_complete = false;
    let mut gen_completion_shell = None;
    let mut complete_args = None;
    let mut no_kebab_case = false;
    let mut yes = false;
    let mut tasks = Vec::new();
    let mut task_args = Vec::new();

    while i < raw.len() {
        let arg = &raw[i];

        match arg.as_str() {
            "-v" | "--version" => {
                show_version = true;
                i += 1;
            }
            "-h" | "--help" => {
                help = true;
                i += 1;
            }
            "--tasks" => {
                show_tasks = true;
                i += 1;
            }
            "--complete" => {
                show_complete = true;
                i += 1;
            }
            "--completion" => {
                i += 1;
                gen_completion_shell = Some(
                    raw.get(i)
                        .ok_or_else(|| anyhow::anyhow!("--completion requires a shell name (bash, zsh, fish)"))?
                        .clone(),
                );
                i += 1;
            }
            "--complete-args" => {
                i += 1;
                let task = raw
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--complete-args requires a task name"))?
                    .clone();
                let raw_index = raw
                    .get(i + 1)
                    .ok_or_else(|| anyhow::anyhow!("--complete-args requires a numeric argument index"))?;
                let index = raw_index
                    .parse::<usize>()
                    .map_err(|_| anyhow::anyhow!("--complete-args requires a numeric argument index, got: {raw_index}"))?;
                complete_args = Some((task, index));
                i += 2;
            }
            "--no-kebab-case" => {
                no_kebab_case = true;
                i += 1;
            }
            "-y" | "--yes" => {
                yes = true;
                i += 1;
            }
            "-f" | "--file" => {
                i += 1;
                let p = raw.get(i)
                    .ok_or_else(|| anyhow::anyhow!("-f/--file requires a path"))?
                    .clone();
                file = Some(PathBuf::from(p));
                i += 1;
            }
            "-d" | "--directory" => {
                i += 1;
                let p = raw.get(i)
                    .ok_or_else(|| anyhow::anyhow!("-d/--directory requires a path"))?
                    .clone();
                directory = Some(PathBuf::from(p));
                i += 1;
            }
            "-l" | "--lang" => {
                i += 1;
                lang = Some(
                    raw.get(i)
                        .ok_or_else(|| anyhow::anyhow!("-l/--lang requires a value"))?
                        .clone(),
                );
                i += 1;
            }
            "-b" | "--bin" => {
                i += 1;
                bin = Some(
                    raw.get(i)
                        .ok_or_else(|| anyhow::anyhow!("-b/--bin requires a path"))?
                        .clone(),
                );
                i += 1;
            }
            _ if arg.starts_with('-') => {
                bail!("Unknown option: {arg}");
            }
            // first non-option token is the comma-delimited task spec
            _ => break,
        }
    }

    if i < raw.len() {
        tasks = raw[i]
            .split(',')
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect();
        i += 1;

        let mut rest = raw[i..].to_vec();
        if tasks.len() > 1 {
            for a in rest { // consumes rest
                match a.as_str() {
                    "-h" | "--help" => help = true,
                    _ => bail!("Only -h/--help are accepted after multiple tasks, got: {a}"),
                }
            }
        } else {
            // compat: old `runt task -- args` syntax
            if rest.first().map(String::as_str) == Some("--") {
                rest.remove(0);
            }
            task_args = rest;
        }
    }

    Ok(Args {
        lang,
        bin,
        file,
        directory,
        show_version,
        help,
        show_tasks,
        show_complete,
        gen_completion_shell,
        complete_args,
        no_kebab_case,
        yes,
        tasks,
        task_args,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_raw_task_args() {
        let args = parse_raw(&[
            "runt".into(), "greet".into(), "hello".into(), "world".into(),
        ]).unwrap();
        assert_eq!(args.tasks, vec!["greet"]);
        assert_eq!(args.task_args, vec!["hello", "world"]);
    }

    #[test]
    fn test_parse_raw_task_args_keeps_leading_dash() {
        let args = parse_raw(&[
            "runt".into(), "greet".into(), "--verbose".into(), "-x".into(),
        ]).unwrap();
        assert_eq!(args.tasks, vec!["greet"]);
        assert_eq!(args.task_args, vec!["--verbose", "-x"]);
        assert!(!args.show_version);
    }

    #[test]
    fn test_parse_raw_old_dash_dash_still_works() {
        let args = parse_raw(&["runt".into(), "task".into(), "--".into(), "a".into()]).unwrap();
        assert_eq!(args.tasks, vec!["task"]);
        assert_eq!(args.task_args, vec!["a"]);
    }

    #[test]
    fn test_parse_raw_no_task_args() {
        let args = parse_raw(&["runt".into(), "greet".into()]).unwrap();
        assert_eq!(args.tasks, vec!["greet"]);
        assert!(args.task_args.is_empty());
    }

    #[test]
    fn test_parse_raw_comma_delimited_tasks() {
        let args = parse_raw(&["runt".into(), "build,test,deploy".into()]).unwrap();
        assert_eq!(args.tasks, vec!["build", "test", "deploy"]);
        assert!(args.task_args.is_empty());
    }

    #[test]
    fn test_parse_raw_comma_tasks_only_help_accepted() {
        let args = parse_raw(&[
            "runt".into(), "build,test".into(), "--help".into(),
        ])
        .unwrap();
        assert_eq!(args.tasks, vec!["build", "test"]);
        assert!(args.help);

        let args = parse_raw(&["runt".into(), "build,test".into(), "-h".into()]).unwrap();
        assert!(args.help);

        let result = parse_raw(&["runt".into(), "build,test".into(), "--verbose".into()]);
        assert!(result.is_err());
        let result = parse_raw(&["runt".into(), "build,test".into(), "-y".into()]);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_raw_args_with_spaces() {
        let args = parse_raw(&[
            "runt".into(), "echo".into(), "hello world".into(), "foo bar".into(),
        ]).unwrap();
        assert_eq!(args.task_args, vec!["hello world", "foo bar"]);
    }

    #[test]
    fn test_parse_raw_lang_before_tasks() {
        let args = parse_raw(&[
            "runt".into(), "-l".into(), "python".into(), "run".into(), "arg1".into(),
        ]).unwrap();
        assert_eq!(args.lang, Some("python".into()));
        assert_eq!(args.tasks, vec!["run"]);
        assert_eq!(args.task_args, vec!["arg1"]);
    }

    #[test]
    fn test_parse_raw_version() {
        let args = parse_raw(&["runt".into(), "-v".into()]).unwrap();
        assert!(args.show_version);
    }

    #[test]
    fn test_parse_raw_tasks_flag() {
        let args = parse_raw(&["runt".into(), "--tasks".into()]).unwrap();
        assert!(args.show_tasks);
        assert!(args.tasks.is_empty());
    }

    #[test]
    fn test_parse_raw_unknown_option() {
        let result = parse_raw(&["runt".into(), "--bogus".into()]);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_raw_file_flag() {
        let args = parse_raw(&["runt".into(), "-f".into(), "MyRuntfile".into(), "task".into()]).unwrap();
        assert_eq!(args.file, Some(PathBuf::from("MyRuntfile")));
        assert_eq!(args.tasks, vec!["task"]);
    }

    #[test]
    fn test_parse_raw_bin_override() {
        let args = parse_raw(&["runt".into(), "-b".into(), "bun".into(), "task".into()]).unwrap();
        assert_eq!(args.bin, Some("bun".into()));
    }

    #[test]
    fn test_parse_raw_no_tasks_no_flags() {
        let args = parse_raw(&["runt".into()]).unwrap();
        assert!(args.tasks.is_empty());
        assert!(args.task_args.is_empty());
    }

    #[test]
    fn test_parse_raw_complete_args() {
        let a = parse_raw(&["runt".into(), "--complete-args".into(), "test".into(), "2".into()]).unwrap();
        assert_eq!(a.complete_args, Some(("test".into(), 2)));
    }

    #[test]
    fn test_parse_raw_complete_args_missing_parts() {
        // Review Focus 1 and 2: a malformed lookup is an error to a human, and the
        // scripts never send this form (they send both parts).
        assert!(parse_raw(&["runt".into(), "--complete-args".into()]).is_err());
        assert!(parse_raw(&["runt".into(), "--complete-args".into(), "test".into()]).is_err());
        assert!(parse_raw(&["runt".into(), "--complete-args".into(), "test".into(), "x".into()]).is_err());
    }
}

pub fn print_runt_help() {
    println!("runt v{} - script task runner", env!("RUNT_VERSION"));
    println!();
    println!("Usage: runt [OPTIONS] [TASK[,TASK...]]");
    println!();
    println!("Options:");
    println!("  -h, --help        This help");
    println!("  --tasks           Detailed task list with examples and usage");
    println!("  -v, --version     Version");
    println!("  -l, --lang LANG   Language override (sh, bash, zsh, py, js, ts)");
    println!("  -b, --bin PATH    Script runner binary (overrides default interpreter)");
    println!("  -f, --file PATH   Use alternate task file (default: Runtfile, or $RUNT_FILE)");
    println!("  -d, --directory WORK_DIR  Working directory for all tasks");
    println!("  --complete        List available task names (for shell completion)");
    println!("  --completion SHELL Generate completion script (bash, zsh, fish)");
    println!("  --complete-args TASK INDEX  Print the kind (file|dir|word) of argument INDEX (for shell completion)");
    println!("  --no-kebab-case   Use original task names (skip kebab-case conversion)");
    println!("  -y, --yes         Bypass warnings");
    println!();
    println!("Set RUNT_DANGEROUSLY_BYPASS_SCRIPT_HASH=1 to skip the script whitelist captcha (CI/agent runs).");
    println!();
    println!("Tasks are comma-delimited; extra arguments go to the task itself.");
    println!("With multiple tasks only -h/--help are accepted.");
    println!();
    println!("  runt hello world   # `world` is an argument to task hello");
    println!("  runt build,test    # run build then test");
}
