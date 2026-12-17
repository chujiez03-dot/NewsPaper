//! M9「关于」页的命令：软件版本、第三方组件清单、许可证文本。全部读安装目录里的本地文件，不联网。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

type CmdResult<T> = Result<T, String>;

/// 一次最多给界面这么多字符，避免一下子塞进 2 MB 的文字。
const CHUNK: usize = 60_000;
const MISSING: &str = "没有找到许可证文件，请重新安装读报。";

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Component {
    name: String,
    version: String,
    license: String,
    #[serde(rename = "use")]
    usage: String,
    /// 相对许可证目录；文件夹时把里面的文本文件依次拼起来
    file: String,
}

#[derive(Serialize)]
pub(crate) struct AboutInfo {
    name: String,
    version: String,
    components: Vec<Component>,
}

#[derive(Serialize)]
pub(crate) struct LicenseText {
    text: String,
    /// 还有下文时，下一次从这里（字符序号）读
    next: Option<usize>,
}

fn license_dir(app: &AppHandle) -> PathBuf {
    if cfg!(debug_assertions) {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/licenses");
    }
    app.path().resource_dir().unwrap_or_default().join("licenses")
}

fn components(dir: &std::path::Path) -> Vec<Component> {
    std::fs::read_to_string(dir.join("components.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub(crate) fn about_info(app: AppHandle) -> AboutInfo {
    AboutInfo {
        name: "读报".into(),
        version: app.package_info().version.to_string(),
        components: components(&license_dir(&app)),
    }
}

/// 读清单里某一项的许可证文本。只认清单里列出的名字，不接受任意路径。
fn read_text(dir: &std::path::Path, file: &str) -> Option<String> {
    let known = components(dir).into_iter().any(|c| c.file == file);
    if !known {
        return None;
    }
    let path = dir.join(file);
    if path.is_dir() {
        let mut names: Vec<_> = std::fs::read_dir(&path)
            .ok()?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let mut out = String::new();
        for name in names {
            if let Ok(text) = std::fs::read_to_string(path.join(&name)) {
                out.push_str(&format!("==== {name} ====\n{}\n\n", text.trim()));
            }
        }
        return (!out.is_empty()).then_some(out);
    }
    std::fs::read_to_string(path).ok()
}

fn chunk(text: &str, from: usize) -> LicenseText {
    let mut it = text.chars().skip(from);
    let piece: String = it.by_ref().take(CHUNK).collect();
    let got = piece.chars().count();
    let next = it.next().is_some().then_some(from + got);
    LicenseText { text: piece, next }
}

#[tauri::command]
pub(crate) fn read_license(app: AppHandle, file: String, from: usize) -> CmdResult<LicenseText> {
    let text = read_text(&license_dir(&app), &file).ok_or(MISSING)?;
    Ok(chunk(&text, from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_cover_the_text_exactly() {
        let text: String = "读报abc\n".repeat(30_000);
        let (mut from, mut joined) = (0, String::new());
        loop {
            let c = chunk(&text, from);
            joined.push_str(&c.text);
            match c.next {
                Some(n) => from = n,
                None => break,
            }
        }
        assert_eq!(joined, text);
    }

    #[test]
    fn only_listed_files_are_readable() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("components.json"),
            r#"[{"name":"甲","version":"1","license":"MIT","use":"测试","file":"a.txt"}]"#,
        )
        .unwrap();
        std::fs::write(dir.path().join("a.txt"), "甲的许可证").unwrap();
        std::fs::write(dir.path().join("secret.txt"), "不该读到").unwrap();
        assert_eq!(read_text(dir.path(), "a.txt").as_deref(), Some("甲的许可证"));
        assert!(read_text(dir.path(), "secret.txt").is_none());
        assert!(read_text(dir.path(), "../secret.txt").is_none());
    }

    #[test]
    fn folder_entries_join_their_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("components.json"),
            r#"[{"name":"乙","version":"","license":"BSD","use":"测试","file":"sub"}]"#,
        )
        .unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("sub/b.txt"), "第二").unwrap();
        std::fs::write(dir.path().join("sub/a.txt"), "第一").unwrap();
        let text = read_text(dir.path(), "sub").unwrap();
        assert!(text.find("第一").unwrap() < text.find("第二").unwrap());
    }

    #[test]
    fn shipped_components_all_resolve() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/licenses");
        for c in components(&dir) {
            // 这两项由 fetch-resources.ps1 下载，还没下载时跳过
            let fetched = c.file == "pdfium" || c.file == "ECDICT-LICENSE.txt";
            if fetched && !dir.join(&c.file).exists() {
                continue;
            }
            assert!(read_text(&dir, &c.file).is_some(), "{} 的许可证读不到", c.name);
        }
    }
}
