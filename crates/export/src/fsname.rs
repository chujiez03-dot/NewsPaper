//! 文件名：去掉 Windows 不允许的字符、保留名、过长、重名。

const ILLEGAL: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
/// Obsidian 的双链和块引用不接受的字符，文件名里也一并去掉，保证 `[[文件名]]` 总是有效。
const LINK_UNSAFE: &[char] = &['[', ']', '#', '^'];
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// 单个文件名（不含扩展名）的字数上限。
pub const MAX_STEM: usize = 80;

/// 清洗成可用的文件名（不含扩展名），最多 `max_chars` 个字符（按 Unicode 字符计）。
pub fn sanitize(name: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in name.chars() {
        let c = if !c.is_whitespace() && (ILLEGAL.contains(&c) || LINK_UNSAFE.contains(&c) || c.is_control()) {
            '_'
        } else {
            c
        };
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    let mut out: String = out.chars().take(max_chars.max(1)).collect();
    // Windows 不允许以点或空格结尾；以点开头的文件在 Obsidian 里是隐藏的
    out = out.trim_end_matches(['.', ' ']).to_string();
    out = out.trim_start_matches('.').to_string();
    if out.is_empty() {
        return "_".into();
    }
    let head = out.split('.').next().unwrap_or("").trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(head)) {
        out.insert(0, '_');
    }
    out
}

/// 第 `n` 个候选名：1 是原名，之后 `名字 (2)`、`名字 (3)`……
pub fn numbered(stem: &str, n: u32) -> String {
    if n <= 1 {
        stem.to_string()
    } else {
        format!("{stem} ({n})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_every_illegal_character() {
        let cleaned = sanitize(r#"a\b/c:d*e?f"g<h>i|j"#, 80);
        assert_eq!(cleaned, "a_b_c_d_e_f_g_h_i_j");
    }

    #[test]
    fn link_unsafe_and_control_characters() {
        assert_eq!(sanitize("a[b]c#d^e\u{7}f", 80), "a_b_c_d_e_f");
    }

    #[test]
    fn trailing_dots_spaces_and_blank_names() {
        assert_eq!(sanitize("Title... ", 80), "Title");
        assert_eq!(sanitize("  ", 80), "_");
        assert_eq!(sanitize("...", 80), "_");
        assert_eq!(sanitize("..", 80), "_");
        assert_eq!(sanitize(".hidden", 80), "hidden");
    }

    #[test]
    fn whitespace_runs_collapse() {
        assert_eq!(sanitize("A1\t Big \n Story", 80), "A1 Big Story");
    }

    #[test]
    fn reserved_device_names() {
        assert_eq!(sanitize("CON", 80), "_CON");
        assert_eq!(sanitize("nul.txt", 80), "_nul.txt");
        assert_eq!(sanitize("com1", 80), "_com1");
        assert_eq!(sanitize("Console", 80), "Console");
    }

    #[test]
    fn truncates_by_characters_not_bytes() {
        let long = "港".repeat(200);
        let cut = sanitize(&long, 80);
        assert_eq!(cut.chars().count(), 80);
        // 截断后落在句点或空格上也要再清理
        assert_eq!(sanitize("abc def. ghi", 8), "abc def");
    }

    #[test]
    fn numbering() {
        assert_eq!(numbered("A1 x", 1), "A1 x");
        assert_eq!(numbered("A1 x", 2), "A1 x (2)");
    }
}
