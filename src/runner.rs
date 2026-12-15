use std::io::Write;
use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};
use tempfile::NamedTempFile;

use crate::lang::Adapter;
use crate::task::Task;

pub fn run_tasks(
    tasks: &[Task],
    args: &[String],
    task_dir: &Path,
    work_dir: &Path,
    bin_override: Option<&str>,
    stem: &str,
) -> Result<()> {
    let multi = tasks.len() > 1;
    for (idx, task) in tasks.iter().enumerate() {
        if multi {
            if idx > 0 {
                println!();
            }
            println!("-> {}", task.full_name());
            std::io::Write::flush(&mut std::io::stdout())?;
        }

        let success = execute_task(task, args, task_dir, work_dir, bin_override, stem)
            .context(format!("failed to execute task {}", task.full_name()))?;

        if !success {
            let remaining: Vec<String> = tasks[idx + 1..].iter().map(|t| t.full_name()).collect();
            if remaining.is_empty() {
                bail!("Task '{}' FAILED.", task.full_name());
            } else {
                bail!(
                    "Task '{}' FAILED. Not run: {}",
                    task.full_name(),
                    remaining.join(", ")
                );
            }
        }

        println!("OK");
    }

    Ok(())
}

fn interpreter<'a>(task: &'a Task, bin_override: Option<&'a str>) -> &'a str {
    bin_override.unwrap_or_else(|| task.adapter.interpreter())
}

fn execute_task(
    task: &Task,
    args: &[String],
    task_dir: &Path,
    work_dir: &Path,
    bin_override: Option<&str>,
    stem: &str,
) -> Result<bool> {
    match task.adapter {
        Adapter::Sh | Adapter::Bash | Adapter::Zsh => {
            execute_shell(task, args, task_dir, work_dir, bin_override, stem)
        }
        Adapter::Python => execute_python(task, args, task_dir, work_dir, bin_override, stem),
        Adapter::Js => execute_js(task, args, task_dir, work_dir, bin_override, stem),
    }
}

fn execute_shell(
    task: &Task,
    args: &[String],
    task_dir: &Path,
    work_dir: &Path,
    bin_override: Option<&str>,
    stem: &str,
) -> Result<bool> {
    let taskfile = resolve_taskfile(task, task_dir, stem)?;
    let escaped_path = shell_escape(taskfile.to_string_lossy().as_ref());

    let quoted_args: Vec<String> = args.iter().map(|a| shell_escape(a)).collect();
    let args_str = quoted_args.join(" ");
    let call = if args.is_empty() {
        format!(
            "source {escaped_path}; case \"$(type {} 2>/dev/null)\" in *function*) {};; *) echo \"Task '{}' not found\" >&2; exit 1;; esac",
            task.name, task.name, task.name
        )
    } else {
        format!(
            "source {escaped_path}; case \"$(type {} 2>/dev/null)\" in *function*) {} {};; *) echo \"Task '{}' not found\" >&2; exit 1;; esac",
            task.name, task.name, args_str, task.name
        )
    };

    let bin = interpreter(task, bin_override);
    let mut cmd = Command::new(bin);
    cmd.args(["-c", &call]);
    cmd.current_dir(work_dir);

    let status = cmd.status()?;
    Ok(status.success())
}

fn execute_python(
    task: &Task,
    args: &[String],
    task_dir: &Path,
    work_dir: &Path,
    bin_override: Option<&str>,
    stem: &str,
) -> Result<bool> {
    let taskfile = resolve_taskfile(task, task_dir, stem)?;
    let taskfile_str = taskfile.to_string_lossy().to_string();
    let dir_str = work_dir.to_string_lossy().to_string();

    let args_list = args.iter().map(|a| serde_json::to_string(a).unwrap()).collect::<Vec<_>>().join(", ");

    let script = format!(
        r#"import sys, importlib.util
sys.path.insert(0, {dir})
spec = importlib.util.spec_from_file_location("_runt_mod", {taskfile_str})
mod = importlib.util.module_from_spec(spec)
sys.modules["_runt_mod"] = mod
spec.loader.exec_module(mod)
_fn = getattr(mod, {task})
_result = _fn({args_list})
_exit_code = _result if isinstance(_result, int) and _result != 0 else 0
sys.exit(_exit_code)
"#,
        dir = serde_json::to_string(&dir_str).unwrap(),
        taskfile_str = serde_json::to_string(&taskfile_str).unwrap(),
        task = serde_json::to_string(&task.name).unwrap(),
        args_list = args_list,
    );

    run_temp_script(task, &script, work_dir, bin_override)
}

fn execute_js(
    task: &Task,
    args: &[String],
    task_dir: &Path,
    work_dir: &Path,
    bin_override: Option<&str>,
    stem: &str,
) -> Result<bool> {
    let taskfile = resolve_taskfile(task, task_dir, stem)?;
    let taskfile_str = taskfile.to_string_lossy().to_string();

    let args_list = args.iter().map(|a| serde_json::to_string(a).unwrap()).collect::<Vec<_>>().join(", ");

    let script = format!(
        r#"const vm = require("vm");
const fs = require("fs");
const code = fs.readFileSync({taskfile_str}, "utf8");
const sandbox = {{ console, require, module, exports: {{}}, process, __dirname, __filename: {taskfile_str} }};
vm.runInNewContext(code, sandbox);
const _task = {task};
const _fn = typeof sandbox[_task] === "function" ? sandbox[_task] : (typeof sandbox.module?.exports?.[_task] === "function" ? sandbox.module.exports[_task] : null);
if (!_fn) {{ console.error("Task '{task}' not found in {stem}.js"); process.exit(1); }}
const _result = _fn({args_list});
if (_result !== undefined && typeof _result.then === "function") {{
    _result.catch(() => {{ process.exitCode = 1; }});
}} else if (typeof _result === "number" && _result !== 0) {{
    process.exit(_result);
}}
"#,
        taskfile_str = serde_json::to_string(&taskfile_str).unwrap(),
        task = serde_json::to_string(&task.name).unwrap(),
        stem = stem,
        args_list = args_list,
    );

    run_temp_script(task, &script, work_dir, bin_override)
}

