//! 生词本、标注汇总和主题本的导出。

use crate::compose::Plan;
use crate::fsname::sanitize;
use crate::notes::{Error, Kind, Run};
use crate::render::{
    escape_inline_pub, group_header, group_key, item,
    summary_block, vocab_block, vocab_row,
};
use duibao_library::{AnnotationQuery, Library, VocabQuery};
use std::collections::HashMap;

const PAGE: u32 = 200;
pub const VOCAB_ID: &str = "vocab";

impl Run<'_> {
    /// `生词本.md`：表格，带词义、例句和出处链接。没有词又没有旧文件时不创建。
    pub(crate) fn vocab(&mut self, lib: &Library) -> Result<(), Error> {
        let mut rows = String::new();
        let mut count = 0usize;
        loop {
            let page = lib.vocab_page(&VocabQuery {
                keyword: String::new(),
                offset: count as u32,
                limit: PAGE,
            })?;
            for item in &page.items {
                rows.push_str(&vocab_row(item));
            }
            count += page.items.len();
            if page.items.is_empty() || count as u32 >= page.total {
                break;
            }
        }
        if count == 0 {
            return Ok(());
        }
        self.report.words = count as u32;
        let path = self.path_for(VOCAB_ID, None, "生词本");
        let block = vocab_block(count, &rows);
        self.write(
            VOCAB_ID,
            &path,
            &|_| Plan {
                head: vec![
                    ("duibao_id", format!("duibao_id: {}", crate::text::yaml_str(VOCAB_ID))),
                    ("type", "type: wsj-vocab".into()),
                    ("title", "title: \"生词本\"".into()),
                    ("words", format!("words: {count}")),
                ],
                tags: None,
                tail: Vec::new(),
                block: block.clone(),
            },
            Kind::Normal,
        );
        Ok(())
    }

    /// 一个筛选结果导出成一篇汇总，按文章分组，每条带出处。没有结果又没有旧文件时不创建。
    pub(crate) fn summary(
        &mut self,
        lib: &Library,
        id: &str,
        dir: &str,
        name: &str,
        query: &AnnotationQuery,
    ) -> Result<(), Error> {
        let mut order: Vec<String> = Vec::new();
        let mut groups: HashMap<String, String> = HashMap::new();
        let mut total = 0usize;
        loop {
            let page = lib.annotation_page(&AnnotationQuery {
                offset: total as u32,
                limit: PAGE,
                ..query.clone()
            })?;
            for row in &page.items {
                let a = &row.annotation;
                let key = group_key(a);
                let entry = groups.entry(key.clone()).or_insert_with(|| {
                    order.push(key.clone());
                    group_header(a)
                });
                entry.push_str(&item(a, self.opts.callout));
            }
            total += page.items.len();
            if page.items.is_empty() || total as u32 >= page.total {
                break;
            }
        }
        if total == 0 {
            return Ok(());
        }
        let body: String = order.iter().filter_map(|k| groups.get(k)).cloned().collect();
        let filter = describe(lib, query)?;
        let block = summary_block(name, &filter, total, &body);
        let path = self.path_for(id, Some(dir), &sanitize(name, 60));
        self.write(
            id,
            &path,
            &|_| Plan {
                head: vec![
                    ("duibao_id", format!("duibao_id: {}", crate::text::yaml_str(id))),
                    ("type", "type: wsj-summary".into()),
                    ("title", format!("title: {}", crate::text::yaml_str(name))),
                    ("count", format!("count: {total}")),
                ],
                tags: None,
                tail: Vec::new(),
                block: block.clone(),
            },
            Kind::Normal,
        );
        Ok(())
    }

    /// 每个主题本一个文件（按主题本编号认，改名后仍写同一个文件）。
    pub(crate) fn collections(&mut self, lib: &Library) -> Result<(), Error> {
        for c in lib.collections()? {
            let before = self.report.created + self.report.updated + self.report.unchanged;
            let id = format!("collection/{}", c.id);
            self.summary(lib, &id, "主题本", &c.name, &c.filter)?;
            if self.report.created + self.report.updated + self.report.unchanged > before {
                self.report.collections += 1;
            }
        }
        Ok(())
    }
}

/// 把筛选条件说成一句话。
fn describe(lib: &Library, q: &AnnotationQuery) -> Result<String, Error> {
    let mut parts = Vec::new();
    if let Some(id) = q.color_id {
        let name = lib
            .annotation_facets()?
            .colors
            .into_iter()
            .find(|c| c.id == id)
            .map(|c| c.name)
            .unwrap_or_else(|| "（已删除的颜色）".into());
        parts.push(format!("颜色 {}", escape_inline_pub(&name)));
    }
    if let Some(t) = &q.tag {
        parts.push(format!("标签 {}", escape_inline_pub(&format!("#{t}"))));
    }
    if let (Some(p), Some(d)) = (&q.paper, &q.date) {
        parts.push(format!("期 {} {}", escape_inline_pub(p), d));
    }
    if let Some(s) = &q.slug {
        parts.push(format!("文章 {}", escape_inline_pub(s)));
    }
    if !q.keyword.trim().is_empty() {
        parts.push(format!("关键词 {}", escape_inline_pub(q.keyword.trim())));
    }
    if q.unanchored {
        parts.push("只看已失效".into());
    }
    Ok(parts.join(" · "))
}

