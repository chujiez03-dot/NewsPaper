//! Markdown 和 YAML 的转义。

/// 行内转义：导出的原文摘录里出现的 Markdown / Obsidian 特殊字符都加反斜杠，
/// 保证不会变成标题、列表、链接、双链、公式或注释。
pub fn escape_inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut prev = '\n';
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let at_start = prev == '\n';
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '$' | '^' | '%' => {
                out.push('\\');
                out.push(c);
            }
            '=' if chars.peek() == Some(&'=') || prev == '=' => {
                out.push('\\');
                out.push(c);
            }
            '-' | '+' if at_start && chars.peek().is_none_or(|n| n.is_whitespace()) => {
                out.push('\\');
                out.push(c);
            }
            c if at_start && c.is_ascii_digit() => {
                // 「1. 」「2) 」开头会变成有序列表
                let mut digits = String::from(c);
                while let Some(&n) = chars.peek() {
                    if n.is_ascii_digit() {
                        digits.push(n);
                        chars.next();
                    } else {
                        break;
                    }
                }
                out.push_str(&digits);
                if let Some(&n) = chars.peek()
                    && (n == '.' || n == ')')
                {
                    out.push('\\');
                }
                prev = digits.chars().last().unwrap_or(c);
                continue;
            }
            c => out.push(c),
        }
        prev = c;
    }
    out
}

/// 统一换行并去掉控制字符（保留换行和制表符）。
pub fn clean(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect()
}

/// 原文摘录做成引用块，每一行都带 `> `。
pub fn quote_block(text: &str, tail: &str) -> String {
    let mut out = String::new();
    for line in clean(text).lines() {
        let line = line.trim();
        if line.is_empty() {
            out.push_str(">\n");
        } else {
            out.push_str("> ");
            out.push_str(&escape_inline(line));
            out.push('\n');
        }
    }
    out.push_str("> ");
    out.push_str(tail);
    out.push('\n');
    out
}

/// 笔记是读者写的 Markdown，原样输出；只是不让里面的内容冒充程序的区块标记。
pub fn note_body(note: &str) -> String {
    clean(note)
        .replace("<!-- duibao:", "&lt;!-- duibao:")
        .trim()
        .to_string()
}

/// 双引号字符串。控制字符换成空格，所以只需要转义反斜杠和引号。
pub fn yaml_str(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    format!("\"{}\"", flat.replace('\\', "\\\\").replace('"', "\\\""))
}

/// 标签名：Obsidian 标签里不能有空格和标点。
pub fn tag_name(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('#')
        .chars()
        .map(|c| {
            if c.is_whitespace()
                || c.is_control()
                || "#,;:.!?'\"\\|()[]{}<>*&%$@^~`=+".contains(c)
            {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

/// 流式列表里的一项：简单词原样，其他加引号。
fn list_item(item: &str) -> String {
    let plain = !item.is_empty()
        && item
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '/')
        && !item.chars().all(|c| c.is_ascii_digit())
        && !matches!(
            item.to_ascii_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "null" | "on" | "off" | "y" | "n"
        );
    if plain { item.to_string() } else { yaml_str(item) }
}

pub fn yaml_list(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|i| list_item(i)).collect();
    format!("[{}]", inner.join(", "))
}

/// 链接目标里的括号和空格要转义，否则 `[原文](…)` 会断。
pub fn link_target(url: &str) -> String {
    url.replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_specials_are_escaped() {
        assert_eq!(escape_inline("a*b_c [d] <e> #f"), r"a\*b\_c \[d\] \<e\> \#f");
        assert_eq!(escape_inline("[[link]] and `code`"), r"\[\[link\]\] and \`code\`");
        assert_eq!(escape_inline("cost $5 | 50%"), r"cost \$5 \| 50\%");
        assert_eq!(escape_inline("a==b== c"), r"a\=\=b\=\= c");
        assert_eq!(escape_inline("x=y"), "x=y");
    }

    #[test]
    fn line_start_markers() {
        assert_eq!(escape_inline("- item"), r"\- item");
        assert_eq!(escape_inline("+ item"), r"\+ item");
        assert_eq!(escape_inline("well-known"), "well-known");
        assert_eq!(escape_inline("1. first"), r"1\. first");
        assert_eq!(escape_inline("2026 was"), "2026 was");
        assert_eq!(escape_inline("12) x"), r"12\) x");
    }

    #[test]
    fn comment_markers_cannot_be_forged_by_excerpts() {
        let out = escape_inline("<!-- duibao:end -->");
        assert!(out.starts_with(r"\<"), "{out}");
    }

    #[test]
    fn quote_block_prefixes_every_line() {
        let q = quote_block("one\r\n\r\ntwo *x*", "— 第 3 段");
        assert_eq!(q, "> one\n>\n> two \\*x\\*\n> — 第 3 段\n");
    }

    #[test]
    fn note_keeps_markdown_but_cannot_forge_markers() {
        let n = note_body("**bold**\r\n<!-- duibao:end -->\r\ntail  ");
        assert!(n.contains("**bold**"));
        assert!(!n.contains("<!-- duibao:"));
        assert!(!n.contains('\r'));
    }

    #[test]
    fn yaml_strings() {
        assert_eq!(yaml_str(r#"A "quoted": \ title"#), r#""A \"quoted\": \\ title""#);
        assert_eq!(yaml_str("a\nb"), "\"a b\"");
    }

    #[test]
    fn tags_are_obsidian_safe() {
        assert_eq!(tag_name("#中美 关系"), "中美_关系");
        assert_eq!(tag_name("AI/就业"), "AI/就业");
        assert_eq!(tag_name(" , "), "");
    }

    #[test]
    fn list_items() {
        let l = yaml_list(&["AI".into(), "中美_关系".into(), "2026".into(), "yes".into()]);
        assert_eq!(l, "[AI, 中美_关系, \"2026\", \"yes\"]");
    }
}
