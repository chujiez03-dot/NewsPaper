//! 把新生成的内容并进已有文件（或生成新文件）。

use crate::front::{self, Front};
use crate::region::{self, MINE};

/// 要写的内容。
pub struct Plan {
    pub head: Vec<(&'static str, String)>,
    /// `None` 表示不管标签（只在不带标签的文件里用）
    pub tags: Option<Vec<String>>,
    pub tail: Vec<(&'static str, String)>,
    /// 以换行结尾
    pub block: String,
}

/// `existing` 是读到的旧文件（已统一换行）。区块标记坏了就返回原因，不动文件。
/// `updated` 只在内容真的有变化时才换成 `now`，所以重复导出的结果完全一致。
pub fn compose(
    existing: Option<&str>,
    plan: &dyn Fn(Option<&Front>) -> Plan,
    now: &str,
) -> Result<String, &'static str> {
    let Some(old) = existing else {
        let p = plan(None);
        return Ok(build(None, &p, now, "", MINE));
    };
    let parts = region::split(old)?;
    let old_front = Front::parse(parts.front);
    let p = plan(Some(&old_front));
    let old_updated = old_front.scalar("updated");
    let same = build(Some(parts.front), &p, old_updated.as_deref().unwrap_or(now), parts.middle, parts.after);
    if same == old {
        return Ok(same);
    }
    Ok(build(Some(parts.front), &p, now, parts.middle, parts.after))
}

fn build(front: Option<&str>, p: &Plan, updated: &str, middle: &str, after: &str) -> String {
    let mut tail = p.tail.clone();
    tail.push(("updated", format!("updated: {updated}")));
    let fm = front::apply(front, &p.head, p.tags.as_deref(), &tail);
    region::assemble(&fm, middle, &p.block, after)
}
