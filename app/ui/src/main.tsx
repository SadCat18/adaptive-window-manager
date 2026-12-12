import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { tokens } from "../tokens";
import "./styles.css";

// 把令牌注入 CSS 变量，样式表只引用变量，不出现颜色/字号字面量。
const rootStyle = document.documentElement.style;
rootStyle.setProperty("--color-background", tokens.colors.background);
rootStyle.setProperty("--color-foreground", tokens.colors.foreground);
rootStyle.setProperty("--color-muted", tokens.colors.muted);
rootStyle.setProperty("--font-size-title", tokens.fontSizes.title);
rootStyle.setProperty("--font-size-body", tokens.fontSizes.body);
rootStyle.setProperty("--spacing-md", tokens.spacing.md);

const rootElement = document.getElementById("root");
if (!rootElement) {
  throw new Error("缺少根节点 #root");
}

createRoot(rootElement).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
