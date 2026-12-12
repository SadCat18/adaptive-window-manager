import { readFileSync } from "node:fs";
import { dirname, join, sep } from "node:path";
import { describe, expect, it } from "vitest";

// 工程配置回归测试：M0 不创建任何 WebView 窗口，且 Rust MSRV 须满足锁定依赖下限。
// vitest 在 jsdom 环境里 import.meta.url 不是 file 协议，故从 cwd 推 app/ 根目录：
// 在 app/ 下执行 npm test 时 cwd 即 app/，若 cwd 落在 ui/ 则其父目录即 app/。
function appDir(): string {
  const cwd = process.cwd();
  return cwd.endsWith(`${sep}ui`) ? dirname(cwd) : cwd;
}

describe("Tauri 工程配置", () => {
  it("主窗口 create 为 false（不预创建隐藏 WebView）", () => {
    const configPath = join(appDir(), "src-tauri", "tauri.conf.json");
    const config = JSON.parse(readFileSync(configPath, "utf8")) as {
      app: { windows: Array<Record<string, unknown>> };
    };
    expect(config.app.windows).toHaveLength(1);
    expect(config.app.windows[0].create).toBe(false);
  });

  it("workspace rust-version 与锁定 Tauri 下限 1.92 一致", () => {
    const cargoPath = join(appDir(), "src-tauri", "Cargo.toml");
    const cargoToml = readFileSync(cargoPath, "utf8");
    const match = cargoToml.match(/rust-version\s*=\s*"([^"]+)"/);
    expect(match?.[1]).toBe("1.92");
  });
});
