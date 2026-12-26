import { expect, test } from "bun:test";
import { build, type Rolldown } from "vite";

// The plugin's page runs in the system WebKit: on macOS 12 that's Safari 15's, which can't parse a
// class static block (`static { … }`, Safari 16.4+). three.js has six, and with them in the bundle
// the 3D view's chunk failed to load there and the view stayed black. `build.target` lowers them.
test("the built page has no class static blocks (macOS 12's WebKit can't parse them)", async () => {
  const built = (await build({ root: `${import.meta.dir}/..`, logLevel: "silent", build: { write: false, sourcemap: false } })) as Rolldown.RolldownOutput | Rolldown.RolldownOutput[];
  const files = (Array.isArray(built) ? built : [built]).flatMap((b) => b.output);
  const js = files.filter((f) => f.fileName.endsWith(".js"));
  expect(js.length).toBeGreaterThan(0);
  const blocks = js.flatMap((f) => {
    const code = f.type === "chunk" ? f.code : String(f.source);
    return [...code.matchAll(/\bstatic\s*\{/g)].map((m) => `${f.fileName}: …${code.slice(Math.max(0, m.index - 40), m.index + 40)}…`);
  });
  expect(blocks).toEqual([]);
}, 60_000);
