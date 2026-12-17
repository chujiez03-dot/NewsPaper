//! 句子全部自编。

use duibao_learn::{Kind, RuleSplitter, Segment, SentenceSplitter, split_checked, split_text};

fn run(s: &str) -> Vec<(String, u8, Kind)> {
    let parts = RuleSplitter.split(s);
    let joined: String = parts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(joined, s, "拼不回原句");
    parts
        .into_iter()
        .map(|p| (p.text.trim().to_string(), p.level, p.kind))
        .collect()
}

fn texts(s: &str) -> Vec<String> {
    run(s).into_iter().map(|p| p.0).collect()
}

fn unsplit(s: &str) {
    assert_eq!(run(s).len(), 1, "不该拆：{s}");
}

#[test]
fn relative_clause_inserted_in_the_middle() {
    let s = "The ferry company, which has operated the harbor route for forty years, said it would add two morning sailings once the new pier opens.";
    assert_eq!(
        run(s),
        [
            ("The ferry company,".into(), 0, Kind::Main),
            ("which has operated the harbor route for forty years,".into(), 1, Kind::Clause),
            (
                "said it would add two morning sailings once the new pier opens.".into(),
                0,
                Kind::Main
            ),
        ]
    );
}

#[test]
fn relative_clause_at_the_end_runs_to_the_end() {
    let s = "The council approved the budget, which includes money for dredging the channel that has silted up badly.";
    let parts = run(s);
    assert_eq!(parts.len(), 2);
    assert_eq!((parts[1].1, parts[1].2), (1, Kind::Clause));
}

#[test]
fn leading_subordinate_clause() {
    let s = "Because the council could not agree on a date, the vote was delayed until the spring session.";
    let parts = run(s);
    assert_eq!(parts[0], ("Because the council could not agree on a date,".into(), 1, Kind::Clause));
    assert_eq!((parts[1].1, parts[1].2), (0, Kind::Main));
}

#[test]
fn coordination() {
    let s = "The plan passed by a narrow margin last night, but the mayor said she would still ask for a second review.";
    let parts = run(s);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[1].2, Kind::Coordinate);

    let s = "The ferry company added two sailings in the morning, and the bakery by the ticket office now opens before dawn.";
    assert_eq!(run(s)[1].2, Kind::Coordinate);

    let s = "The first boat leaves at dawn with the early riders; the last one returns after the market closes for the night.";
    assert_eq!(run(s)[1].2, Kind::Coordinate);
}

#[test]
fn paired_dashes_make_an_aside() {
    let s = "The town clock—built by a retired sailor in the last century—now runs on sunlight alone, officials said.";
    let parts = run(s);
    assert_eq!(parts[1].2, Kind::Aside);
    assert_eq!(parts[1].1, 1);
    assert_eq!(parts[2].1, 0);
}

#[test]
fn clause_without_any_punctuation() {
    let s = "Residents of the harbor town stayed home because the old bridge was closed to cars for the whole festival.";
    let parts = run(s);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[1].2, Kind::Clause);
}

#[test]
fn unsure_cases_stay_whole() {
    // 列举
    unsplit("Shoppers bought apples, oranges, pears, and plums at the weekend market near the old pier.");
    // 数字里的逗号
    unsplit("The town spent 1,000 dollars on lanterns and 2,500 dollars on repairs during the festival week.");
    // and 后面不像新分句
    unsplit("The town plans to widen the road near the pier, and repair the old bridge before the summer starts.");
    // 引号和括号里的标点
    unsplit("He said, \"We will wait, and we will see, but not for long,\" before leaving the meeting early.");
    unsplit("The vote (which was close, but clear) took place on Tuesday evening after the long public hearing.");
    // 太短
    unsplit("The tide rose, but the boats stayed.");
    // 句首从句但逗号太早
    unsplit("If so, the boats will stay in the harbor until the weather clears up over the weekend.");
    // 没有逗号时，句中有标点就不猜
    unsplit("Boats waited because of the tide, the wind, and the fog that covered the whole harbor area.");
    // 空和怪输入
    unsplit("");
    unsplit("   ");
    unsplit(",;—");
}

#[test]
fn shorter_than_three_words_merges_back() {
    let parts = texts("The ferry company, which closed, said it would add two morning sailings once the new pier opens soon.");
    assert!(parts.iter().all(|p| p.split_whitespace().count() >= 3), "{parts:?}");
}

#[test]
fn text_with_several_sentences() {
    let text = "Mr. Lee said the pier would open soon. The ferry company, which has run the route for years, will add sailings; the town will count riders every week in spring.";
    let sentences = split_text(&RuleSplitter, text);
    assert_eq!(sentences.len(), 2);
    let joined: String = sentences.iter().flatten().map(|s| s.text.as_str()).collect();
    assert_eq!(joined, text);
    assert_eq!(sentences[0].len(), 1);
    assert!(sentences[1].len() >= 3);
}

struct Broken(fn(&str) -> Vec<Segment>);
impl SentenceSplitter for Broken {
    fn split(&self, s: &str) -> Vec<Segment> {
        (self.0)(s)
    }
}

#[test]
fn a_bad_splitter_falls_back_to_the_whole_sentence() {
    let seg = |text: &str, level| Segment { text: text.into(), level, kind: Kind::Main };
    let s = "One two three four five six.";
    // 拼不回原句
    let lost = Broken(|_| vec![Segment { text: "One two".into(), level: 0, kind: Kind::Main }]);
    // 有空段
    let empty = Broken(|_| vec![Segment { text: "One two three four five six.".into(), level: 0, kind: Kind::Main }, Segment { text: " ".into(), level: 0, kind: Kind::Main }]);
    // 层级超限
    let deep = Broken(|s| vec![Segment { text: s.into(), level: 5, kind: Kind::Main }]);
    for b in [&lost, &empty, &deep] {
        assert_eq!(split_checked(b, s), [seg(s, 0)]);
    }
}

/// 随机拼出带各种标点的句子：任何输入都不能丢字、不能越界、不能 panic。
#[test]
fn random_text_always_joins_back() {
    const PIECES: [&str; 40] = [
        "the", "council", "which", "who", "because", "although", "but", "and", "or", "said", "it",
        "he", "boats", "pier", "Inc.", "U.S.", "1,000", ",", ";", "—", "(", ")", "“", "”", "\"",
        "…", "—,", ", which", ", and the", "; the", "é", "日本", "😀", "’s", "don’t", "", " ", "\t",
        "\n", "A",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..20_000 {
        let n = (next() % 40) as usize;
        let mut s = String::new();
        for _ in 0..n {
            s.push_str(PIECES[(next() % PIECES.len() as u64) as usize]);
            if next() % 5 != 0 {
                s.push(' ');
            }
        }
        let parts = RuleSplitter.split(&s);
        let joined: String = parts.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(joined, s);
        assert!(parts.iter().all(|p| p.level <= 1));
        assert!(parts.len() == 1 || parts.iter().all(|p| !p.text.trim().is_empty()));
        let whole: String = split_text(&RuleSplitter, &s).iter().flatten().map(|p| p.text.as_str()).collect();
        assert_eq!(whole, s);
    }
}
