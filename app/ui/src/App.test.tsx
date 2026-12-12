import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

// 入口冒烟测试：确认最小前端入口能渲染，不虚构业务逻辑。
describe("App", () => {
  it("渲染产品名与空壳状态", () => {
    render(<App />);
    expect(screen.getByText("自适应窗口管理器")).toBeTruthy();
    expect(screen.getByText("托盘空壳运行中")).toBeTruthy();
  });
});
