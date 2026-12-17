//! 程序管理的区块：`<!-- duibao:begin … -->` 到 `<!-- duibao:end -->`。
//! 区块外（frontmatter 里读者加的键、「我的补充」、任何别的内容）逐字保留。

pub const BEGIN: &str =
    "<!-- duibao:begin 以下由读报自动生成，重新导出时会被改写；请把自己的内容写在最后的「我的补充」里 -->";
pub const END: &str = "<!-- duibao:end -->";
const BEGIN_PREFIX: &str = "<!-- duibao:begin";
/// 新文件末尾的手写区。
pub const MINE: &str = "\n## 我的补充\n\n";

/// 已有文件拆成的几块。
#[derive(Debug, PartialEq)]
pub struct Parts<'a> {
    /// 两条 `---` 之间
    pub front: &'a str,
    /// frontmatter 结束到区块开始之间（通常为空）
    pub middle: &'a str,
    /// 区块结束之后的全部
    pub after: &'a str,
}

/// `text` 已经统一成 `\n` 换行。出错时返回原因。
pub fn split(text: &str) -> Result<Parts<'_>, &'static str> {
    let rest = text.strip_prefix("---\n").ok_or("文件开头没有 frontmatter")?;
    let mut front_end = None;
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            front_end = Some((at, at + line.len()));
            break;
        }
        at += line.len();
    }
    let (front_end, body_start) = front_end.ok_or("frontmatter 没有结束的 ---")?;
    let front = &rest[..front_end];
    let body = &rest[body_start..];

    let mut begin = Vec::new();
    let mut end = Vec::new();
    let mut at = 0;
    for line in body.split_inclusive('\n') {
        let t = line.trim_end();
        if t.starts_with(BEGIN_PREFIX) {
            begin.push((at, at + line.len()));
        } else if t == END {
            end.push((at, at + line.len()));
        }
        at += line.len();
    }
    match (begin.as_slice(), end.as_slice()) {
        ([b], [e]) if b.1 <= e.0 => Ok(Parts {
            front,
            middle: &body[..b.0],
            after: &body[e.1..],
        }),
        ([], []) => Err("区块标记不见了"),
        _ => Err("区块标记被改坏了（缺少、重复或顺序颠倒）"),
    }
}

/// 拼出完整文件。`block` 以换行结尾。
pub fn assemble(front: &str, middle: &str, block: &str, after: &str) -> String {
    let mut out = String::with_capacity(front.len() + block.len() + after.len() + 160);
    out.push_str("---\n");
    out.push_str(front);
    out.push_str("---\n");
    out.push_str(middle);
    out.push_str(BEGIN);
    out.push('\n');
    out.push_str(block);
    out.push_str(END);
    out.push('\n');
    out.push_str(after);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_reassembles_without_touching_the_outside() {
        let text = assemble("a: 1\n", "", "body\n", "\n## 我的补充\n\n我写的\n");
        let p = split(&text).unwrap();
        assert_eq!(p.front, "a: 1\n");
        assert_eq!(p.middle, "");
        assert_eq!(p.after, "\n## 我的补充\n\n我写的\n");
        assert_eq!(assemble(p.front, p.middle, "body\n", p.after), text);
    }

    #[test]
    fn broken_markers_are_refused() {
        let ok = assemble("a: 1\n", "", "x\n", "tail\n");
        let no_end = ok.replace(&format!("{END}\n"), "");
        let no_begin = ok.replace(&format!("{BEGIN}\n"), "");
        let twice = format!("{ok}{END}\n");
        let swapped = format!("---\na: 1\n---\n{END}\n{BEGIN}\n");
        for broken in [no_end, no_begin, twice, swapped] {
            assert!(split(&broken).is_err(), "{broken}");
        }
        assert!(split("no front\n").is_err());
        assert!(split("---\na: 1\nno close\n").is_err());
    }

    #[test]
    fn marker_text_inside_a_quote_line_is_not_a_marker() {
        let text = assemble("a: 1\n", "", "> x <!-- duibao:end --> y\n", "");
        assert!(split(&text).is_ok());
    }
}
