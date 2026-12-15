use anyhow::Result;
use regex::Regex;

use crate::lang::Adapter;
use crate::task::{parse_arg_spec, ArgSpec, Task};

pub struct ParseResult {
    pub doc_comment: Option<String>,
    pub tasks: Vec<Task>,
}

pub fn parse_source(source: &str, adapter: Adapter, namespace: Option<String>) -> Result<ParseResult> {
    match adapter {
        Adapter::Sh | Adapter::Bash | Adapter::Zsh => {
            parse_shell(source, namespace)
        }
        Adapter::Python => parse_python(source, namespace),
        Adapter::Js => parse_js(source, namespace),
    }
}

fn extract_doc_comment(source: &str, prefix: &str, pattern: &Regex) -> Option<String> {
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("#!") {
            continue;
        }
        if let Some(cap) = pattern.captures(trimmed) {
            let val = cap.get(1).map_or("", |m| m.as_str()).trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
        if !trimmed.starts_with(prefix) && !trimmed.is_empty() {
            break;
        }
    }
    None
}

fn extract_shell_doc(source: &str) -> Option<String> {
    let re = Regex::new(r"^#\s*@doc\s+(.*)").unwrap();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("#!") {
            continue;
        }
        if let Some(cap) = re.captures(trimmed) {
            let val = cap.get(1).map_or("", |m| m.as_str()).trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
            return None;
        }
    }
    None
}

fn parse_functions(
    source: &str,
    comment_re: &Regex,
    func_re: &[&Regex],
    adapter: Adapter,
    namespace: Option<String>,
) -> Vec<Task> {
    let mut tasks = Vec::new();
    let mut comment_lines: Vec<String> = Vec::new();
    let mut args: Vec<ArgSpec> = Vec::new();

    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            comment_lines.clear();
            args.clear();
            continue;
        }
        if let Some(cap) = comment_re.captures(trimmed) {
            let text = cap.get(1).map_or("", |m| m.as_str());
            let body = text.trim_start();
            if let Some(rest) = body.strip_prefix("@args") {
                // The tag describes arguments, never help prose. A bare `@args`
                // declares nothing but still stays out of the description.
                let rest = rest.trim_start();
                let rest = match rest.strip_prefix(':') {
                    Some(r) => r.trim_start(),
                    None => rest,
                };
                args = parse_arg_spec(rest);
                continue;
            }
            if body.starts_with("@doc") {
                comment_lines.clear();
                continue;
            }
            comment_lines.push(text.to_string());
        } else if let Some(cap) = func_re.iter().find_map(|re| re.captures(trimmed)) {
            let name = cap.get(1).map_or("", |m| m.as_str()).to_string();
            if !name.starts_with('_') {
                let description = comment_lines.first().map_or_else(String::new, |s| s.trim().to_string());
                let long_help = comment_lines.join("\n");
                let mut task = Task::new(name, description, long_help, namespace.clone(), adapter);
                task.args = std::mem::take(&mut args);
                tasks.push(task);
            }
            comment_lines.clear();
        } else {
            comment_lines.clear();
            args.clear();
        }
    }
    tasks
}

fn parse_shell(source: &str, namespace: Option<String>) -> Result<ParseResult> {
    let doc_comment = extract_shell_doc(source);
    let re_comment = Regex::new(r"^#\s?(.*)")?;
    let re_func = Regex::new(r"^([a-zA-Z_][a-zA-Z0-9_-]*)\s*\(\s*\)")?;
    let tasks = parse_functions(source, &re_comment, &[&re_func], Adapter::Sh, namespace);
    Ok(ParseResult {
        doc_comment,
        tasks,
    })
}

