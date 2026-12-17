//! duibao-learn：职责见本目录 README.md。不访问网络，不碰资料库。

mod build;
mod dict;
mod review;
mod sentence;

pub use build::{Row as DictRow, build as build_dict};
pub use dict::{Dictionary, Entry, Error, Frequency, Lookup, Result, normalize};
pub use review::{Grade, Schedule, schedule};
pub use sentence::sentence_at;
