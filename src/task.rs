use crate::lang::Adapter;

pub fn to_kebab_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().map(|c| if c == '_' { '-' } else { c }).collect();
    let mut result = String::with_capacity(chars.len());
    let mut prev_lower = false;

    for (i, &c) in chars.iter().enumerate() {
        let next_is_lower = chars.get(i + 1).map_or(false, |&n| n.is_lowercase());

        if c.is_uppercase() {
            if prev_lower || (i > 0 && chars[i - 1].is_uppercase() && next_is_lower) {
                result.push('-');
            }
        }

        result.push(c.to_lowercase().next().unwrap());
        prev_lower = c.is_lowercase();
    }

    result
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Word,
}

impl Kind {
    pub fn token(self) -> &'static str {
        match self {
            Kind::File => "file",
            Kind::Dir => "dir",
            Kind::Word => "word",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgSpec {
    pub name: String,
    pub optional: bool,
    pub kind: Kind,
}

/// One `# @args` line: whitespace-separated pseudo-arguments, `[NAME]` optional.
/// Odd input is kept verbatim as a non-path token rather than rejected.
pub fn parse_arg_spec(spec: &str) -> Vec<ArgSpec> {
    spec.split_whitespace()
        .map(|token| {
            let optional = token.starts_with('[') && token.ends_with(']');
            let name = if optional { &token[1..token.len() - 1] } else { token };
            let kind = match name {
                "PATH" | "FILE" => Kind::File,
                "DIR" | "DIRS" => Kind::Dir,
                _ => Kind::Word,
            };
            ArgSpec { name: name.to_string(), optional, kind }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_kebab_case() {
        assert_eq!(to_kebab_case("build"), "build");
        assert_eq!(to_kebab_case("build_release"), "build-release");
        assert_eq!(to_kebab_case("buildProject"), "build-project");
        assert_eq!(to_kebab_case("BuildProject"), "build-project");
        assert_eq!(to_kebab_case("run_all_tests"), "run-all-tests");
        assert_eq!(to_kebab_case("already-kebab"), "already-kebab");
        assert_eq!(to_kebab_case("parseXML"), "parse-xml");
        assert_eq!(to_kebab_case("XMLParser"), "xml-parser");
        assert_eq!(to_kebab_case("a"), "a");
        assert_eq!(to_kebab_case("ABC"), "abc");
    }

    #[test]
    fn test_full_name_no_kebab() {
        let t = Task::new("build_release".into(), "desc".into(), "help".into(), None, Adapter::Sh);
        assert_eq!(t.full_name(), "build_release");
    }

    #[test]
    fn test_full_name_with_kebab() {
        let mut t = Task::new("build_release".into(), "desc".into(), "help".into(), None, Adapter::Sh);
        t.kebab_name = Some(to_kebab_case(&t.name));
        assert_eq!(t.full_name(), "build-release");
    }

    #[test]
    fn test_full_name_namespaced() {
        let mut t = Task::new("build".into(), "desc".into(), "help".into(), Some("frontend".into()), Adapter::Sh);
        t.kebab_name = Some(to_kebab_case(&t.name));
        assert_eq!(t.full_name(), "frontend:build");
    }

    #[test]
    fn test_duplicate_detection() {
        let tasks = vec![
            Task::new("buildProject".into(), "a".into(), "".into(), None, Adapter::Sh),
            Task::new("build_project".into(), "b".into(), "".into(), None, Adapter::Sh),
        ];
        let mut names: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
        for t in &tasks {
            names.entry(to_kebab_case(&t.name)).or_default().push(t.name.clone());
        }
        let conflicts: Vec<_> = names.iter().filter(|(_, v)| v.len() > 1).collect();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].0, "build-project");
        assert_eq!(conflicts[0].1.len(), 2);
    }

    #[test]
    fn test_parse_arg_spec_kinds() {
        let a = parse_arg_spec("NAME [PATH] DATA [DIR] X FILE Y DIRS Z");
        assert_eq!(a.len(), 9);
        assert_eq!(a[0], ArgSpec { name: "NAME".into(), optional: false, kind: Kind::Word });
        assert_eq!(a[1], ArgSpec { name: "PATH".into(), optional: true, kind: Kind::File });
        assert_eq!(a[3], ArgSpec { name: "DIR".into(), optional: true, kind: Kind::Dir });
        assert_eq!(a[5], ArgSpec { name: "FILE".into(), optional: false, kind: Kind::File });
        assert_eq!(a[7], ArgSpec { name: "DIRS".into(), optional: false, kind: Kind::Dir });
        assert_eq!(a[8], ArgSpec { name: "Z".into(), optional: false, kind: Kind::Word });
    }

    #[test]
    fn test_parse_arg_spec_empty() {
        assert!(parse_arg_spec("").is_empty());
        assert!(parse_arg_spec("   ").is_empty());
    }

    #[test]
    fn test_parse_arg_spec_is_literal_when_odd() {
        // Review Focus 3: never a path, never an error.
        let a = parse_arg_spec("[PATH path DIR]");
        assert_eq!(a[0], ArgSpec { name: "[PATH".into(), optional: false, kind: Kind::Word });
        assert_eq!(a[1], ArgSpec { name: "path".into(), optional: false, kind: Kind::Word });
        assert_eq!(a[2], ArgSpec { name: "DIR]".into(), optional: false, kind: Kind::Word });
    }

    #[test]
    fn test_arg_kind_at() {
        let mut t = Task::new("t".into(), "".into(), "".into(), None, Adapter::Sh);
        assert_eq!(t.arg_kind_at(1), None);

        t.args = parse_arg_spec("NAME [PATH]");
        assert_eq!(t.arg_kind_at(0), None);
        assert_eq!(t.arg_kind_at(1), Some(Kind::Word));
        assert_eq!(t.arg_kind_at(2), Some(Kind::File));
        // optional last token keeps going: runt t a b c<TAB> are all paths
        assert_eq!(t.arg_kind_at(3), Some(Kind::File));
        assert_eq!(t.arg_kind_at(9), Some(Kind::File));

        t.args = parse_arg_spec("NAME PATH");
        assert_eq!(t.arg_kind_at(3), Some(Kind::Word));
    }

    #[test]
    fn test_usage_line() {
        let mut t = Task::new("test".into(), "d".into(), "".into(), None, Adapter::Sh);
        assert_eq!(t.usage_line(), None);
        t.args = parse_arg_spec("NAME [PATH]");
        assert_eq!(t.usage_line().unwrap(), "Usage: runt test NAME [PATH]");

        let mut n = Task::new("build".into(), "d".into(), "".into(), Some("docker".into()), Adapter::Sh);
        n.args = parse_arg_spec("[TAG]");
        assert_eq!(n.usage_line().unwrap(), "Usage: runt docker:build [TAG]");
    }
}

#[derive(Debug, Clone)]
pub struct Task {
    pub(crate) name: String,
    pub(crate) kebab_name: Option<String>,
    pub(crate) namespace: Option<String>,
    pub(crate) description: String,
    pub(crate) long_help: String,
    pub(crate) adapter: Adapter,
    pub(crate) args: Vec<ArgSpec>,
}

impl Task {
    pub fn new(name: String, description: String, long_help: String, namespace: Option<String>, adapter: Adapter) -> Self {
        Task {
            name,
            kebab_name: None,
            namespace,
            description,
            long_help,
            adapter,
            args: Vec::new(),
        }
    }

    pub fn full_name(&self) -> String {
        let base = self.kebab_name.as_deref().unwrap_or(&self.name);
        match &self.namespace {
            Some(ns) => format!("{ns}:{base}"),
            None => base.to_string(),
        }
    }

    /// Kind of the 1-based argument position after the task name. Past the end of
    /// the declaration the last kind repeats only while that last token was optional.
    pub fn arg_kind_at(&self, index: usize) -> Option<Kind> {
        if index == 0 || self.args.is_empty() {
            return None;
        }
        match self.args.get(index - 1) {
            Some(spec) => Some(spec.kind),
            None => Some(
                self.args
                    .last()
                    .filter(|a| a.optional)
                    .map(|a| a.kind)
                    .unwrap_or(Kind::Word),
            ),
        }
    }

    pub fn usage_line(&self) -> Option<String> {
        if self.args.is_empty() {
            return None;
        }
        let rendered: Vec<String> = self.args.iter().map(|a| {
            if a.optional { format!("[{}]", a.name) } else { a.name.clone() }
        }).collect();
        Some(format!("Usage: runt {} {}", self.full_name(), rendered.join(" ")))
    }

    pub fn display_description(&self) -> String {
        if self.description.is_empty() {
            format!("Run {} function", self.full_name())
        } else {
            self.description.clone()
        }
    }
}
