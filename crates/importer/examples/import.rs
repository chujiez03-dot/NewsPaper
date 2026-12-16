//! 手动跑一期：cargo run --release --example import -- <pdf> <输出目录>

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [pdf, out] = args.as_slice() else {
        return Err("用法：import <pdf> <输出目录>".into());
    };
    let dll = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pdfium");
    let importer = duibao_importer::Importer::new(&dll)?;
    let started = std::time::Instant::now();
    let result = importer.import(pdf.as_ref(), out.as_ref(), &mut |_| {})?;
    let seconds = started.elapsed().as_secs_f32();
    println!("{:?}，耗时 {seconds:.1} s", result.info);
    for p in &result.pages {
        let text: String = p
            .blocks
            .iter()
            .flat_map(|b| &b.lines)
            .flat_map(|l| &l.spans)
            .map(|s| s.text.as_str())
            .take(12)
            .collect::<Vec<_>>()
            .join("");
        println!(
            "{:>4} #{:<2} {:?} {:?} 块 {} 图 {} | {}",
            p.label,
            p.pdf_page_index,
            p.kind,
            p.text_source,
            p.blocks.len(),
            p.images.len(),
            text.chars().take(70).collect::<String>()
        );
    }
    Ok(())
}
