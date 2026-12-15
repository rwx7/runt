use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Adapter {
    Sh,
    Bash,
    Zsh,
    Python,
    Js,
}

impl Adapter {
    pub fn from_name(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "sh" => Adapter::Sh,
            "bash" => Adapter::Bash,
            "zsh" => Adapter::Zsh,
            "python" | "py" | "python3" => Adapter::Python,
            "js" | "node" | "javascript" | "ts" | "typescript" | "bun" | "deno" | "ts-node" => {
                Adapter::Js
            }
            _ => Adapter::Sh,
        }
    }

    pub fn from_shebang(line: &str) -> Option<Self> {
        let line = line.trim();
        if !line.starts_with("#!") {
            return None;
        }
        let check = |kws: &[&str]| -> Option<Adapter> {
            for &kw in kws {
                if line.contains(kw) {
                    return Some(Adapter::from_name(kw));
                }
            }
            None
        };
        check(&["bash", "zsh", "python", "bun", "node", "ts-node", "deno"])
            .or_else(|| check(&["sh"]))
    }

    pub fn from_extension(ext: &str) -> Self {
        match ext {
            "sh" => Adapter::Sh,
            "bash" => Adapter::Bash,
            "zsh" => Adapter::Zsh,
            "py" => Adapter::Python,
            "js" | "ts" | "mjs" | "cjs" | "mts" | "cts" => Adapter::Js,
            _ => Adapter::Sh,
        }
    }

    pub fn interpreter(&self) -> &str {
        match self {
            Adapter::Sh => "sh",
            Adapter::Bash => "bash",
            Adapter::Zsh => "zsh",
            Adapter::Python => "python3",
            Adapter::Js => "node",
        }
    }

    pub fn known_extensions() -> &'static [&'static str] {
        &["", ".sh", ".bash", ".zsh", ".js", ".ts", ".mjs", ".cjs", ".py"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_from_name_python_variants() {
        assert_eq!(Adapter::from_name("python"), Adapter::Python);
        assert_eq!(Adapter::from_name("py"), Adapter::Python);
        assert_eq!(Adapter::from_name("python3"), Adapter::Python);
    }

    #[test]
    fn test_from_name_js_variants() {
        assert_eq!(Adapter::from_name("js"), Adapter::Js);
        assert_eq!(Adapter::from_name("node"), Adapter::Js);
        assert_eq!(Adapter::from_name("javascript"), Adapter::Js);
        assert_eq!(Adapter::from_name("ts"), Adapter::Js);
        assert_eq!(Adapter::from_name("typescript"), Adapter::Js);
    }

    #[test]
    fn test_from_name_unknown_defaults_sh() {
        assert_eq!(Adapter::from_name("ruby"), Adapter::Sh);
        assert_eq!(Adapter::from_name("go"), Adapter::Sh);
        assert_eq!(Adapter::from_name(""), Adapter::Sh);
    }

    #[test]
    fn test_from_extension_py() {
        assert_eq!(Adapter::from_extension("py"), Adapter::Python);
    }

    #[test]
    fn test_from_extension_js_family() {
        assert_eq!(Adapter::from_extension("js"), Adapter::Js);
        assert_eq!(Adapter::from_extension("ts"), Adapter::Js);
        assert_eq!(Adapter::from_extension("mjs"), Adapter::Js);
        assert_eq!(Adapter::from_extension("cjs"), Adapter::Js);
        assert_eq!(Adapter::from_extension("mts"), Adapter::Js);
        assert_eq!(Adapter::from_extension("cts"), Adapter::Js);
    }

    #[test]
    fn test_from_extension_unknown_defaults_sh() {
        assert_eq!(Adapter::from_extension("rb"), Adapter::Sh);
        assert_eq!(Adapter::from_extension("go"), Adapter::Sh);
    }

    #[test]
    fn test_interpreter_values() {
        assert_eq!(Adapter::Python.interpreter(), "python3");
        assert_eq!(Adapter::Js.interpreter(), "node");
        assert_eq!(Adapter::Sh.interpreter(), "sh");
        assert_eq!(Adapter::Bash.interpreter(), "bash");
        assert_eq!(Adapter::Zsh.interpreter(), "zsh");
    }

    #[test]
    fn test_known_extensions() {
        let exts = Adapter::known_extensions();
        assert!(exts.contains(&""));
        assert!(exts.contains(&".py"));
        assert!(exts.contains(&".js"));
        assert!(exts.contains(&".ts"));
    }

    #[test]
    fn test_from_shebang_python() {
        assert_eq!(Adapter::from_shebang("#!/usr/bin/env python3"), Some(Adapter::Python));
        assert_eq!(Adapter::from_shebang("#!/usr/bin/python"), Some(Adapter::Python));
        assert_eq!(Adapter::from_shebang("#!/usr/bin/python3 -u"), Some(Adapter::Python));
    }

    #[test]
    fn test_from_shebang_node() {
        assert_eq!(Adapter::from_shebang("#!/usr/bin/env node"), Some(Adapter::Js));
        assert_eq!(Adapter::from_shebang("#!/usr/bin/node"), Some(Adapter::Js));
    }

    #[test]
    fn test_from_shebang_bun_ts_node_deno() {
        assert_eq!(Adapter::from_shebang("#!/usr/bin/env bun"), Some(Adapter::Js));
        assert_eq!(Adapter::from_shebang("#!/usr/bin/env ts-node"), Some(Adapter::Js));
        assert_eq!(Adapter::from_shebang("#!/usr/bin/env deno"), Some(Adapter::Js));
    }

    #[test]
    fn test_from_shebang_none() {
        assert_eq!(Adapter::from_shebang("// not a shebang"), None);
        assert_eq!(Adapter::from_shebang(""), None);
    }

    #[test]
    fn test_detect_lang_by_py_extension() {
        let mut tmp = tempfile::NamedTempFile::with_suffix(".py").unwrap();
        tmp.write_all(b"x = 1").unwrap();
        assert_eq!(detect_lang(tmp.path(), None), Adapter::Python);
    }

    #[test]
    fn test_detect_lang_by_js_extension() {
        let mut tmp = tempfile::NamedTempFile::with_suffix(".js").unwrap();
        tmp.write_all(b"const x = 1").unwrap();
        assert_eq!(detect_lang(tmp.path(), None), Adapter::Js);
    }

    #[test]
    fn test_detect_lang_by_shebang_python() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        tmp.write_all(b"#!/usr/bin/env python3\nprint('hello')\n").unwrap();
        assert_eq!(detect_lang(tmp.path(), None), Adapter::Python);
    }

    #[test]
    fn test_detect_lang_by_shebang_node() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        tmp.write_all(b"#!/usr/bin/env node\nconsole.log('hi')\n").unwrap();
        assert_eq!(detect_lang(tmp.path(), None), Adapter::Js);
    }

    #[test]
    fn test_detect_lang_flag_override() {
        let mut tmp = tempfile::NamedTempFile::with_suffix(".sh").unwrap();
        tmp.write_all(b"#!/bin/bash\necho hi\n").unwrap();
        assert_eq!(detect_lang(tmp.path(), Some("python")), Adapter::Python);
    }

    #[test]
    fn test_detect_lang_no_shebang_no_ext_defaults_sh() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        tmp.write_all(b"echo hi").unwrap();
        assert_eq!(detect_lang(tmp.path(), None), Adapter::Sh);
    }
}

pub fn detect_lang(path: &Path, flag: Option<&str>) -> Adapter {
    if let Some(l) = flag {
        return Adapter::from_name(l);
    }

    if let Ok(l) = std::env::var("RUNT_LANG") {
        return Adapter::from_name(&l);
    }

    if let Ok(content) = std::fs::read_to_string(path) {
        if let Some(first) = content.lines().next() {
            if let Some(adapter) = Adapter::from_shebang(first) {
                return adapter;
            }
        }
    }

    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        return Adapter::from_extension(ext);
    }

    Adapter::Sh
}
