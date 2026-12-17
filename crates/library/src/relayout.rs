//! 版面算法改进后重新识别一期：换掉文章内容，保住标注、书签、进度、收藏和标签。
//!
//! 手动修正（corrections 表）的重放还没做。

use crate::anchor::{Anchor, Doc};
use crate::import::{html_names, positions, write_article, write_pages};
use crate::{Error, Library, Result, html};
use duibao_contracts::article::{Article, Paragraph};
use duibao_contracts::issue::IssueManifest;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayoutReport {
    /// 对上的旧文章
    pub matched: u32,
    pub added: u32,
    pub removed: u32,
    /// 划线重新定位成功 / 失败的条数
    pub anchored: u32,
    pub unanchored: u32,
}

struct Old {
    id: i64,
    slug: String,
    title: String,
    html_path: String,
    paragraphs: Vec<Paragraph>,
}

/// 旧文章 → 新文章：先要求 slug 和标题都相同，再只看标题，最后只看 slug。
fn pair(old: &[Old], new: &[Article]) -> Vec<Option<usize>> {
    let mut of_new: Vec<Option<usize>> = vec![None; new.len()];
    let mut taken = vec![false; old.len()];
    let passes: [fn(&Old, &Article) -> bool; 3] = [
        |o, n| o.slug == n.slug && o.title == n.title,
        |o, n| o.title == n.title,
        |o, n| o.slug == n.slug,
    ];
    for same in passes {
        for (i, article) in new.iter().enumerate() {
            if of_new[i].is_some() {
                continue;
            }
            if let Some(j) = (0..old.len()).find(|&j| !taken[j] && same(&old[j], article)) {
                taken[j] = true;
                of_new[i] = Some(j);
            }
        }
    }
    of_new
}

/// 先在原来对应的文章里找，找不到再找全期（文章被拆开或合并时）。
fn locate(
    docs: &[(i64, Doc)],
    home: Option<i64>,
    quote: &str,
    prefix: &str,
    suffix: &str,
    near: usize,
) -> Option<(i64, Anchor)> {
    let find = |(id, doc): &(i64, Doc)| Some((*id, doc.find(quote, prefix, suffix, near)?));
    if let Some(hit) = docs
        .iter()
        .filter(|(id, _)| Some(*id) == home)
        .find_map(find)
    {
        return Some(hit);
    }
    docs.iter()
        .filter(|(id, _)| Some(*id) != home)
        .filter_map(find)
        .max_by_key(|(_, a)| a.context)
}

struct Mark {
    id: String,
    article_id: Option<i64>,
    start_pid: String,
    quote: String,
    prefix: String,
    suffix: String,
}

