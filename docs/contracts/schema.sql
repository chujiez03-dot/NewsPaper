-- library.db 表结构（版本 1）。改动前先问。
-- 时间一律 RFC 3339 UTC 文本；路径相对资料库根目录；布尔用 0/1。
-- 每个连接都要执行 PRAGMA foreign_keys = ON。
PRAGMA user_version = 1;

-- 报纸与文章 -------------------------------------------------------------
CREATE TABLE issues (
  id            INTEGER PRIMARY KEY,
  paper         TEXT NOT NULL,
  date          TEXT NOT NULL,              -- 周末版用周六日期
  weekend       INTEGER NOT NULL DEFAULT 0,
  volume        TEXT,
  number        TEXT,
  file_hash     TEXT NOT NULL UNIQUE,       -- 原版 PDF 的 SHA-256，用于去重
  folder        TEXT NOT NULL,
  layout_version INTEGER NOT NULL DEFAULT 1,
  status        TEXT NOT NULL DEFAULT 'importing' CHECK (status IN ('importing','ready','failed')),
  whats_news    TEXT NOT NULL DEFAULT '[]', -- JSON
  imported_at   TEXT NOT NULL,
  UNIQUE (paper, date)
);

CREATE TABLE pages (
  id            INTEGER PRIMARY KEY,
  issue_id      INTEGER NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
  position      INTEGER NOT NULL,
  label         TEXT NOT NULL,
  kind          TEXT NOT NULL CHECK (kind IN ('news','data','ad','other')),
  thumbnail_path TEXT NOT NULL,
  image_path    TEXT NOT NULL,
  UNIQUE (issue_id, label)
);

CREATE TABLE articles (
  id            INTEGER PRIMARY KEY,
  issue_id      INTEGER NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
  slug          TEXT NOT NULL,
  title         TEXT NOT NULL,
  subtitle      TEXT,
  authors       TEXT NOT NULL DEFAULT '[]', -- JSON
  page_label    TEXT NOT NULL,
  section       TEXT NOT NULL,
  position      INTEGER NOT NULL,           -- 目录顺序
  regions       TEXT NOT NULL DEFAULT '[]', -- JSON
  word_count    INTEGER NOT NULL DEFAULT 0,
  confidence    REAL NOT NULL DEFAULT 1.0,
  warnings      TEXT NOT NULL DEFAULT '[]', -- JSON
  html_path     TEXT NOT NULL,
  starred       INTEGER NOT NULL DEFAULT 0,
  read_later    INTEGER NOT NULL DEFAULT 0,
  UNIQUE (issue_id, slug)
);

CREATE TABLE paragraphs (
  article_id    INTEGER NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
  pid           TEXT NOT NULL,              -- "p1"
  position      INTEGER NOT NULL,
  kind          TEXT NOT NULL CHECK (kind IN ('body','subhead','pull_quote','list_item')),
  text          TEXT NOT NULL,
  regions       TEXT NOT NULL DEFAULT '[]', -- JSON
  PRIMARY KEY (article_id, pid)
);

CREATE TABLE figures (
  article_id    INTEGER NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
  fid           TEXT NOT NULL,              -- "f1"
  kind          TEXT NOT NULL CHECK (kind IN ('photo','chart')),
  is_lead       INTEGER NOT NULL DEFAULT 0,
  after_pid     TEXT,
  path          TEXT NOT NULL,
  width_px      INTEGER NOT NULL,
  height_px     INTEGER NOT NULL,
  caption       TEXT,
  credit        TEXT,
  source        TEXT NOT NULL,              -- JSON
  PRIMARY KEY (article_id, fid)
);

-- 编辑模式的手动修正；重新识别后要重放
CREATE TABLE corrections (
  id            INTEGER PRIMARY KEY,
  issue_id      INTEGER NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
  kind          TEXT NOT NULL,              -- merge / split / reorder / move_figure
  payload       TEXT NOT NULL,              -- JSON
  created_at    TEXT NOT NULL
);

