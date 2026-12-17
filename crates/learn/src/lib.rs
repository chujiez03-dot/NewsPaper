//! duibao-learn：职责见本目录 README.md。不访问网络，不碰资料库。

mod ai;
mod build;
mod dict;
mod review;
mod sentence;
mod split;

pub use ai::{AiClient, AiError, AiRequest, MAX_CHARS, NoAi, Outcome, Purpose, ask, selected_text};
pub use build::{Row as DictRow, build as build_dict};
pub use dict::{Dictionary, Entry, Error, Frequency, Lookup, Result, normalize};
pub use review::{Grade, Schedule, schedule};
pub use sentence::{sentence_at, sentences};
pub use split::{Kind, RuleSplitter, Segment, SentenceSplitter, split_checked, split_text};
