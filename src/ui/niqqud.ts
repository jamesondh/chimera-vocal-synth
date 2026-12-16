import { create } from "zustand";

const endpoint = "/__chimera/niqqud";
const key = "chimera-auto-niqqud";

function saved(): boolean {
  try { return localStorage.getItem(key) === "true"; } catch { return false; }
}

export const useNiqqud = create<{ enabled: boolean; status: "" | "working" | "failed"; toggle: () => void }>((set, get) => ({
  enabled: saved(),
  status: "",
  toggle: () => {
    const enabled = !get().enabled;
    set({ enabled, status: "" });
    try { localStorage.setItem(key, String(enabled)); } catch { /* session only */ }
  },
}));

let last: { text: string; result: Promise<string> } | undefined;
let queue = Promise.resolve();

export function pointHebrew(text: string): Promise<string> {
  if (!useNiqqud.getState().enabled || !/[א-ת]/.test(text)) return Promise.resolve(text);
  if (last?.text === text) return last.result;
  const result = queue.then(async () => {
    if (!useNiqqud.getState().enabled) return text;
    useNiqqud.setState({ status: "working" });
    try {
      const response = await fetch(endpoint, { method: "POST", body: text });
      if (!response.ok || !response.headers.get("Content-Type")?.startsWith("text/plain")) throw new Error();
      const pointed = await response.text();
      useNiqqud.setState({ status: "" });
      return useNiqqud.getState().enabled ? pointed : text;
    } catch {
      if (last?.result === result) last = undefined;
      if (useNiqqud.getState().enabled) useNiqqud.setState({ status: "failed" });
      return text;
    }
  });
  last = { text, result };
  queue = result.then(() => {});
  return result;
}
