// A line lexer keeps streaming and incomplete snippets cheap. Unmatched
// text is always emitted verbatim, including every operator and tab.
use crate::theme::*;
use regex::Regex;
use std::sync::LazyLock;
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
    "(?:\\.|[^"\\])*" | '(?:\\.|[^'\\])*' | `[^`]*` |
    // | \# | -- | /\*.*?\*/ | <!--.*?--> |
    [a-zA-Z_$][\w$]* | \b\d+(?:\.\d+)?\b
"#,
    )
    .unwrap()
});
pub fn highlight(t: &str, lang: &str) -> Row {
    let lang = lang.to_ascii_lowercase();
    if matches!(lang.as_str(), "diff" | "patch") {
        return line(
            t,
            match t.chars().next() {
                Some('+') => ADD,
                Some('-') => DEL,
                Some('@') => CYAN,
                _ => TEXT,
            },
        );
    }
    let hash = matches!(
        lang.as_str(),
        "py" | "python" | "yaml" | "yml" | "toml" | "sh" | "bash" | "shell" | "zsh"
    );
    let sql = lang == "sql";
    if !hash
        && !sql
        && !matches!(
            lang.as_str(),
            "rust"
                | "rs"
                | "ts"
                | "tsx"
                | "typescript"
                | "js"
                | "jsx"
                | "javascript"
                | "json"
                | "html"
                | "css"
                | "solidity"
                | "sol"
        )
    {
        return line(t, TEXT);
    }
    let mut out = Row::default();
    let mut start = 0;
    for m in TOKEN.find_iter(t) {
        let word = m.as_str();
        let rest = &t[m.end()..];
        let comment = match word {
            "#" => hash,
            "--" => sql,
            "//" => !hash && !sql,
            _ => false,
        };
        let color = if comment || word.starts_with("/*") || word.starts_with("<!--") {
            MUTED
        } else if rest.trim_start().starts_with(':')
            || t[..m.start()].ends_with(['<', '/']) && lang == "html"
        {
            CYAN
        } else if word.starts_with(['"', '\'', '`']) {
            OK
        } else if word.starts_with(|c: char| c.is_ascii_digit())
            || matches!(word, "true" | "false" | "null" | "None" | "True" | "False")
        {
            AMBER
        } else if matches!(
            word.to_ascii_lowercase().as_str(),
            "fn" | "pub"
                | "let"
                | "mut"
                | "use"
                | "impl"
                | "struct"
                | "enum"
                | "trait"
                | "match"
                | "as"
                | "mod"
                | "const"
                | "var"
                | "function"
                | "return"
                | "import"
                | "from"
                | "export"
                | "async"
                | "await"
                | "if"
                | "else"
                | "for"
                | "in"
                | "while"
                | "break"
                | "continue"
                | "type"
                | "interface"
                | "class"
                | "new"
                | "def"
                | "try"
                | "except"
                | "raise"
                | "with"
                | "echo"
                | "do"
                | "done"
                | "then"
                | "fi"
                | "select"
                | "where"
                | "join"
                | "on"
                | "insert"
                | "into"
                | "update"
                | "set"
                | "delete"
                | "create"
                | "table"
                | "order"
                | "by"
                | "and"
                | "or"
                | "contract"
                | "pragma"
                | "public"
                | "external"
                | "returns"
                | "view"
                | "mapping"
        ) {
            KEYWORD
        } else if rest.trim_start().starts_with('(') || word.starts_with(char::is_uppercase) {
            PATH
        } else {
            continue;
        };
        if m.start() > start {
            out.push_span(s(&t[start..m.start()], TEXT))
        }
        if comment {
            out.push_span(s(&t[m.start()..], color));
            return out;
        }
        out.push_span(s(word, color));
        start = m.end();
    }
    if start < t.len() {
        out.push_span(s(&t[start..], TEXT))
    }
    out
}
