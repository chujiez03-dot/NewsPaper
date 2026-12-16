//! 样张端到端：importer → layout → library。缺样张或 pdfium.dll 时跳过。

use duibao_contracts::common::Rect;
use duibao_contracts::page::PageDocument;
use duibao_importer::Importer;
use duibao_layout::{Crop, Cropper, IssueMeta, analyze};
use duibao_library::{Library, SearchQuery, Stage};
use std::path::Path;

/// 只算路径和尺寸，不真的裁图。
struct FakeCropper;

impl Cropper for FakeCropper {
    fn crop(&mut self, _: &PageDocument, rect: Rect, name: &str) -> Result<Crop, String> {
        Ok(Crop {
            path: format!("图片/{name}.webp"),
            width_px: rect.width as u32,
            height_px: rect.height as u32,
        })
    }
}

#[test]
fn real_issues_import() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dll = root.join("crates/importer/pdfium");
    let dir = tempfile::tempdir().unwrap();
    for date in ["20261216", "20261212"] {
        let pdf = root.join(format!(
            "fixtures/wallstreetjournal_{date}_TheWallStreetJournal.pdf"
        ));
        if !pdf.exists() || !dll.join("pdfium.dll").exists() {
            eprintln!("跳过：缺样张或 pdfium.dll");
            return;
        }
        let importer = Importer::new(&dll).unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        let Stage::New(staging) = lib.stage(&pdf).unwrap() else {
            panic!("{date} 不应重复");
        };
        let imported = importer
            .import(&staging.pdf(), staging.dir(), &mut |_| {})
            .unwrap();
        let info = imported.info;
        let meta = IssueMeta {
            paper: info.paper,
            date: info.date,
            weekend: info.weekend,
            volume: info.volume,
            number: info.number,
        };
        let layout = analyze(&meta, &imported.pages, &mut FakeCropper);
        let id = lib
            .commit(staging, &layout.manifest, &layout.articles)
            .unwrap();

        let toc = lib.toc(id).unwrap();
        let listed: usize = toc.sections.iter().map(|s| s.articles.len()).sum();
        assert_eq!(listed, layout.articles.len());
        assert_eq!(toc.pages.len(), imported.pages.len());
        for page in &toc.pages {
            assert!(lib.issue_dir(id).unwrap().join(&page.image_path).exists());
        }
        for article in &layout.articles {
            let found = lib.find_article(&meta.date, &article.slug).unwrap();
            let record = lib.article(found.unwrap()).unwrap();
            assert_eq!(&record.article, article);
        }
        let q = SearchQuery {
            text: "the".into(),
            ..Default::default()
        };
        assert!(!lib.search(&q).unwrap().is_empty());

        // 同样的结果再识别一次：全部对得上
        let report = lib
            .relayout(id, &layout.manifest, &layout.articles)
            .unwrap();
        assert_eq!(report.matched as usize, layout.articles.len());
        assert_eq!((report.added, report.removed), (0, 0));
    }
}
