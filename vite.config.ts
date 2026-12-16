import { existsSync, readFileSync } from "node:fs";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { localNiqqud } from "./tools/lib/local-niqqud.ts";

const localTunes = new URL("./.cache/chimera/local-tunes.json", import.meta.url);

export default defineConfig(({ command, isPreview }) => ({
  define: {
    __LOCAL_TUNES__: command === "serve" && !isPreview && existsSync(localTunes)
      ? JSON.stringify(JSON.parse(readFileSync(localTunes, "utf8")))
      : "[]",
  },
  plugins: [react(), localNiqqud()],
  worker: { format: "es" },
  build: { target: "es2022", sourcemap: true },
  server: { host: "127.0.0.1", port: 5317, strictPort: true, allowedHosts: true },
  preview: { host: "127.0.0.1", port: 5318, strictPort: true, allowedHosts: true },
}));