fn run_temp_script(
    task: &Task,
    script: &str,
    work_dir: &Path,
    bin_override: Option<&str>,
) -> Result<bool> {
    let ext = match task.adapter {
        Adapter::Python => "py",
        Adapter::Js => "js",
        _ => unreachable!(),
    };

    let mut tmp =
        NamedTempFile::with_suffix(&format!(".{ext}")).context("failed to create temp script")?;
    tmp.write_all(script.as_bytes())
        .context("failed to write temp script")?;

    let path = tmp.into_temp_path();
    let bin = interpreter(task, bin_override);
    let mut cmd = Command::new(bin);
    cmd.arg(&path);
    cmd.current_dir(work_dir);

    let status = cmd.status()?;
    Ok(status.success())
}

fn resolve_taskfile(task: &Task, task_dir: &Path, stem: &str) -> Result<std::path::PathBuf> {
    let filename = match &task.namespace {
        Some(ns) => format!("{stem}-{ns}"),
        None => stem.to_string(),
    };

    for ext in Adapter::known_extensions() {
        let p = task_dir.join(format!("{filename}{ext}"));
        if p.is_file() {
            return Ok(p.canonicalize()?);
        }
    }

    let msg = match &task.namespace {
        Some(ns) => format!("Namespace file for '{ns}' not found in {}", task_dir.display()),
        None => format!("Task file not found in {}", task_dir.display()),
    };
    bail!("{msg}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Adapter;
    use crate::task::Task;

    #[test]
    fn test_shell_escape_empty() {
        assert_eq!(shell_escape(""), "''");
    }

    #[test]
    fn test_shell_escape_alphanumeric() {
        assert_eq!(shell_escape("hello"), "hello");
    }

    #[test]
    fn test_shell_escape_path() {
        assert_eq!(shell_escape("/some/path/file.sh"), "/some/path/file.sh");
    }

    #[test]
    fn test_shell_escape_with_spaces() {
        assert_eq!(shell_escape("hello world"), "'hello world'");
    }

    #[test]
    fn test_shell_escape_single_quote() {
        assert_eq!(shell_escape("it's"), "'it'\\''s'");
    }

    #[test]
    fn test_shell_escape_dashes_underscores() {
        assert_eq!(shell_escape("--flag"), "--flag");
        assert_eq!(shell_escape("my_task"), "my_task");
    }

    #[test]
    fn test_interpreter_python() {
        let task = Task::new("t".into(), "".into(), "".into(), None, Adapter::Python);
        assert_eq!(interpreter(&task, None), "python3");
    }

    #[test]
    fn test_interpreter_js() {
        let task = Task::new("t".into(), "".into(), "".into(), None, Adapter::Js);
        assert_eq!(interpreter(&task, None), "node");
    }

    #[test]
    fn test_interpreter_bin_override() {
        let task = Task::new("t".into(), "".into(), "".into(), None, Adapter::Python);
        assert_eq!(interpreter(&task, Some("python2")), "python2");
    }

    #[test]
    fn test_interpreter_override_takes_precedence() {
        let task = Task::new("t".into(), "".into(), "".into(), None, Adapter::Js);
        assert_eq!(interpreter(&task, Some("bun")), "bun");
    }

    #[test]
    fn test_python_arg_serialization() {
        let args = vec!["hello".to_string(), "world".to_string()];
        let args_list = args.iter().map(|a| serde_json::to_string(a).unwrap()).collect::<Vec<_>>().join(", ");
        assert_eq!(args_list, r#""hello", "world""#);
    }

    #[test]
    fn test_python_arg_serialization_flags() {
        let args = vec!["--name".to_string(), "Alice".to_string()];
        let args_list = args.iter().map(|a| serde_json::to_string(a).unwrap()).collect::<Vec<_>>().join(", ");
        assert_eq!(args_list, r#""--name", "Alice""#);
    }

    #[test]
    fn test_python_arg_serialization_empty() {
        let args: Vec<String> = vec![];
        let args_list = args.iter().map(|a| serde_json::to_string(a).unwrap()).collect::<Vec<_>>().join(", ");
        assert_eq!(args_list, "");
    }

    #[test]
    fn test_python_arg_serialization_with_spaces() {
        let args = vec!["hello world".to_string()];
        let args_list = args.iter().map(|a| serde_json::to_string(a).unwrap()).collect::<Vec<_>>().join(", ");
        assert_eq!(args_list, r#""hello world""#);
    }

    #[test]
    fn test_python_arg_serialization_special_chars() {
        let args = vec!["$pecial".to_string(), "it's".to_string()];
        let args_list = args.iter().map(|a| serde_json::to_string(a).unwrap()).collect::<Vec<_>>().join(", ");
        assert_eq!(args_list, r#""$pecial", "it's""#);
    }
}

fn shell_escape(s: &str) -> String {
    if s.is_empty() {
        "''".to_string()
    } else if s.chars().all(|c| c.is_alphanumeric() || c == '/' || c == '.' || c == '-' || c == '_' || c == ':' || c == '~') {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}
