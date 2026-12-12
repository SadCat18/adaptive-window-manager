import js from "@eslint/js";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: ["ui/dist", "src-tauri", "node_modules"],
  },
  {
    files: ["ui/src/**/*.{ts,tsx}", "ui/tokens.ts"],
    extends: [js.configs.recommended, ...tseslint.configs.recommended],
    languageOptions: {
      parserOptions: {
        ecmaFeatures: { jsx: true },
      },
    },
  },
  {
    files: ["vite.config.js", "eslint.config.js"],
    extends: [js.configs.recommended],
    languageOptions: {
      globals: {
        process: "readonly",
      },
    },
  },
);
