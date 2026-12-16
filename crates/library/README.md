# M3 library

## 职责
- 资料库文件夹结构（见 SPEC「资料库与存储结构」），路径可配置。
- 入库：按 PDF 哈希去重，写 library.db（docs/contracts/schema.sql）、文章 HTML、本期.json。
- 文章全文索引；搜索（标题、正文、笔记、标签，按日期和版块筛选）。
- 标注、书签、标签、阅读进度、设置的读写；软删除支持撤销。
- 重新识别版面时保留标注并重新定位；重放手动修正。每周备份，保留 8 份。

## 输入 → 输出
`Article`、`IssueManifest`、`Annotation`、原 PDF → 资料库文件和查询接口。

## 不该做的事
- 不解析 PDF、不做版面分析、不做界面。
- 其他模块不得绕过本模块直接写 library.db。
- 不修改原版.pdf；不存 AI key。
