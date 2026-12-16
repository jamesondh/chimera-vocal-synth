import type { Lang } from "../../wasm/engine.ts";
import { useNiqqud } from "../niqqud.ts";
import { Chip } from "./Screen.tsx";

const LANGS: { value: Lang; label: string; name: string }[] = [
  { value: "en", label: "EN", name: "English" },
  { value: "tr", label: "TR", name: "Turkish" },
  { value: "fi", label: "FI", name: "Finnish" },
  { value: "he", label: "HE", name: "Hebrew" },
];

/** The language typed words are read in: language chips for a screen's tools. `off` lights none (IPA input). */
export function LangPick(props: { value: Lang; onChange: (l: Lang) => void; off?: boolean }) {
  const { enabled, status, toggle } = useNiqqud();
  return (
    <div className="lang-pick" role="group" aria-label="Language">
      {LANGS.map((l) => (
        <Chip key={l.value} on={!props.off && props.value === l.value} onClick={() => props.onChange(l.value)} title={l.name} aria-label={l.name}>
          {l.label}
        </Chip>
      ))}
      {props.value === "he" && !props.off && (
        <Chip on={enabled} onClick={toggle} title="Add Hebrew vowel marks with local Phonikud">
          Auto Niqqud
        </Chip>
      )}
      {props.value === "he" && !props.off && enabled && status && (
        <span className="niqqud-status" role="status">{status === "working" ? "Adding niqqud…" : "Local model unavailable"}</span>
      )}
    </div>
  );
}
