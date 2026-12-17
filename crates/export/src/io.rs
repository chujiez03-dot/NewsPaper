//! 读写文件：只扫描开头、先写临时文件再替换、替换前核对目标没被改过。

use crate::front::Front;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 扫描时每个文件只读开头这么多字节。
pub const HEAD_BYTES: usize = 2048;

#[derive(Debug, Clone)]
pub struct Found {
    pub path: PathBuf,
    pub kind: String,
}

/// 文件夹里本程序生成的文件，按 `duibao_id` 索引。
pub struct Scan {
    pub files: HashMap<String, Found>,
}

fn head_of(path: &Path) -> io::Result<String> {
    let mut buf = Vec::with_capacity(HEAD_BYTES);
    fs::File::open(path)?.take(HEAD_BYTES as u64).read_to_end(&mut buf)?;
    let full = buf.len() == HEAD_BYTES;
    // 读满时最后一行可能被截断，丢掉它
    let text = String::from_utf8_lossy(&buf).into_owned();
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    Ok(match (full, text.rfind('\n')) {
        (true, Some(i)) => text[..=i].to_string(),
        (true, None) => String::new(),
        _ => text,
    })
}

fn identify(head: &str) -> Option<(String, String)> {
    let rest = head.strip_prefix("---\n")?;
    let end = rest
        .split_inclusive('\n')
        .scan(0usize, |at, l| {
            let start = *at;
            *at += l.len();
            Some((start, l))
        })
        .find(|(_, l)| l.trim_end() == "---")
        .map(|(s, _)| s)
        .unwrap_or(rest.len());
    let front = Front::parse(&rest[..end]);
    Some((front.scalar("duibao_id")?, front.scalar("type").unwrap_or_default()))
}

/// 递归找出文件夹里所有带 `duibao_id` 的 .md。隐藏文件夹（`.obsidian` 等）和符号链接不进。
/// 同一个 id 有多份时取路径排在最前的。
pub fn scan(root: &Path) -> Scan {
    let mut files: HashMap<String, Found> = HashMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = read.filter_map(Result::ok).collect();
        entries.sort_by_key(|e| e.file_name());
        let mut dirs = Vec::new();
        for entry in entries {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if kind.is_dir() && !hidden {
                dirs.push(path);
            } else if kind.is_file()
                && !hidden
                && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))
                && let Ok(head) = head_of(&path)
                && let Some((id, kind)) = identify(&head)
            {
                match files.get(&id) {
                    Some(old) if old.path <= path => {}
                    _ => {
                        files.insert(id, Found { path, kind });
                    }
                }
            }
        }
        // 栈后进先出，倒着放以保持字典序
        stack.extend(dirs.into_iter().rev());
    }
    Scan { files }
}

/// 读到的旧文件：留着原始字节，替换前用来核对。
pub struct Existing {
    pub raw: Vec<u8>,
    /// 去掉 BOM、统一成 `\n`
    pub text: String,
    mtime: Option<SystemTime>,
}

pub fn read_existing(path: &Path) -> io::Result<Option<Existing>> {
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mtime = fs::metadata(path).and_then(|m| m.modified()).ok();
    let text = String::from_utf8(raw.clone())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "不是 UTF-8 文本"))?;
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    Ok(Some(Existing { raw, text, mtime }))
}

pub enum Replace {
    Done,
    /// 不写，原因给用户看
    Skipped(String),
}

/// 写临时文件，核对后改名替换。`existing` 是读到的旧文件，没有就是新建。
/// `before_replace` 在核对之前调用（测试用来模拟读者同时改文件）。
pub fn replace(
    path: &Path,
    existing: Option<&Existing>,
    text: &str,
    before_replace: &dyn Fn(&Path),
) -> io::Result<Replace> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".duibao-{}.tmp", std::process::id()));
    let result = (|| {
        fs::write(&tmp, text.as_bytes())?;
        before_replace(path);
        match existing {
            Some(old) => {
                let now = fs::metadata(path).and_then(|m| m.modified()).ok();
                let same = now == old.mtime && fs::read(path).ok().as_deref() == Some(&old.raw[..]);
                if !same {
                    return Ok(Replace::Skipped(
                        "导出过程中这个文件被改动了，没有覆盖；下次导出会再处理".into(),
                    ));
                }
            }
            None if path.exists() => {
                return Ok(Replace::Skipped("导出过程中出现了同名文件，没有覆盖".into()));
            }
            None => {}
        }
        fs::rename(&tmp, path)?;
        Ok(Replace::Done)
    })();
    if tmp.exists() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) -> PathBuf {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn finds_ours_by_id_anywhere_and_only_reads_the_head() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        // 正文很大：只读前 2 KB 也能认出
        let big = format!("---\nduibao_id: \"a\"\ntype: wsj-article\n---\n{}", "x".repeat(5_000_000));
        let a = write(r, "深/一层/改过名.md", &big);
        // id 在 2 KB 之后：不认
        let late = format!("---\nnote: {}\nduibao_id: \"late\"\n---\n", "y".repeat(3000));
        write(r, "late.md", &late);
        write(r, "plain.md", "没有 frontmatter\n");
        write(r, "other.txt", "---\nduibao_id: \"t\"\n---\n");
        write(r, ".obsidian/hidden.md", "---\nduibao_id: \"h\"\n---\n");
        write(r, "crlf.md", "---\r\nduibao_id: \"c\"\r\ntype: wsj-issue\r\n---\r\n");
        let found = scan(r).files;
        let mut ids: Vec<_> = found.keys().cloned().collect();
        ids.sort();
        assert_eq!(ids, ["a", "c"]);
        assert_eq!(found["a"].path, a);
        assert_eq!(found["a"].kind, "wsj-article");
        assert_eq!(found["c"].kind, "wsj-issue");
    }

    #[test]
    fn a_copy_never_hijacks_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let text = "---\nduibao_id: \"a\"\n---\n";
        let first = write(dir.path(), "a/原本.md", text);
        write(dir.path(), "b/副本.md", text);
        assert_eq!(scan(dir.path()).files["a"].path, first);
    }

    #[test]
    fn replace_refuses_when_the_target_changed_or_appeared() {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "x.md", "old");
        let existing = read_existing(&p).unwrap().unwrap();
        fs::write(&p, "reader edit").unwrap();
        let out = replace(&p, Some(&existing), "new", &|_| {}).unwrap();
        assert!(matches!(out, Replace::Skipped(_)));
        assert_eq!(fs::read_to_string(&p).unwrap(), "reader edit");

        let q = dir.path().join("fresh.md");
        let out = replace(&q, None, "new", &|p| fs::write(p, "appeared").unwrap()).unwrap();
        assert!(matches!(out, Replace::Skipped(_)));
        assert_eq!(fs::read_to_string(&q).unwrap(), "appeared");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2, "没有残留临时文件");
    }
}