-- 标注、标签、书签、进度 -------------------------------------------------
CREATE TABLE colors (
  id            INTEGER PRIMARY KEY,
  name          TEXT NOT NULL,
  hex           TEXT NOT NULL,
  style         TEXT NOT NULL CHECK (style IN ('highlight','underline','wavy')),
  hotkey        INTEGER CHECK (hotkey BETWEEN 1 AND 9),
  position      INTEGER NOT NULL,
  deleted_at    TEXT
);
INSERT INTO colors (id, name, hex, style, hotkey, position) VALUES
  (1,'引文','#7cc576','highlight',1,1),
  (2,'重点','#f08080','highlight',2,2),
  (3,'例子','#7fb2e5','highlight',3,3),
  (4,'疑问','#f5d76e','highlight',4,4),
  (5,'数据','#9b72c0','underline',5,5),
  (6,'好句子','#9e9e9e','wavy',6,6);

-- 删除期或文章时标注保留（article_id/issue_id 置空，出处看 source）
CREATE TABLE annotations (
  id            TEXT PRIMARY KEY,           -- UUID
  scope         TEXT NOT NULL CHECK (scope IN ('range','article','issue')),
  issue_id      INTEGER REFERENCES issues(id) ON DELETE SET NULL,
  article_id    INTEGER REFERENCES articles(id) ON DELETE SET NULL,
  color_id      INTEGER REFERENCES colors(id),
  start_pid     TEXT,
  start_offset  INTEGER,                    -- Unicode 码点
  end_pid       TEXT,
  end_offset    INTEGER,                    -- 不含
  quote         TEXT,
  prefix        TEXT,
  suffix        TEXT,
  anchored      INTEGER NOT NULL DEFAULT 1,
  note_markdown TEXT,
  source        TEXT NOT NULL,              -- JSON，见 annotation.schema.json
  reading_seconds INTEGER NOT NULL DEFAULT 0,
  created_at    TEXT NOT NULL,
  updated_at    TEXT NOT NULL,
  deleted_at    TEXT,
  CHECK (scope <> 'range' OR (color_id IS NOT NULL AND start_pid IS NOT NULL AND start_offset IS NOT NULL
         AND end_pid IS NOT NULL AND end_offset IS NOT NULL AND quote IS NOT NULL))
);
CREATE INDEX annotations_by_article ON annotations(article_id);

CREATE TABLE tags (
  id            INTEGER PRIMARY KEY,
  name          TEXT NOT NULL UNIQUE COLLATE NOCASE
);
CREATE TABLE annotation_tags (
  annotation_id TEXT NOT NULL REFERENCES annotations(id) ON DELETE CASCADE,
  tag_id        INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  PRIMARY KEY (annotation_id, tag_id)
);
CREATE TABLE article_tags (
  article_id    INTEGER NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
  tag_id        INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  PRIMARY KEY (article_id, tag_id)
);
CREATE TABLE issue_tags (
  issue_id      INTEGER NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
  tag_id        INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  PRIMARY KEY (issue_id, tag_id)
);

-- 主题本：保存的筛选条件
CREATE TABLE collections (
  id            INTEGER PRIMARY KEY,
  name          TEXT NOT NULL,
  filter        TEXT NOT NULL,              -- JSON
  created_at    TEXT NOT NULL
);

CREATE TABLE bookmarks (
  id            INTEGER PRIMARY KEY,
  article_id    INTEGER REFERENCES articles(id) ON DELETE SET NULL,
  pid           TEXT NOT NULL,
  name          TEXT,
  source        TEXT NOT NULL,              -- JSON
  created_at    TEXT NOT NULL,
  deleted_at    TEXT
);

CREATE TABLE reading_progress (
  article_id    INTEGER PRIMARY KEY REFERENCES articles(id) ON DELETE CASCADE,
  pid           TEXT,
  fraction      REAL NOT NULL DEFAULT 0,
  finished      INTEGER NOT NULL DEFAULT 0,
  total_seconds INTEGER NOT NULL DEFAULT 0,
  updated_at    TEXT NOT NULL
);
CREATE TABLE reading_log (
  day           TEXT NOT NULL,
  article_id    INTEGER REFERENCES articles(id) ON DELETE SET NULL,
  seconds       INTEGER NOT NULL
);

