//! 栏目名规范化：版眉上的栏目名每期写法不完全一致（大小写、句点、被截短、同一版块的不同叫法），
//! 这里用一张小对照表归并到统一名称。表外的栏目名原样保留。

/// (版眉上读到的名称，统一名称)。比较时忽略大小写。
const TABLE: [(&str, &str); 7] = [
    ("Personal JOURNAL.", "Personal Journal"),
    ("Street", "Heard on the Street"),
    ("Wsj", "WSJ"),
    ("Business", "Business & Finance"),
    ("Business News", "Business & Finance"),
    ("Business & Technology", "Technology"),
    ("Markets & Finance", "Markets"),
];

pub(crate) fn canonical(name: &str) -> String {
    TABLE
        .iter()
        .find(|(from, _)| from.eq_ignore_ascii_case(name))
        .map_or_else(|| name.to_string(), |(_, to)| (*to).to_string())
}

#[cfg(test)]
mod tests {
    use super::canonical;

    #[test]
    fn variants_are_merged() {
        for (from, to) in [
            ("Personal JOURNAL.", "Personal Journal"),
            ("Street", "Heard on the Street"),
            ("Business & Technology", "Technology"),
            ("Business", "Business & Finance"),
            ("Business News", "Business & Finance"),
            ("Markets", "Markets"),
            ("Markets & Finance", "Markets"),
        ] {
            assert_eq!(canonical(from), to);
        }
    }

    #[test]
    fn other_names_are_untouched() {
        for name in ["Opinion", "U.S. News", "Arts In Review", "Books Of The Year", "Mansion"] {
            assert_eq!(canonical(name), name);
        }
    }
}
