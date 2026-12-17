//! 从段落里取出某个位置所在的句子（生词本的原句）。

/// 这些缩写后面的句点不算句末。
const ABBREVIATIONS: [&str; 22] = [
    "Mr", "Mrs", "Ms", "Dr", "Prof", "Sen", "Rep", "Gov", "Gen", "St", "Jr", "Sr", "Inc", "Corp",
    "Co", "Ltd", "vs", "No", "Sept", "Oct", "Nov", "Dec",
];

fn ends_here(chars: &[char], i: usize) -> Option<usize> {
    if !matches!(chars[i], '.' | '?' | '!') {
        return None;
    }
    let mut end = i + 1;
    while chars.get(end).is_some_and(|&c| matches!(c, '”' | '"' | '’' | ')')) {
        end += 1;
    }
    if end == chars.len() {
        return Some(end);
    }
    if !chars[end].is_whitespace() {
        return None;
    }
    // 下一句要以大写字母、数字或引号开头
    let next = chars[end..].iter().find(|c| !c.is_whitespace())?;
    if next.is_lowercase() {
        return None;
    }
    if chars[i] == '.' {
        let start = chars[..i]
            .iter()
            .rposition(|c| !c.is_alphabetic() && *c != '.')
            .map_or(0, |p| p + 1);
        let word: String = chars[start..i].iter().collect();
        // U.S.、J. 这类，以及常见缩写
        if word.contains('.')
            || (word.len() == 1 && word.chars().all(char::is_uppercase))
            || ABBREVIATIONS.contains(&word.as_str())
        {
            return None;
        }
    }
    Some(end)
}

/// `offset` 按码点计。分不清时宁可给长一点。
pub fn sentence_at(text: &str, offset: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = ends_here(&chars, i) {
            if offset < end {
                return chars[start..end].iter().collect::<String>().trim().to_string();
            }
            start = end;
            i = end;
        } else {
            i += 1;
        }
    }
    chars[start..].iter().collect::<String>().trim().to_string()
}

/// 把一段文字分成句子；各句拼起来等于原文（句间空白留在后一句开头）。
pub fn sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < chars.len() {
        if let Some(end) = ends_here(&chars, i) {
            out.push(chars[start..end].iter().collect());
            start = end;
            i = end;
        } else {
            i += 1;
        }
    }
    if start < chars.len() {
        out.push(chars[start..].iter().collect());
    }
    out
}
