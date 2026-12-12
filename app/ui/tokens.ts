// 设计令牌：颜色与字号只在这里定义，组件与样式表不写字面量（任务 71）。
export const tokens = {
  colors: {
    background: "#101418",
    foreground: "#e6edf3",
    muted: "#93a4b8",
  },
  fontSizes: {
    title: "20px",
    body: "14px",
  },
  spacing: {
    md: "16px",
  },
} as const;

export type Tokens = typeof tokens;
