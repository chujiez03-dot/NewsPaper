// 笔记的 Markdown 渲染。结果直接进 innerHTML，所以原始 HTML 一律当文字。

import MarkdownIt from "markdown-it";

/** 只认写全了的 http 和 https 链接。 */
export const isWebLink = (url: string) => /^https?:\/\/[^\s]+$/i.test(url);

const md = new MarkdownIt({ html: false, linkify: false, breaks: true });
md.validateLink = isWebLink;
// 图片语法关掉：预览不能自己去下载远程图片
md.disable("image");

export const renderNote = (text: string): string => md.render(text);
