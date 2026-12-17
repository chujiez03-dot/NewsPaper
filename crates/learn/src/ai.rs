//! AI 接口：翻译和讲解。本模块只定义接口和发送前的检查，真正的实现由 M8 提供；
//! 没配置 AI 时用 [`NoAi`]，什么都不发。
//!
//! 请求里只有选中的文字（[`AiRequest`] 没有别的字段，以后也不要为了「上下文」加）。

use serde::Serialize;

/// 选中的文字最长这么多字（码点）
pub const MAX_CHARS: usize = 1500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// 翻译成中文
    Translate,
    /// 讲解句子结构和难点
    Explain,
}

/// 发给 AI 的全部内容：用途和用户选中的文字。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiRequest {
    /// 界面给的编号，用来取消
    pub id: u64,
    pub purpose: Purpose,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiError {
    NotConfigured,
    Cancelled,
    /// 一句白话的原因（「key 不对」「没有网络」……）
    Failed(String),
}

pub trait AiClient: Send + Sync {
    /// 有没有可用的服务商。没有就不会收到任何请求。
    fn configured(&self) -> bool;
    /// 可能要等很久，调用方应放在后台线程里。返回纯文本。
    fn run(&self, request: AiRequest) -> Result<String, AiError>;
    /// 取消还没返回的请求。
    fn cancel(&self, id: u64);
}

/// 没配置 AI。
pub struct NoAi;

impl AiClient for NoAi {
    fn configured(&self) -> bool {
        false
    }
    fn run(&self, _: AiRequest) -> Result<String, AiError> {
        Err(AiError::NotConfigured)
    }
    fn cancel(&self, _: u64) {}
}

/// 给界面的结果；失败也是结果，不是错误。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Ok { text: String },
    NotConfigured,
    Cancelled,
    Failed { message: String },
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 选中的文字必须真的出现在这篇文章里（空白当作相同），返回整理过空白的文字。
/// 这样界面传来的东西不可能是笔记、标注或别处的内容。
pub fn selected_text(selection: &str, paragraphs: &[String]) -> Result<String, String> {
    let text = squash(selection);
    if text.is_empty() {
        return Err("没有选中文字".into());
    }
    if text.chars().count() > MAX_CHARS {
        return Err(format!("选得太长了，请选 {MAX_CHARS} 字以内的片段"));
    }
    let article = squash(&paragraphs.join(" "));
    if !article.contains(&text) {
        return Err("选中的文字不在这篇文章里".into());
    }
    Ok(text)
}

/// 没配置时先返回，不做任何检查，也不碰接口。
pub fn ask(
    client: &dyn AiClient,
    purpose: Purpose,
    id: u64,
    selection: &str,
    paragraphs: &[String],
) -> Outcome {
    if !client.configured() {
        return Outcome::NotConfigured;
    }
    let text = match selected_text(selection, paragraphs) {
        Ok(text) => text,
        Err(message) => return Outcome::Failed { message },
    };
    match client.run(AiRequest { id, purpose, text }) {
        Ok(text) => Outcome::Ok { text },
        Err(AiError::NotConfigured) => Outcome::NotConfigured,
        Err(AiError::Cancelled) => Outcome::Cancelled,
        Err(AiError::Failed(message)) => Outcome::Failed { message },
    }
}