fn range_annotations(conn: &Connection, issue_id: i64) -> Result<Vec<Mark>> {
    let mut stmt = conn.prepare(
        "SELECT id, article_id, start_pid, quote, COALESCE(prefix,''), COALESCE(suffix,'')
         FROM annotations WHERE issue_id = ?1 AND scope = 'range'",
    )?;
    let rows = stmt.query_map([issue_id], |r| {
        Ok(Mark {
            id: r.get(0)?,
            article_id: r.get(1)?,
            start_pid: r.get(2)?,
            quote: r.get(3)?,
            prefix: r.get(4)?,
            suffix: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn index_of(paragraphs: &[Paragraph], pid: &str) -> usize {
    paragraphs.iter().position(|p| p.id == pid).unwrap_or(0)
}

/// 书签和阅读进度只记了段落号：拿旧段落开头的文字去新版里找。
fn move_paragraph_refs(
    conn: &Connection,
    old: &Old,
    home: Option<i64>,
    docs: &[(i64, Doc)],
    new: &[(i64, &Article)],
) -> Result<()> {
    // (新文章, 新段落号)
    let relocate = |pid: &str| -> Option<(i64, String)> {
        let i = old.paragraphs.iter().position(|p| p.id == pid)?;
        let text = &old.paragraphs[i].text;
        // 整段原样还在（短小标题也算），否则按开头的文字找
        let same = new
            .iter()
            .filter(|(id, _)| Some(*id) == home)
            .flat_map(|(id, a)| a.paragraphs.iter().enumerate().map(move |p| (*id, p)))
            .filter(|(_, (_, p))| p.text == *text)
            .min_by_key(|(_, (j, _))| j.abs_diff(i));
        if let Some((article, (_, p))) = same {
            return Some((article, p.id.clone()));
        }
        let head: String = text.chars().take(80).collect();
        locate(docs, home, &head, "", "", i).map(|(article, a)| (article, a.start_pid))
    };

    let bookmarks: Vec<(i64, String)> = conn
        .prepare("SELECT id, pid FROM bookmarks WHERE article_id = ?1")?
        .query_map([old.id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, pid) in bookmarks {
        if let Some((article, new_pid)) = relocate(&pid) {
            conn.execute(
                "UPDATE bookmarks SET article_id = ?2, pid = ?3 WHERE id = ?1",
                params![id, article, new_pid],
            )?;
        }
    }

    let progress: Vec<String> = conn
        .prepare("SELECT pid FROM reading_progress WHERE article_id = ?1 AND pid IS NOT NULL")?
        .query_map([old.id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for pid in progress {
        // 进度不跨文章搬；找不到就只保留百分比
        let new_pid = relocate(&pid)
            .filter(|(article, _)| Some(*article) == home)
            .map(|(_, pid)| pid);
        conn.execute(
            "UPDATE reading_progress SET pid = ?2 WHERE article_id = ?1",
            params![old.id, new_pid],
        )?;
    }
    Ok(())
}

impl Library {
    /// 用重新识别的结果替换一期。裁图由调用方事先写进 [`Library::issue_dir`]。
    pub fn relayout(
        &mut self,
        issue_id: i64,
        manifest: &IssueManifest,
        articles: &[Article],
    ) -> Result<RelayoutReport> {
        let issue = self.issue(issue_id)?;
        if issue.date != manifest.date || issue.paper != manifest.paper {
            return Err(Error::Invalid("重新识别的结果不是同一期".into()));
        }

        let mut old: Vec<Old> = self
            .conn
            .prepare("SELECT id, slug, title, html_path FROM articles WHERE issue_id = ?1")?
            .query_map([issue_id], |r| {
                Ok(Old {
                    id: r.get(0)?,
                    slug: r.get(1)?,
                    title: r.get(2)?,
                    html_path: r.get(3)?,
                    paragraphs: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        for o in &mut old {
            o.paragraphs = self.paragraphs(o.id)?;
        }

        // 先确认新结果是完整的，再动旧数据
        if articles.is_empty() && !old.is_empty() {
            return Err(Error::Invalid(
                "重新识别的结果没有文章，已拒绝覆盖现有文章".into(),
            ));
        }
        let given: HashSet<&str> = articles.iter().map(|a| a.slug.as_str()).collect();
        if given.len() != articles.len() {
            return Err(Error::Invalid("重新识别的结果里有重复的文章标识".into()));
        }
        if let Some(missing) = manifest
            .sections
            .iter()
            .flat_map(|s| &s.article_slugs)
            .find(|slug| !given.contains(slug.as_str()))
        {
            return Err(Error::Invalid(format!(
                "重新识别的结果缺少清单里列出的文章：{missing}"
            )));
        }

        let pairs = pair(&old, articles);
        let names = html_names(articles);
        let html_paths: Vec<String> = names
            .iter()
            .map(|n| format!("{}/文章/{n}", issue.folder))
            .collect();
        let kept: HashSet<i64> = pairs.iter().flatten().map(|&j| old[j].id).collect();

        let tx = self.conn.transaction()?;
        let marks = range_annotations(&tx, issue_id)?;
        // slug 在期内唯一，先全部改成临时值，避免互换时撞车
        tx.execute(
            "UPDATE articles SET slug = '~' || id WHERE issue_id = ?1",
            [issue_id],
        )?;
        let mut new_ids = Vec::with_capacity(articles.len());
        for (i, position) in positions(manifest, articles).into_iter().enumerate() {
            let id = pairs[i].map(|j| old[j].id);
            new_ids.push(write_article(
                &tx,
                issue_id,
                id,
                &articles[i],
                position,
                &html_paths[i],
            )?);
        }

        let docs: Vec<(i64, Doc)> = new_ids
            .iter()
            .zip(articles)
            .map(|(&id, a)| (id, Doc::new(&a.paragraphs)))
            .collect();
        let new: Vec<(i64, &Article)> = new_ids.iter().copied().zip(articles).collect();
        let old_by_id: HashMap<i64, &Old> = old.iter().map(|o| (o.id, o)).collect();

        let mut report = RelayoutReport {
            matched: kept.len() as u32,
            added: (articles.len() - kept.len()) as u32,
            removed: (old.len() - kept.len()) as u32,
            ..Default::default()
        };
        for m in &marks {
            let home = m.article_id.filter(|id| kept.contains(id));
            let near = m
                .article_id
                .and_then(|id| old_by_id.get(&id))
                .map_or(0, |o| index_of(&o.paragraphs, &m.start_pid));
            match locate(&docs, home, &m.quote, &m.prefix, &m.suffix, near) {
                Some((article, a)) => {
                    tx.execute(
                        "UPDATE annotations SET article_id = ?2, start_pid = ?3, start_offset = ?4,
                           end_pid = ?5, end_offset = ?6, anchored = 1 WHERE id = ?1",
                        params![
                            m.id,
                            article,
                            a.start_pid,
                            a.start_offset,
                            a.end_pid,
                            a.end_offset
                        ],
                    )?;
                    report.anchored += 1;
                }
                None => {
                    tx.execute("UPDATE annotations SET anchored = 0 WHERE id = ?1", [&m.id])?;
                    report.unanchored += 1;
                }
            }
        }
        for o in &old {
            let home = Some(o.id).filter(|id| kept.contains(id));
            move_paragraph_refs(&tx, o, home, &docs, &new)?;
            if home.is_none() {
                tx.execute("DELETE FROM articles_fts WHERE rowid = ?1", [o.id])?;
                tx.execute("DELETE FROM articles WHERE id = ?1", [o.id])?;
            }
        }
        write_pages(&tx, issue_id, manifest)?;
        tx.execute(
            "UPDATE issues SET layout_version = layout_version + 1, weekend = ?2, volume = ?3,
               number = ?4, whats_news = ?5 WHERE id = ?1",
            params![
                issue_id,
                manifest.weekend,
                manifest.volume,
                manifest.number,
                serde_json::to_string(&manifest.whats_news)?,
            ],
        )?;
        tx.commit()?;

        // HTML 和本期.json 可由数据库重新生成，放在提交之后写
        let dir = self.root.join(&issue.folder);
        fs::create_dir_all(dir.join("文章"))?;
        for (a, path) in articles.iter().zip(&html_paths) {
            fs::write(self.root.join(path), html::render(a))?;
        }
        // Windows 上文件名不分大小写：按统一写法比较，仍被新版本引用的文件不删
        let same_file = |p: &str| p.replace('\\', "/").to_lowercase();
        let referenced: HashSet<String> = html_paths.iter().map(|p| same_file(p)).collect();
        for o in old
            .iter()
            .filter(|o| !referenced.contains(&same_file(&o.html_path)))
        {
            let _ = fs::remove_file(self.root.join(&o.html_path));
        }
        fs::write(dir.join("本期.json"), serde_json::to_vec_pretty(manifest)?)?;
        Ok(report)
    }
}
