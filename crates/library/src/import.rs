//! 暂存、去重、入库、删除一期。

use crate::{Error, Library, Result, enum_str, html, now, paths};
use duibao_contracts::article::Article;
use duibao_contracts::issue::IssueManifest;
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// 文件改名；单独成类型，测试里用来模拟失败。
pub(crate) type Rename<'a> = dyn Fn(&Path, &Path) -> std::io::Result<()> + 'a;

pub(crate) const STAGING_DIR: &str = ".导入中";
/// 每个导入会话的文件夹里都有这个文件，会话进行期间被独占打开；打开资料库时靠它
/// 区分「还在进行」和「已经结束」。
pub(crate) const SESSION_FILE: &str = ".会话";
pub(crate) const TRASH_DIR: &str = "回收站";

/// `stage` 的结果。
#[derive(Debug)]
pub enum Stage {
    /// 这个文件已经入库过。
    Duplicate {
        issue_id: i64,
    },
    New(Staging),
}

/// 一次进行中的导入。调用方把页面图和裁图写进 [`Staging::dir`]，再交给
/// [`Library::commit`]；不提交就丢弃，临时文件随之删除。
#[derive(Debug)]
pub struct Staging {
    dir: PathBuf,
    hash: String,
    committed: bool,
    /// 文件夹已经挪走：旧路径不再归这次导入，丢弃时不能去删它
    released: bool,
    /// 会话标记文件的独占句柄；提交或丢弃前先放掉
    lock: Option<File>,
}

impl Staging {
    /// 本期文件夹（临时位置）。importer 的 out_dir 和裁图都用它。
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// 已复制进来的原版 PDF。
    pub fn pdf(&self) -> PathBuf {
        self.dir.join("原版.pdf")
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        self.lock = None;
        if !self.committed && !self.released {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

/// 创建会话标记并独占打开（Windows 上别人删不掉它）。
fn open_session(dir: &Path) -> Result<File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
    Ok(options.open(dir.join(SESSION_FILE))?)
}

/// 清理上次留下的、已经结束的导入会话；还在进行的和来历不明的文件夹不动。
pub(crate) fn clean_staging(root: &Path) {
    let Ok(entries) = fs::read_dir(root.join(STAGING_DIR)) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let marker = dir.join(SESSION_FILE);
        if !marker.exists() {
            eprintln!("导入暂存区里有来历不明的文件夹，已保留：{}", dir.display());
            continue;
        }
        // 还在进行的会话占着标记文件，删不掉
        if fs::remove_file(&marker).is_ok() {
            if let Err(e) = fs::remove_dir_all(&dir) {
                eprintln!("清理导入暂存失败：{}（{e}）", dir.display());
            }
        }
    }
}

/// 分块复制并算 SHA-256，不把整个 PDF 读进内存。
fn copy_and_hash(from: &Path, to: &Path) -> Result<String> {
    let mut input = File::open(from)?;
    let mut output = File::create(to)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        output.write_all(&buffer[..n])?;
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn issue_by_hash(conn: &Connection, hash: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row("SELECT id FROM issues WHERE file_hash = ?1", [hash], |r| {
            r.get(0)
        })
        .optional()?)
}

/// 目录顺序：按清单里版块和文章的顺序，清单没列到的排在后面。
pub(crate) fn positions(manifest: &IssueManifest, articles: &[Article]) -> Vec<i64> {
    let listed: HashMap<&str, i64> = manifest
        .sections
        .iter()
        .flat_map(|s| &s.article_slugs)
        .enumerate()
        .map(|(i, slug)| (slug.as_str(), i as i64))
        .collect();
    articles
        .iter()
        .enumerate()
        .map(|(i, a)| {
            listed
                .get(a.slug.as_str())
                .copied()
                .unwrap_or((listed.len() + i) as i64)
        })
        .collect()
}

/// 每篇文章的 HTML 文件名（不重名）。
pub(crate) fn html_names(articles: &[Article]) -> Vec<String> {
    let mut used = HashSet::new();
    articles
        .iter()
        .map(|a| {
            let base = paths::safe_name(&a.slug);
            let mut name = base.clone();
            let mut n = 2;
            while !used.insert(name.to_lowercase()) {
                name = format!("{base}-{n}");
                n += 1;
            }
            format!("{name}.html")
        })
        .collect()
}

/// 插入或更新一篇文章，连同段落、插图和全文索引。`id` 为 None 时新建。
/// 更新时不动收藏和稍后读。
pub(crate) fn write_article(
    conn: &Connection,
    issue_id: i64,
    id: Option<i64>,
    a: &Article,
    position: i64,
    html_path: &str,
) -> Result<i64> {
    let values = params![
        id,
        issue_id,
        a.slug,
        a.title,
        a.subtitle,
        serde_json::to_string(&a.authors)?,
        a.page_label,
        a.section,
        position,
        serde_json::to_string(&a.regions)?,
        a.word_count,
        f64::from(a.confidence),
        serde_json::to_string(&a.warnings)?,
        html_path,
    ];
    conn.execute(
        "INSERT INTO articles (id, issue_id, slug, title, subtitle, authors, page_label, section,
                               position, regions, word_count, confidence, warnings, html_path)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
         ON CONFLICT(id) DO UPDATE SET slug=?3, title=?4, subtitle=?5, authors=?6, page_label=?7,
           section=?8, position=?9, regions=?10, word_count=?11, confidence=?12, warnings=?13,
           html_path=?14",
        values,
    )?;
    let id = id.unwrap_or_else(|| conn.last_insert_rowid());

