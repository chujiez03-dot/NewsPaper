//! 文章对象 → `文章/<slug>.html`。格式见 docs/contracts/README.md「文章 HTML」。

use duibao_contracts::article::{Article, Figure, ParagraphKind};
use std::fmt::Write;

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn figure(out: &mut String, f: &Figure) {
    let _ = write!(
        out,
        "  <figure data-fid=\"{}\"><img src=\"../{}\" alt=\"\">",
        escape(&f.id),
        escape(&f.path)
    );
    if f.caption.is_some() || f.credit.is_some() {
        out.push_str("<figcaption>");
        if let Some(caption) = &f.caption {
            out.push_str(&escape(caption));
        }
        if let Some(credit) = &f.credit {
            let _ = write!(out, " <small>{}</small>", escape(credit));
        }
        out.push_str("</figcaption>");
    }
    out.push_str("</figure>\n");
}

pub(crate) fn render(a: &Article) -> String {
    let mut out = format!(
        "<article data-slug=\"{}\" data-date=\"{}\">\n  <h1>{}</h1>\n",
        escape(&a.slug),
        escape(&a.issue_date),
        escape(&a.title)
    );
    if let Some(subtitle) = &a.subtitle {
        let _ = writeln!(out, "  <p class=\"subtitle\">{}</p>", escape(subtitle));
    }
    if !a.authors.is_empty() {
        let _ = writeln!(
            out,
            "  <p class=\"byline\">BY {}</p>",
            escape(&a.authors.join(", "))
        );
    }

    let mut leading: Vec<&Figure> = a
        .figures
        .iter()
        .filter(|f| f.after_paragraph.is_none())
        .collect();
    leading.sort_by_key(|f| !f.is_lead);
    leading.iter().for_each(|f| figure(&mut out, f));

    let mut in_list = false;
    for p in &a.paragraphs {
        let (tag, list) = match p.kind {
            ParagraphKind::Body => ("p", false),
            ParagraphKind::Subhead => ("h2", false),
            ParagraphKind::PullQuote => ("blockquote", false),
            ParagraphKind::ListItem => ("li", true),
        };
        if list != in_list {
            out.push_str(if list { "  <ul>\n" } else { "  </ul>\n" });
            in_list = list;
        }
        // 标签之间不能加空白：textContent 要与 Paragraph.text 完全一致
        let _ = writeln!(
            out,
            "  <{tag} data-pid=\"{}\">{}</{tag}>",
            escape(&p.id),
            escape(&p.text)
        );
        let mut after = a
            .figures
            .iter()
            .filter(|f| f.after_paragraph.as_deref() == Some(p.id.as_str()))
            .peekable();
        if in_list && after.peek().is_some() {
            out.push_str("  </ul>\n");
            in_list = false;
        }
        after.for_each(|f| figure(&mut out, f));
    }
    if in_list {
        out.push_str("  </ul>\n");
    }
    // 指向不存在段落的图放在文末，不丢
    a.figures
        .iter()
        .filter(|f| {
            f.after_paragraph
                .as_ref()
                .is_some_and(|id| !a.paragraphs.iter().any(|p| &p.id == id))
        })
        .for_each(|f| figure(&mut out, f));
    out.push_str("</article>\n");
    out
}
