//! M7 导出：把标注写成 Obsidian 能读的 Markdown。职责见本目录 README.md。

mod compose;
mod extra;
mod front;
mod fsname;
mod io;
mod notes;
mod region;
mod render;
mod text;

pub use notes::{
    Error, Options, Report, Skipped, export_notes, export_notes_opts, export_notes_with, export_summary,
    export_summary_opts,
};