    conn.execute("DELETE FROM paragraphs WHERE article_id = ?1", [id])?;
    conn.execute("DELETE FROM figures WHERE article_id = ?1", [id])?;
    conn.execute("DELETE FROM articles_fts WHERE rowid = ?1", [id])?;

    let mut body: Vec<&str> = a.subtitle.as_deref().into_iter().collect();
    let mut insert = conn.prepare_cached(
        "INSERT INTO paragraphs (article_id, pid, position, kind, text, regions)
         VALUES (?1,?2,?3,?4,?5,?6)",
    )?;
    for (i, p) in a.paragraphs.iter().enumerate() {
        insert.execute(params![
            id,
            p.id,
            i as i64,
            enum_str(p.kind)?,
            p.text,
            serde_json::to_string(&p.regions)?,
        ])?;
        body.push(&p.text);
    }
    let mut insert = conn.prepare_cached(
        "INSERT INTO figures (article_id, fid, kind, is_lead, after_pid, path, width_px,
                              height_px, caption, credit, source)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
    )?;
    for f in &a.figures {
        insert.execute(params![
            id,
            f.id,
            enum_str(f.kind)?,
            f.is_lead,
            f.after_paragraph,
            f.path,
            f.width_px,
            f.height_px,
            f.caption,
            f.credit,
            serde_json::to_string(&f.source)?,
        ])?;
    }
    conn.execute(
        "INSERT INTO articles_fts (rowid, title, body) VALUES (?1, ?2, ?3)",
        params![id, a.title, body.join("\n")],
    )?;
    Ok(id)
}

pub(crate) fn write_pages(
    conn: &Connection,
    issue_id: i64,
    manifest: &IssueManifest,
) -> Result<()> {
    conn.execute("DELETE FROM pages WHERE issue_id = ?1", [issue_id])?;
    let mut insert = conn.prepare_cached(
        "INSERT INTO pages (issue_id, position, label, kind, thumbnail_path, image_path)
         VALUES (?1,?2,?3,?4,?5,?6)",
    )?;
    for (i, p) in manifest.pages.iter().enumerate() {
        insert.execute(params![
            issue_id,
            i as i64,
            p.label,
            enum_str(p.kind)?,
            p.thumbnail_path,
            p.image_path,
        ])?;
    }
    Ok(())
}

impl Library {
    /// 查重并把 PDF 复制到临时文件夹。
    pub fn stage(&self, pdf: &Path) -> Result<Stage> {
        let parent = self.root.join(STAGING_DIR);
        fs::create_dir_all(&parent)?;
        let stamp = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
        let dir = paths::unused(&parent, &format!("{stamp:x}"));
        fs::create_dir(&dir)?;
        // 出错或查到重复时，丢弃 staging 即删除临时目录
        let mut staging = Staging {
            dir,
            hash: String::new(),
            committed: false,
            released: false,
            lock: None,
        };
        staging.lock = Some(open_session(&staging.dir)?);
        staging.hash = copy_and_hash(pdf, &staging.pdf())?;
        Ok(match issue_by_hash(&self.conn, &staging.hash)? {
            Some(issue_id) => Stage::Duplicate { issue_id },
            None => Stage::New(staging),
        })
    }

    /// 写文章 HTML、本期.json，把文件夹挪到最终位置并写数据库。返回期 ID。
    pub fn commit(
        &mut self,
        staging: Staging,
        manifest: &IssueManifest,
        articles: &[Article],
    ) -> Result<i64> {
        self.commit_with(staging, manifest, articles, &|a, b| fs::rename(a, b))
    }

