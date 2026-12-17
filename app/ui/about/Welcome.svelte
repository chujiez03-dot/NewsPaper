<!-- 首次启动：书架上还没有任何报纸时的引导。不显示技术术语。 -->
<script lang="ts">
  import EmptyState from "../icons/EmptyState.svelte";

  let { importFiles, busy }: { importFiles: () => void; busy: boolean } = $props();
</script>

<section class="welcome" aria-labelledby="welcome-title">
  <EmptyState kind="paper" title="欢迎使用读报" hint="书架上还没有报纸，先导入第一份 PDF。" />
  <h2 id="welcome-title" class="sr">第一次使用</h2>
  <ol>
    <li>
      <strong>导入一份 PDF</strong>
      <span>
        点下面的「导入报纸」选择文件，或者直接把 PDF 文件拖进这个窗口。一期报纸大约需要十几秒到半分钟，请稍等。
      </span>
    </li>
    <li>
      <strong>开始阅读</strong>
      <span>导入完成后，书架上会出现这一期。点它的封面，再点文章标题就能读；选中文字可以划线、查词。</span>
    </li>
    <li>
      <strong>导出笔记（可以以后再设）</strong>
      <span>
        导出文件夹现在是空的，读报不会往任何地方写文件。想把笔记导出到 Obsidian 时，点「导出」再选一个文件夹。
      </span>
    </li>
    <li>
      <strong>AI 功能</strong>
      <span>翻译和讲解需要 AI 服务，目前没有配置，相关按钮是灰色的并写着「尚未配置 AI」。不影响阅读、划线和查词。</span>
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
