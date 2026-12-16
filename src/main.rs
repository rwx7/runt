mod cli;
mod discover;
mod lang;
mod parser;
mod runner;
mod security;
mod store;
mod task;

use anyhow::Result;
use task::Task;

fn main() -> Result<()> {
    let args = cli::parse_args()?;

    if args.show_version {
        println!("runt v{}", env!("RUNT_VERSION"));
        return Ok(());
    }

    if args.help {
        cli::print_runt_help();
        return Ok(());
    }

    if let Some(shell) = &args.gen_completion_shell {
        let script = cli::generate_completion_script(shell)?;
        print!("{script}");
        return Ok(());
    }

    let (info, stem) = discover::resolve(args.file.as_deref(), args.lang.as_deref())?;

    let mut all_tasks = Vec::new();

    let content = std::fs::read_to_string(&info.path)?;
    let main_result = parser::parse_source(&content, info.lang, None)?;
    all_tasks.extend(main_result.tasks);

    let ns_files = discover::find_namespace_files_stem(&info.dir, &stem)?;
    for (ns, ns_path) in &ns_files {
        let ns_content = std::fs::read_to_string(ns_path)?;
        let ns_lang = lang::detect_lang(ns_path, args.lang.as_deref());
        let ns_result = parser::parse_source(&ns_content, ns_lang, Some(ns.clone()))?;
        all_tasks.extend(ns_result.tasks);
    }

    if !args.no_kebab_case {
        let mut name_map: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();
        for task in &mut all_tasks {
            let original = task.full_name();
            task.kebab_name = Some(task::to_kebab_case(&task.name));
            name_map.entry(task.full_name()).or_default().push(original);
        }
        let conflicts: Vec<_> = name_map.iter().filter(|(_, v)| v.len() > 1).collect();
        if !conflicts.is_empty() {
            for (kebab, originals) in &conflicts {
                eprintln!(
                    "error: kebab-case name conflict — '{kebab}' resolves from: {}",
                    originals.join(", ")
                );
            }
            anyhow::bail!("duplicate task names after kebab-case conversion");
        }
    }

    all_tasks.sort_by(|a, b| a.full_name().cmp(&b.full_name()));

    if args.show_complete {
        for task in &all_tasks {
            println!("{}", task.full_name());
        }
        return Ok(());
    }

    // Completion lookup: one argument kind per call. A miss is silent and non-zero
    // so the shell falls back to plain file completion without printing into the
    // user's terminal.
    if let Some((name, index)) = &args.complete_args {
        match all_tasks
            .iter()
            .find(|t| t.full_name() == *name)
            .and_then(|t| t.arg_kind_at(*index))
        {
            Some(kind) => println!("{}", kind.token()),
            None => std::process::exit(1),
        }
        return Ok(());
    }

    let doc_comment = main_result.doc_comment;
    let pad = max_name_len(&all_tasks);

    if args.show_tasks {
        print_short_header(&info.path, &doc_comment);
        for task in &all_tasks {
            println!();
            print_long_task(task, pad);
        }
        println!();
        println!("Run `runt -h` for option reference.");
        return Ok(());
    }

    if args.tasks.is_empty() {
        print_short_header(&info.path, &doc_comment);
        println!();
        print_short_list(&all_tasks, pad);
        return Ok(());
    }

    // Warning + captcha only guard actually running a task; listing, --help and
    // --complete (shell completion) must never wait on stdin.
    if !args.yes {
        let cwd = std::env::current_dir()?;
        if cwd != info.dir {
            let display = display_path(&info.path);
            eprintln!("\nWarning: Tasks from {display} default to running relative to its directory.");
            eprintln!("Set \"-d/--directory .\" to use this directory, or \"-y\" to bypass this warning.");
            if !security::captcha("To continue, enter code", 1)? {
                anyhow::bail!("Aborted.");
            }
        }
    }

    security::ensure_whitelisted(&info.path)?;
    for (_, ns_path) in &ns_files {
        security::ensure_whitelisted(ns_path)?;
    }

    let to_run = resolve_tasks(&all_tasks, &args.tasks)?;

    let work_dir = args.directory.as_deref().unwrap_or(&info.dir);
    runner::run_tasks(
        &to_run,
        &args.task_args,
        &info.dir,
        work_dir,
        args.bin.as_deref(),
        &stem,
    )?;

    Ok(())
}

fn max_name_len(tasks: &[Task]) -> usize {
    tasks.iter().map(|t| t.full_name().len()).max().unwrap_or(0)
}

fn fmt_task(name: &str, desc: &str, pad: usize) -> String {
    if desc.is_empty() || desc == name {
        name.to_string()
    } else {
        format!(
            "{name}{indent}    {desc}",
            indent = " ".repeat(pad.saturating_sub(name.len()))
        )
    }
}

fn fmt_task_continuation(line: &str) -> String {
    if line.trim().is_empty() {
        String::new()
    } else {
        format!("  {line}")
    }
}

fn display_path(path: &std::path::Path) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    let home = std::env::var("HOME").ok().map(std::path::PathBuf::from);

    if let Ok(rel) = path.strip_prefix(&cwd) {
        let s = rel.to_string_lossy().to_string();
        return if s.is_empty() {
            ".".into()
        } else {
            format!("./{s}")
        };
    }

    if let Some(parent) = cwd.parent() {
        if path.parent() == Some(parent) {
            if let Some(name) = path.file_name() {
                return format!("../{}", name.to_string_lossy());
            }
        }
    }

    if let Some(home) = home {
        if let Ok(rel) = path.strip_prefix(&home) {
            return format!("~/{}", rel.to_string_lossy());
        }
    }

    path.to_string_lossy().to_string()
}



fn print_short_header(path: &std::path::Path, doc: &Option<String>) {
    println!("Using: {}\n", display_path(path));
    match doc {
        Some(d) => println!("{d}"),
        None => println!("Tasks:"),
    }
}

fn print_short_list(tasks: &[Task], pad: usize) {
    for t in tasks {
        println!(
            "{}",
            fmt_task(&t.full_name(), &t.display_description(), pad)
        );
    }
}

fn print_long_task(task: &Task, pad: usize) {
    let name = task.full_name();
    let long_help = task.long_help.trim();

    if long_help.is_empty() {
        println!("{}", fmt_task(&name, &task.display_description(), pad));
    } else {
        let mut lines = long_help.split('\n');
        if let Some(first) = lines.next() {
            println!("{}", fmt_task(&name, first, pad));
            for line in lines {
                println!("{}", fmt_task_continuation(line));
            }
        }
    }

    if let Some(usage) = task.usage_line() {
        println!("{}", fmt_task_continuation(&usage));
    }
}

fn resolve_tasks(all_tasks: &[Task], names: &[String]) -> Result<Vec<Task>> {
    let mut resolved = Vec::new();

    for name in names {
        let found = all_tasks.iter().find(|t| t.full_name() == *name);

        match found {
            Some(task) => resolved.push(task.clone()),
            None => {
                let pad = max_name_len(all_tasks);
                eprintln!("Task not found: {name}");
                eprintln!();
                eprintln!("Available tasks:");
                for t in all_tasks {
                    eprintln!(
                        "  {}",
                        fmt_task(&t.full_name(), &t.display_description(), pad)
                    );
                }
                anyhow::bail!("Task not found: {name}");
            }
        }
    }

    Ok(resolved)
}