-- 设置；AI key 不进数据库（用 Windows 凭据管理器）
CREATE TABLE settings (
  key           TEXT PRIMARY KEY,
  value         TEXT NOT NULL               -- JSON
);
CREATE TABLE issue_settings (
  issue_id      INTEGER NOT NULL REFERENCES issues(id) ON DELETE CASCADE,
  key           TEXT NOT NULL,
  value         TEXT NOT NULL,
  PRIMARY KEY (issue_id, key)
);

-- 学习 -------------------------------------------------------------------
CREATE TABLE vocab (
  id            INTEGER PRIMARY KEY,
  lemma         TEXT NOT NULL UNIQUE COLLATE NOCASE,
  meaning       TEXT,
  lookup_count  INTEGER NOT NULL DEFAULT 0,
  in_book       INTEGER NOT NULL DEFAULT 0, -- 是否加入生词本
  ease          REAL NOT NULL DEFAULT 2.5,  -- 简化版 SM-2
  interval_days INTEGER NOT NULL DEFAULT 0,
  repetitions   INTEGER NOT NULL DEFAULT 0,
  due_at        TEXT,
  created_at    TEXT NOT NULL,
  updated_at    TEXT NOT NULL
);
CREATE TABLE vocab_contexts (
  id            INTEGER PRIMARY KEY,
  vocab_id      INTEGER NOT NULL REFERENCES vocab(id) ON DELETE CASCADE,
  surface       TEXT NOT NULL,              -- 原文里的词形
  sentence      TEXT NOT NULL,
  article_id    INTEGER REFERENCES articles(id) ON DELETE SET NULL,
  pid           TEXT,
  offset_cp     INTEGER,
  source        TEXT NOT NULL,              -- JSON
  created_at    TEXT NOT NULL
);
CREATE TABLE vocab_reviews (
  id            INTEGER PRIMARY KEY,
  vocab_id      INTEGER NOT NULL REFERENCES vocab(id) ON DELETE CASCADE,
  grade         INTEGER NOT NULL,
  reviewed_at   TEXT NOT NULL
);
CREATE TABLE proper_nouns (
  term          TEXT PRIMARY KEY COLLATE NOCASE,
  explanation   TEXT NOT NULL,
  origin        TEXT NOT NULL CHECK (origin IN ('local','ai','user'))
);

-- AI ---------------------------------------------------------------------
CREATE TABLE ai_cache (
  key           TEXT PRIMARY KEY,           -- 用途+模型+提示词版本+输入 的哈希
  purpose       TEXT NOT NULL,
  model         TEXT NOT NULL,
  output        TEXT NOT NULL,
  article_id    INTEGER REFERENCES articles(id) ON DELETE SET NULL,
  pid           TEXT,
  created_at    TEXT NOT NULL
);
CREATE TABLE ai_usage (
  id            INTEGER PRIMARY KEY,
  provider      TEXT NOT NULL,
  model         TEXT NOT NULL,
  input_tokens  INTEGER NOT NULL,
  output_tokens INTEGER NOT NULL,
  cost_cny      REAL,
  created_at    TEXT NOT NULL
);

-- 全文检索 ---------------------------------------------------------------
-- 英文正文：由 library 在写入、删除文章时维护，rowid = articles.id
CREATE VIRTUAL TABLE articles_fts USING fts5(title, body, tokenize = 'unicode61 remove_diacritics 2');

-- 笔记含中文：trigram；查询少于 3 个字时改用 LIKE。由触发器维护
CREATE VIRTUAL TABLE notes_fts USING fts5(annotation_id UNINDEXED, note, quote, tokenize = 'trigram');
CREATE TRIGGER annotations_ai AFTER INSERT ON annotations BEGIN
  INSERT INTO notes_fts VALUES (new.id, new.note_markdown, new.quote);
END;
CREATE TRIGGER annotations_au AFTER UPDATE OF note_markdown, quote ON annotations BEGIN
  DELETE FROM notes_fts WHERE annotation_id = old.id;
  INSERT INTO notes_fts VALUES (new.id, new.note_markdown, new.quote);
END;
CREATE TRIGGER annotations_ad AFTER DELETE ON annotations BEGIN
  DELETE FROM notes_fts WHERE annotation_id = old.id;
END;
