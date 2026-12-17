# M1 importer

## 职责
- 用 pdfium（pdfium-render + pdfium.dll）提取每页文字的坐标、字体、字号、颜色、角度，以及图片位置。
- 从头版报头读日期、卷号、期号，读不出时用文件名兜底；周末版按周六日期。
- 页面分类（新闻 / 数据 / 广告 / 其他）、两倍宽跨页拆成左右两页、乱码检测、Windows OCR 兜底。
- 生成缩略图（约 300 px 宽）和约 150 dpi 的 WebP 页面图；提供按区域高清渲染（裁图、放大用）。
- 框选取字（只读）：按页面坐标取框内文字层文字并整理；框内没有文字或乱码时才用 Windows OCR 识别框内图像。读完立即释放，不写文件、不影响导入结果。

## 输入 → 输出
PDF 路径 + 输出文件夹 → 每页一个 `PageDocument`（page.schema.json）、页面图片、期号信息；带进度回调。

## 不该做的事
- 不分栏、不分文章、不去杂质（M2）。水印、页眉页脚照实输出。
- 不写数据库、不决定资料库路径（M3）。
- 不预存高清页面图；不把整期页面同时留在内存（峰值 < 500 MB）。

## 接口
```rust
let importer = Importer::new(pdfium_dir)?;          // pdfium.dll 所在目录
let result = importer.import(pdf, out_dir, &mut |p| {/* p.done / p.total */})?;
// result.info: IssueInfo { paper, date, weekend, volume, number }
// result.pages: Vec<PageDocument>；图片在 out_dir/页面/<版号>.webp、<版号>.thumb.webp
let bitmap = importer.render_region(pdf, page.pdf_page_index, page.spread_half, rect, 300.0)?;
let bytes = bitmap.to_webp(80.0)?;                  // Bitmap 为 RGBA8

// 框选取字：ordinal 是页面在本期列表里的序号（跨页算左右两页）
let (index, half) = importer.locate_page(pdf, ordinal)?.unwrap();
let got = importer.text_in_region(pdf, index, half, rect)?;   // rect 单位 pt，跨页时相对半页
// got.kind: Text / Empty / Garbled / OcrUnavailable（要 OCR 但系统用不了）；got.source: TextLayer / Ocr
// got.text 已整理：
// 同段换行接空格、行尾断词合回（后接小写时）、大行距或换栏留空行；斜排文字不取。
// OCR 只渲染框内一小块（边长受 OCR 上限约束），空白处不识别，位图用完即丢
```

## 准备与测试
```powershell
pwsh -File crates/importer/fetch-pdfium.ps1
```
```powershell
cargo test -q -p duibao-importer
```
```powershell
cargo run --release -p duibao-importer --example import -- <pdf> <输出目录>
```
样张测试在缺 `fixtures/` 或 `pdfium/pdfium.dll` 时跳过（GitHub Actions 上只跑单元测试）。

## 给 M2 的提示
- 行和块按内容流顺序、几何距离聚合，没有分栏；同一视觉行可能被切成几段。
- 词间空格保留在 `TextSpan.text` 里；行末不补空格，接行和断词由 M2 处理。
- `rotation_deg` 顺时针：斜向水印 315，竖排署名 270。水印、页眉页脚原样输出。
- `label` 照抄页眉里的版号，插页带字母后缀（A6A、A12B），不能假定版号等于页序或后面全是数字。页眉读不出时按前一页顺推。
- `images` 只有 PDF 里的位图，含装饰图和被切成多片的图（小于 8 pt 的已丢掉）；矢量图表不在其中。
- OCR 页的 `font` 为空、`size_pt` 是按行高估的。
- 页面分类按字体：正文类字体少于 400 字的页算广告；Retina 小字占多数且数字多的算数据页。
