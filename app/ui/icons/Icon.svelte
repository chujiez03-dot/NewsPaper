<!-- 线性图标：24×24 网格、1.5 线宽、圆头圆角、跟随文字颜色。全部内联，不加载任何外部文件。 -->
<script lang="ts">
  const PATHS = {
    back: "M19 12H5M11 6l-6 6 6 6",
    left: "M15 6l-6 6 6 6",
    right: "M9 6l6 6-6 6",
    down: "M6 9l6 6 6-6",
    close: "M6 6l12 12M18 6L6 18",
    check: "M5 12.5l4.5 4.5L19 7.5",
    bookmark: "M7 4h10v16l-5-4-5 4z",
    copy: "M9 9h10v11H9zM5 15V4h10",
    star: "M12 4l2.5 5.2 5.5.8-4 3.9.9 5.6-4.9-2.6-4.9 2.6.9-5.6-4-3.9 5.5-.8z",
    dot: "M12 8.5a3.5 3.5 0 1 0 0 7a3.5 3.5 0 1 0 0-7z",
  } as const;
  type IconName = keyof typeof PATHS;

  let { name, size = "1.15em", filled = false }: { name: IconName; size?: string; filled?: boolean } = $props();
</script>

<svg
  viewBox="0 0 24 24"
  width={size}
  height={size}
  aria-hidden="true"
  focusable="false"
  class:filled={filled || name === "dot"}
>
  <path d={PATHS[name]} />
</svg>

<style>
  svg {
    display: inline-block;
    flex: none;
    vertical-align: -0.2em;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  svg.filled {
    fill: currentColor;
  }
</style>