fn parse_python(source: &str, namespace: Option<String>) -> Result<ParseResult> {
    let re_doc = Regex::new(r"^#\s*@doc\s+(.*)")?;
    let doc_comment = extract_doc_comment(source, "#", &re_doc);
    let re_comment = Regex::new(r"^#\s?(.*)")?;
    let re_func = Regex::new(r"^def\s+([a-zA-Z_]\w*)\s*\(")?;
    let tasks = parse_functions(source, &re_comment, &[&re_func], Adapter::Python, namespace);
    Ok(ParseResult {
        doc_comment,
        tasks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- Python parser tests ---

    #[test]
    fn test_parse_python_simple() {
        let result = parse_source("def greet():\n    print('hello')\n", Adapter::Python, None).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].name, "greet");
        assert_eq!(result.tasks[0].adapter, Adapter::Python);
    }

    #[test]
    fn test_parse_python_with_params() {
        let result = parse_source(
            "def greet(name, greeting='Hello'):\n    print(f'{greeting}, {name}')\n",
            Adapter::Python, None,
        ).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].name, "greet");
    }

    #[test]
    fn test_parse_python_multiple_functions() {
        let source = "\
def build():
    pass

def test():
    pass

def deploy():
    pass";
        let result = parse_source(source, Adapter::Python, None).unwrap();
        assert_eq!(result.tasks.len(), 3);
        assert_eq!(result.tasks[0].name, "build");
        assert_eq!(result.tasks[1].name, "test");
        assert_eq!(result.tasks[2].name, "deploy");
    }

    #[test]
    fn test_parse_python_skips_private() {
        let source = "\
def _private():
    pass

def public():
    pass";
        let result = parse_source(source, Adapter::Python, None).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].name, "public");
    }

    #[test]
    fn test_parse_python_no_functions() {
        let source = "import os\nx = 42\n";
        let result = parse_source(source, Adapter::Python, None).unwrap();
        assert!(result.tasks.is_empty());
    }

    #[test]
    fn test_parse_python_with_doc_comment() {
        let source = "# @doc My Python tasks\n\ndef build():\n    pass\n";
        let result = parse_source(source, Adapter::Python, None).unwrap();
        assert_eq!(result.doc_comment, Some("My Python tasks".into()));
    }

    #[test]
    fn test_parse_python_with_description_comment() {
        let source = "\
# build the project
# with optimizations
def build():
    pass";
        let result = parse_source(source, Adapter::Python, None).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].description, "build the project");
        assert_eq!(result.tasks[0].long_help, "build the project\nwith optimizations");
    }

    // --- JS parser tests ---

    #[test]
    fn test_parse_js_function_declaration() {
        let result = parse_source("function greet() {\n  console.log('hello');\n}\n", Adapter::Js, None).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].name, "greet");
        assert_eq!(result.tasks[0].adapter, Adapter::Js);
    }

    #[test]
    fn test_parse_js_const_arrow() {
        let result = parse_source("const greet = () => {\n  console.log('hello');\n}\n", Adapter::Js, None).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].name, "greet");
    }

    #[test]
    fn test_parse_js_const_arrow_with_args() {
        let result = parse_source(
            "const greet = (name, greeting) => {\n  console.log(greeting, name);\n}\n",
            Adapter::Js, None,
        ).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].name, "greet");
    }

    #[test]
    fn test_parse_js_multiple_patterns() {
        let source = "\
function build() {}

function test() {}

const deploy = () => {}";
        let result = parse_source(source, Adapter::Js, None).unwrap();
        assert_eq!(result.tasks.len(), 3);
        assert_eq!(result.tasks[0].name, "build");
        assert_eq!(result.tasks[1].name, "test");
        assert_eq!(result.tasks[2].name, "deploy");
    }

    #[test]
    fn test_parse_js_skips_private() {
        let source = "\
function _private() {}

function public() {}";
        let result = parse_source(source, Adapter::Js, None).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].name, "public");
    }

    #[test]
    fn test_parse_js_no_functions() {
        let source = "const x = 42;\n";
        let result = parse_source(source, Adapter::Js, None).unwrap();
        assert!(result.tasks.is_empty());
    }

    #[test]
    fn test_parse_js_with_doc_comment() {
        let source = "// @doc My JS tasks\n\nfunction build() {}\n";
        let result = parse_source(source, Adapter::Js, None).unwrap();
        assert_eq!(result.doc_comment, Some("My JS tasks".into()));
    }

    #[test]
    fn test_parse_js_with_description_comment() {
        let source = "\
// build the project
// with optimizations
function build() {}";
        let result = parse_source(source, Adapter::Js, None).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].description, "build the project");
    }

    #[test]
    fn test_parse_js_async_const() {
        let result = parse_source("const build = async () => {\n}\n", Adapter::Js, None).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].name, "build");
    }

    // --- Namespace tests ---

    #[test]
    fn test_parse_python_namespace() {
        let result = parse_source("def build():\n    pass\n", Adapter::Python, Some("frontend".into())).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].namespace, Some("frontend".into()));
        assert_eq!(result.tasks[0].full_name(), "frontend:build");
    }

    #[test]
    fn test_parse_js_namespace() {
        let result = parse_source("function build() {}\n", Adapter::Js, Some("backend".into())).unwrap();
        assert_eq!(result.tasks.len(), 1);
        assert_eq!(result.tasks[0].namespace, Some("backend".into()));
        assert_eq!(result.tasks[0].full_name(), "backend:build");
    }

    #[test]
    fn test_args_tag_not_in_help() {
        // Review Focus 5
        let src = "# Run tests\n# @args NAME [PATH]\ntest() { :; }\n";
        let r = parse_source(src, Adapter::Sh, None).unwrap();
        assert_eq!(r.tasks[0].description, "Run tests");
        assert_eq!(r.tasks[0].long_help, "Run tests");
        assert_eq!(r.tasks[0].args.len(), 2);
    }

    #[test]
    fn test_args_tag_before_description() {
        let src = "# @args NAME\n# Run tests\ntest() { :; }\n";
        let r = parse_source(src, Adapter::Sh, None).unwrap();
        assert_eq!(r.tasks[0].description, "Run tests");
        assert_eq!(r.tasks[0].args[0].name, "NAME");
    }

    #[test]
    fn test_args_tag_colon_and_python_and_js() {
        let r = parse_source("# @args: NAME [PATH]\ndef test():\n    pass\n", Adapter::Python, None).unwrap();
        assert_eq!(r.tasks[0].args.len(), 2);
        assert_eq!(r.tasks[0].description, "");

        let r = parse_source("// @args SRC\nfunction build() {}\n", Adapter::Js, None).unwrap();
        assert_eq!(r.tasks[0].args[0].name, "SRC");
        assert_eq!(r.tasks[0].description, "");
    }

    #[test]
    fn test_args_tag_bare_and_last_wins() {
        let r = parse_source("# @args\ntest() { :; }\n", Adapter::Sh, None).unwrap();
        assert!(r.tasks[0].args.is_empty());
        assert_eq!(r.tasks[0].description, "");

        let r = parse_source("# @args A\n# @args B C\ntest() { :; }\n", Adapter::Sh, None).unwrap();
        assert_eq!(r.tasks[0].args.len(), 2);
    }
}

fn parse_js(source: &str, namespace: Option<String>) -> Result<ParseResult> {
    let re_doc = Regex::new(r"^//\s*@doc\s+(.*)")?;
    let doc_comment = extract_doc_comment(source, "//", &re_doc);
    let re_comment = Regex::new(r"^//\s?(.*)")?;
    let re_func = Regex::new(r"^function\s+([a-zA-Z_$][\w$]*)\s*\(")?;
    let re_const = Regex::new(r"^const\s+([a-zA-Z_$][\w$]*)\s*=\s*(async\s*)?\(")?;
    let tasks = parse_functions(source, &re_comment, &[&re_func, &re_const], Adapter::Js, namespace);
    Ok(ParseResult {
        doc_comment,
        tasks,
    })
}