    pub(crate) fn commit_with(
        &mut self,
        mut staging: Staging,
        manifest: &IssueManifest,
        articles: &[Article],
        rename: &Rename<'_>,
    ) -> Result<i64> {
        if let Some(id) = issue_by_hash(&self.conn, &staging.hash)? {
            return Ok(id);
        }
        let conflict: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM issues WHERE paper = ?1 AND date = ?2",
                [&manifest.paper, &manifest.date],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(issue_id) = conflict {
            return Err(Error::DateConflict {
                issue_id,
                date: manifest.date.clone(),
            });
        }
        // 会话标记不进入期文件夹
        staging.lock = None;
        let _ = fs::remove_file(staging.dir.join(SESSION_FILE));
        let (target, folder) = paths::issue_folder(&self.root, &manifest.date, &manifest.paper)?;

        let names = html_names(articles);
        fs::create_dir_all(staging.dir.join("文章"))?;
        for (a, name) in articles.iter().zip(&names) {
            fs::write(staging.dir.join("文章").join(name), html::render(a))?;
        }
        fs::write(
            staging.dir.join("本期.json"),
            serde_json::to_vec_pretty(manifest)?,
        )?;

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO issues (paper, date, weekend, volume, number, file_hash, folder, status,
                                 whats_news, imported_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,'ready',?8,?9)",
            params![
                manifest.paper,
                manifest.date,
                manifest.weekend,
                manifest.volume,
                manifest.number,
                staging.hash,
                folder,
                serde_json::to_string(&manifest.whats_news)?,
                now(),
            ],
        )?;
        let issue_id = tx.last_insert_rowid();
        write_pages(&tx, issue_id, manifest)?;
        for ((a, name), position) in articles
            .iter()
            .zip(&names)
            .zip(positions(manifest, articles))
        {
            let path = format!("{folder}/文章/{name}");
            write_article(&tx, issue_id, None, a, position, &path)?;
        }

        // 先挪文件夹再提交：挪不动就回滚，提交失败就挪回去
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        rename(&staging.dir, &target)?;
        staging.released = true;
        if let Err(e) = tx.commit() {
            return Err(match rename(&target, &staging.dir) {
                Ok(()) => {
                    staging.released = false;
                    e.into()
                }
                Err(back) => Error::RollbackFailed {
                    first: e.to_string(),
                    second: back.to_string(),
                    path: target.display().to_string(),
                },
            });
        }
        staging.committed = true;

        // 原版只读保留；设置失败不影响入库
        let pdf = target.join("原版.pdf");
        if let Ok(meta) = fs::metadata(&pdf) {
            let mut permissions = meta.permissions();
            permissions.set_readonly(true);
            let _ = fs::set_permissions(&pdf, permissions);
        }
        Ok(issue_id)
    }

    /// 删除一期：文件夹移到 `回收站/`，标注、书签、生词保留。
    pub fn delete_issue(&mut self, issue_id: i64) -> Result<()> {
        self.move_to_trash(issue_id).map(|_| ())
    }

    /// 同 `delete_issue`，返回文件夹在回收站里的新位置（原来就没有文件夹时是 None）。
    pub(crate) fn move_to_trash(&mut self, issue_id: i64) -> Result<Option<PathBuf>> {
        self.move_to_trash_with(issue_id, &|a, b| fs::rename(a, b))
    }

    pub(crate) fn move_to_trash_with(
        &mut self,
        issue_id: i64,
        rename: &Rename<'_>,
    ) -> Result<Option<PathBuf>> {
        let source = self.issue_dir(issue_id)?;
        let folder: String =
            self.conn
                .query_row("SELECT folder FROM issues WHERE id = ?1", [issue_id], |r| {
                    r.get(0)
                })?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM articles_fts WHERE rowid IN (SELECT id FROM articles WHERE issue_id = ?1)",
            [issue_id],
        )?;
        tx.execute("DELETE FROM issues WHERE id = ?1", [issue_id])?;
        // 只有确认「目录不存在」才算原件缺失；权限、设备等错误不能当作已删除
        let present = match fs::metadata(&source) {
            Ok(_) => true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(e) => return Err(e.into()),
        };
        let deleted_at = time::OffsetDateTime::now_utc().unix_timestamp();
        let mut moved = None;
        if present {
            let trash = self.root.join(TRASH_DIR);
            fs::create_dir_all(&trash)?;
            let name = source.file_name().unwrap_or_default().to_string_lossy();
            let target = paths::unused(&trash, &name);
            // 数据库提交确认之前，文件夹里放「待确认」标记（记着原位置）：回收站不会清理它，
            // 重启时据此核对数据库，该移回就移回。
            crate::trash::write_pending(&source, &folder, deleted_at)?;
            // 文件被占用时这里失败，事务回滚
            if let Err(e) = rename(&source, &target) {
                crate::trash::clear_pending(&source);
                return Err(e.into());
            }
            moved = Some(target);
        }
        if let Err(e) = tx.commit() {
            if let Some(target) = moved {
                return Err(match rename(&target, &source) {
                    Ok(()) => {
                        crate::trash::clear_pending(&source);
                        e.into()
                    }
                    // 标记留着：这个文件夹不会被清理，书架上这一期也还在
                    Err(back) => Error::RollbackFailed {
                        first: e.to_string(),
                        second: back.to_string(),
                        path: target.display().to_string(),
                    },
                });
            }
            return Err(e.into());
        }
        if let Some(target) = &moved {
            // 先确认新时间生效，再去掉待确认标记；写不成就留着标记，重启后继续
            match crate::trash::write_stamp(target, deleted_at) {
                Ok(()) => crate::trash::clear_pending(target),
                Err(e) => eprintln!(
                    "回收站：写时间记录失败，保留待确认标记 {}（{e}）",
                    target.display()
                ),
            }
        }
        Ok(moved)
    }
}
