import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";

const route = "/__chimera/niqqud";
const model = fileURLToPath(new URL("../../.cache/chimera/phonikud.onnx", import.meta.url));
const script = fileURLToPath(new URL("../point-hebrew.py", import.meta.url));

export function localNiqqud(): Plugin {
  let busy = false;
  return {
    name: "chimera-local-niqqud",
    configureServer(server) {
      server.middlewares.use(route, async (req, res) => {
        const host = req.headers.host ?? "";
        const localHost = /^(127\.0\.0\.1|localhost|\[::1\])(?::\d+)?$/.test(host);
        const localPeer = ["127.0.0.1", "::1", "::ffff:127.0.0.1"].includes(req.socket.remoteAddress ?? "");
        const available = localHost && localPeer && existsSync(model);
        if (req.method !== "POST" || !available || req.headers.origin !== `http://${host}`) {
          res.writeHead(403).end();
          return;
        }
        if (busy) {
          res.writeHead(503).end();
          return;
        }
        busy = true;
        try {
          const chunks: Buffer[] = [];
          let bytes = 0;
          for await (const chunk of req) {
            bytes += chunk.length;
            if (bytes > 16_384) {
              res.writeHead(413).end();
              return;
            }
            chunks.push(chunk);
          }
          const pointed = await new Promise<string>((resolve, reject) => {
            const child = spawn("uv", ["run", script, "--model", model], {
              stdio: ["pipe", "pipe", "ignore"],
            });
            const timeout = setTimeout(() => child.kill("SIGKILL"), 30_000);
            child.stdin.on("error", reject);
            child.on("error", reject);
            let output = "";
            child.stdout.setEncoding("utf8").on("data", (chunk: string) => { output += chunk; });
            child.on("close", (code) => {
              clearTimeout(timeout);
              if (code === 0) resolve(output);
              else reject(new Error("Phonikud did not complete"));
            });
            child.stdin.end(Buffer.concat(chunks));
          });
          res.setHeader("Content-Type", "text/plain; charset=utf-8");
          res.end(pointed);
        } catch {
          res.writeHead(502).end();
        } finally {
          busy = false;
        }
      });
    },
  };
}
