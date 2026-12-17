//! 文章内容全部自编。

use duibao_learn::{AiClient, AiError, AiRequest, NoAi, Outcome, Purpose, ask, selected_text};
use std::sync::Mutex;

fn article() -> Vec<String> {
    vec![
        "The ferry company said it would add two morning sailings.".into(),
        "Residents near the harbor had asked for quieter engines.".into(),
    ]
}

struct Fake {
    configured: bool,
    seen: Mutex<Vec<AiRequest>>,
    answer: Result<String, AiError>,
}

impl Fake {
    fn new(configured: bool, answer: Result<String, AiError>) -> Self {
        Fake { configured, seen: Mutex::new(Vec::new()), answer }
    }
}

impl AiClient for Fake {
    fn configured(&self) -> bool {
        self.configured
    }
    fn run(&self, request: AiRequest) -> Result<String, AiError> {
        self.seen.lock().unwrap().push(request);
        self.answer.clone()
    }
    fn cancel(&self, _: u64) {}
}

#[test]
fn not_configured_never_reaches_the_client() {
    let fake = Fake::new(false, Ok("译文".into()));
    let out = ask(&fake, Purpose::Translate, 1, "ferry company", &article());
    assert_eq!(out, Outcome::NotConfigured);
    assert!(fake.seen.lock().unwrap().is_empty());
    // 连不合法的选择也先说没配置，不做别的检查
    assert_eq!(ask(&fake, Purpose::Explain, 2, "", &article()), Outcome::NotConfigured);
    assert_eq!(ask(&NoAi, Purpose::Translate, 3, "x", &article()), Outcome::NotConfigured);
}

#[test]
fn the_request_carries_only_the_selected_text() {
    let fake = Fake::new(true, Ok("渡轮公司".into()));
    let out = ask(&fake, Purpose::Translate, 7, "  The ferry\n company said ", &article());
    assert_eq!(out, Outcome::Ok { text: "渡轮公司".into() });
    let seen = fake.seen.lock().unwrap();
    assert_eq!(
        seen[..],
        [AiRequest { id: 7, purpose: Purpose::Translate, text: "The ferry company said".into() }]
    );
}

#[test]
fn selection_across_paragraphs_is_fine() {
    let text = selected_text("two morning sailings. Residents near", &article()).unwrap();
    assert_eq!(text, "two morning sailings. Residents near");
}

#[test]
fn text_that_is_not_in_the_article_is_refused() {
    let fake = Fake::new(true, Ok("x".into()));
    for bad in ["", "   ", "my private note about the ferry", "The ferry company said it would add three sailings"] {
        let out = ask(&fake, Purpose::Translate, 1, bad, &article());
        assert!(matches!(out, Outcome::Failed { .. }), "{bad:?} → {out:?}");
    }
    let long = "ferry ".repeat(400);
    assert!(selected_text(&long, &vec![long.clone()]).is_err());
    assert!(fake.seen.lock().unwrap().is_empty());
}

#[test]
fn client_errors_pass_through() {
    let sel = "harbor had asked";
    let run = |answer| ask(&Fake::new(true, answer), Purpose::Explain, 1, sel, &article());
    assert_eq!(run(Err(AiError::Cancelled)), Outcome::Cancelled);
    assert_eq!(run(Err(AiError::NotConfigured)), Outcome::NotConfigured);
    assert_eq!(
        run(Err(AiError::Failed("没有网络".into()))),
        Outcome::Failed { message: "没有网络".into() }
    );
    let json = serde_json::to_string(&Outcome::Failed { message: "x".into() }).unwrap();
    assert_eq!(json, r#"{"status":"failed","message":"x"}"#);
}
