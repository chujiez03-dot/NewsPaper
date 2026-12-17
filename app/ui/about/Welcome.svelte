<!-- 首次启动：书架上还没有任何报纸时的引导。不显示技术术语。 -->
<script lang="ts">
  import EmptyState from "../icons/EmptyState.svelte";

  let { importFiles, busy }: { importFiles: () => void; busy: boolean } = $props();
</script>

<section class="welcome" aria-labelledby="welcome-title">
  <EmptyState kind="paper" title="欢迎使用读报" hint="书架是空的，导入一份 PDF 开始。" />
  <h2 id="welcome-title" class="sr">首次使用</h2>
  <ol>
    <li>
      <strong>导入 PDF</strong>
      <span>点「导入报纸」选择文件，或把 PDF 拖进窗口。一期通常需要十几秒到半分钟。</span>
    </li>
    <li>
      <strong>阅读</strong>
      <span>导入后书架上会出现这一期。打开后点文章标题阅读，选中文字可以划线、查词。</span>
    </li>
    <li>
      <strong>导出笔记</strong>
      <span>导出文件夹默认为空，读报不会写入任何位置。要导出到 Obsidian 时，点「导出」并选择文件夹。</span>
    </li>
    <li>
      <strong>AI 功能</strong>
      <span>翻译和讲解需要 AI 服务，目前未配置，相关按钮为灰色并标注「尚未配置 AI」，不影响其他功能。</span>
    </li>
  </ol>
  <button class="primary go" onclick={importFiles} disabled={busy}>导入报纸</button>
</section>

<style>
  .welcome {
    padding: 8px 0 24px;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  ol {
    max-width: 640px;
    margin: 0 auto 20px;
    padding-left: 1.4em;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  li span {
    display: block;
    color: var(--muted);
    margin-top: 2px;
  }
  .go {
    display: block;
    margin: 0 auto;
  }
</style>
