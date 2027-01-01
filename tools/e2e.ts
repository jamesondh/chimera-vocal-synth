/**
 * Headless-Chromium smoke test: loads the app, starts audio, interacts, collects console errors,
 * measures worklet load, and saves screenshots.
 * Usage: bun tools/e2e.ts [url] [outdir]
 */
import { chromium, type Locator, type Page } from "playwright-core";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:5318/";
const outDir = process.argv[3] ?? "out/e2e";
mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch({
  headless: true,
  args: ["--autoplay-policy=no-user-gesture-required", "--use-fake-ui-for-media-stream"],
});
const errors: string[] = [];
const logs: string[] = [];
async function run(viewport: { width: number; height: number }, tag: string) {
  const page = await browser.newPage({ viewport, deviceScaleFactor: 1 });
  page.on("console", (m) => {
    const t = `${m.type()}: ${m.text()}`;
    if (m.type() === "error") errors.push(`[${tag}] ${t}`);
    else logs.push(`[${tag}] ${t}`);
  });
  page.on("pageerror", (e) => errors.push(`[${tag}] pageerror: ${e.message}`));
  await page.goto(url, { waitUntil: "networkidle" });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${outDir}/${tag}-0-idle.png` });
  // the app opens on Sing; this run starts in Play
  await page.getByRole("radio", { name: "Play" }).click();
  if (tag === "desktop") await grabTongueFirst(page, tag);
  else {
    // each tab's main button starts the audio: Play's breathes
    await page.getByRole("button", { name: /^Breathe$/ }).click();
    await page.waitForTimeout(1800);
  }
  await page.screenshot({ path: `${outDir}/${tag}-1-running.png` });
  // drag the tongue body handle via the canvas: find it by probing (center-ish of viewport)
  const box = await page.locator(".anatomy canvas").boundingBox();
  if (box) {
    // move over likely tongue area and drag up/forward
    const sx = box.x + box.width * 0.47, sy = box.y + box.height * 0.42;
    await page.mouse.move(sx, sy);
    await page.mouse.down();
    await page.mouse.move(sx + 40, sy - 30, { steps: 10 });
    await page.mouse.up();
  }
  // vowel map drag
  const vm = await page.locator(".vowel-map").boundingBox();
  if (vm) {
    await page.mouse.move(vm.x + vm.width * 0.2, vm.y + vm.height * 0.2);
    await page.mouse.down();
    await page.mouse.move(vm.x + vm.width * 0.8, vm.y + vm.height * 0.8, { steps: 20 });
    await page.mouse.up();
  }
  await page.keyboard.down("d");
  await page.waitForTimeout(900);
  await page.screenshot({ path: `${outDir}/${tag}-2-played.png` });
  await page.keyboard.up("d");
  // Z and X move the on-screen keys at once (they waited for the next note, and a click on them
  // meanwhile played the old octave)
  const firstKey = page.locator(".keys .key.white").first();
  const lowest = await firstKey.getAttribute("aria-label");
  await page.keyboard.press("x");
  const raised = await firstKey.getAttribute("aria-label");
  await page.keyboard.press("z");
  const back = await firstKey.getAttribute("aria-label");
  logs.push(`[${tag}] octave keys: ${lowest} → x → ${raised} → z → ${back}`);
  const num = (l: string | null) => Number(l?.replace("Note ", ""));
  if (num(raised) !== num(lowest) + 12 || back !== lowest) errors.push(`[${tag}] Z/X didn't move the on-screen keys: ${lowest} → ${raised} → ${back}`);
  // a key held with the mouse while X redraws it away is still released when the mouse lifts
  await firstKey.scrollIntoViewIfNeeded();
  const kb = (await firstKey.boundingBox())!;
  await page.mouse.move(kb.x + kb.width / 2, kb.y + kb.height - 10);
  await page.mouse.down();
  const pressed = await page.locator(".keys .key.down").count();
  await page.keyboard.press("x");
  await page.mouse.up();
  await page.keyboard.press("z");
  const stuck = await page.locator(".keys .key.down").count();
  logs.push(`[${tag}] octave keys: ${pressed} held with the mouse across X, ${stuck} still down after release`);
  if (pressed !== 1) errors.push(`[${tag}] the mouse didn't hold the lowest on-screen key (${pressed} down)`);
  if (stuck) errors.push(`[${tag}] a key held with the mouse while X was pressed stayed down after the mouse lifted`);
  const loadText = await page.locator(".load").textContent().catch(() => null);
  logs.push(`[${tag}] load: ${loadText}`);
  // speak mode
  await page.getByRole("radio", { name: "Speak" }).click();
  await page.waitForTimeout(200);
  await page.getByRole("button", { name: /^Speak$/ }).click();
  await page.waitForTimeout(1500);
  await page.screenshot({ path: `${outDir}/${tag}-3-speak.png`, fullPage: true });
  const trans = await page.locator(".transcription").textContent();
  logs.push(`[${tag}] transcription: ${trans}`);
  // speech breathes by itself: Play's held breath must not drone on once the phrase is over
  const speechRms: number[] = [];
  for (let i = 0; i < 12; i++) {
    await page.waitForTimeout(250);
    speechRms.push(
      await page.evaluate(() => {
        // @ts-expect-error debug handle
        return window.__chimeraEngine?.latest?.t?.outRms ?? -1;
      }),
    );
  }
  logs.push(`[${tag}] speech rms then silence ${speechRms.map((r) => r.toFixed(4)).join(",")}`);
  if (!(Math.max(...speechRms.slice(-3)) < 1e-3)) errors.push(`[${tag}] voice still sounding after the phrase: ${speechRms.slice(-3).join(",")}`);
  // the Examples menu puts a phrase in the box as text (not IPA), then reads Examples again, so
  // the same phrase can be picked a second time
  const examples = page.getByRole("combobox", { name: "Examples" });
  const sayBox = page.locator(".say textarea");
  const ipaChip = page.getByRole("button", { name: "Text is IPA" });
  const SHELLS = "She sells sea shells by the sea shore.";
  await ipaChip.click();
  await examples.selectOption({ label: SHELLS });
  const picked = { box: await sayBox.inputValue(), menu: await examples.inputValue(), ipa: await ipaChip.getAttribute("aria-pressed") };
  await sayBox.fill("Something else.");
  await examples.selectOption({ label: SHELLS });
  const again = await sayBox.inputValue();
  logs.push(`[${tag}] example picked: ${JSON.stringify(picked)}, picked again: "${again}"`);
  if (picked.box !== SHELLS || picked.menu !== "" || picked.ipa !== "false" || again !== SHELLS) errors.push(`[${tag}] the Examples menu didn't put the phrase in as text and reset (${JSON.stringify(picked)}, again "${again}")`);
  // nothing under the text box moves for an example, or for how it was read (the reading wrapped, and
  // pushed Speak down as it was pressed); the box holds all of a longer text, up to its limit
  const at = async (sel: string) => Math.round((await page.locator(sel).boundingBox())!.y + (await page.evaluate(() => scrollY)));
  const hidden = () => page.locator(".words-field textarea").evaluate((t) => t.scrollHeight - t.clientHeight);
  const spots = new Set<number>();
  // (Spanish's accent menu comes under the button, so it doesn't count)
  for (const l of ["Turkish", "Spanish", "Finnish", "English"]) {
    await page.locator(".right-speak").getByRole("button", { name: l }).click();
    for (const v of await examples.locator("option:not([disabled])").evaluateAll((os) => (os as HTMLOptionElement[]).map((o) => o.value))) {
      await examples.selectOption(v);
      spots.add(await at(".act-primary"));
      if (await hidden()) errors.push(`[${tag}] the text box hides part of "${v}"`);
    }
  }
  const unsaid = await page.locator(".transcription").textContent();
  await page.locator(".act-primary").click();
  await page.waitForFunction((was) => document.querySelector(".transcription")!.textContent !== was, unsaid, { timeout: 15000 });
  spots.add(await at(".act-primary"));
  await page.locator(".act-primary").click();
  logs.push(`[${tag}] Speak's button over every example: ${[...spots].join(", ")} px down`);
  if (spots.size !== 1) errors.push(`[${tag}] Speak's button moves with the example or its reading: ${[...spots].join(", ")} px`);
  const beforeClear = await sayBox.inputValue();
  await page.getByRole("button", { name: "Clear the words" }).click();
  const cleared = await sayBox.inputValue();
  await page.keyboard.press("Control+z");
  if (cleared || (await sayBox.inputValue()) !== beforeClear) errors.push(`[${tag}] clearing the box left "${cleared}", or undo didn't bring the words back`);
  // Sing's box grows with a long song, then scrolls; the syllables keep two rows and follow the marked one
  await page.getByRole("radio", { name: "Sing" }).click();
  const lyricsBox = page.locator(".lyrics textarea");
  const ownLyrics = await lyricsBox.inputValue();
  const heights = () => page.evaluate(() => [".words-field", ".syllables"].map((s) => Math.round(document.querySelector(s)!.getBoundingClientRect().height)));
  const [short_, two] = await heights();
  await lyricsBox.fill("a line of a long song\n".repeat(4).trim());
  const [longer, two2] = await heights();
  if (!(longer > short_) || (await hidden())) errors.push(`[${tag}] the lyrics box didn't grow to hold four lines (${short_} → ${longer} px)`);
  await lyricsBox.fill("a line of a long song\n".repeat(30).trim());
  const [longest, two3] = await heights();
  if (longest > 220 || !(await hidden())) errors.push(`[${tag}] thirty lines of lyrics aren't scrolled in the box (${longest} px)`);
  if (two !== two2 || two !== two3) errors.push(`[${tag}] the syllables' height moves with the lyrics: ${two}, ${two2}, ${two3} px`);
  await page.locator(".syl").nth(170).click(); // and takes the focus out of the box, so the key sings
  await page.locator(".syllables").evaluate((e) => (e.scrollTop = 0));
  await page.keyboard.press("d");
  await page.waitForTimeout(300);
  const inView = () => page.evaluate(() => {
    const box = document.querySelector(".syllables")!.getBoundingClientRect(), m = document.querySelector(".syl.next")!.getBoundingClientRect();
    return m.top >= box.top - 1 && m.bottom <= box.bottom + 1;
  });
  const marked = await inView();
  logs.push(`[${tag}] a longer song: the lyrics box ${short_} → ${longer} → ${longest} px, syllables ${two} px, the marked one in view: ${marked}`);
  if (!marked) errors.push(`[${tag}] the next syllable is scrolled out of sight`);
  // stopping a tune on the syllable marked for the keys moves no mark, and still brings it back into view
  await lyricsBox.fill("a line of a long song\n".repeat(31).trim());
  await page.locator(".act-primary").click();
  await page.evaluate(async () => {
    const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
    for (let i = 0; i < 1500 && !document.querySelector(".syl")!.classList.contains("now"); i++) await wait(10);
    await wait(50); // the page has followed it: now scroll away, and stop before the second syllable
    document.querySelector(".syllables")!.scrollTop = 1000;
    document.querySelector<HTMLElement>(".act-primary")!.click();
  });
  await page.waitForFunction(() => document.querySelector(".syl.next"));
  await page.waitForTimeout(100);
  if (!(await inView())) errors.push(`[${tag}] stopping the tune left the next syllable out of sight`);
  // back to the start from far into the song, with a button that never scrolls away
  await page.locator(".syl").nth(170).click();
  await page.getByRole("button", { name: "From the start" }).click();
  if ((await page.locator(".syl.next").evaluate((e) => e === document.querySelector(".syl"))) !== true || !(await inView())) errors.push(`[${tag}] From the start didn't show the first syllable`);
  // Spanish's accent menu fills its frame
  await page.locator(".right-sing").getByRole("button", { name: "Spanish" }).click();
  const slack = await page.getByRole("combobox", { name: "Accent" }).evaluate((e) => Math.round(e.closest(".menu")!.getBoundingClientRect().width - e.getBoundingClientRect().width));
  if (slack > 4) errors.push(`[${tag}] Sing's accent menu leaves ${slack} px of its frame dead`);
  await page.locator(".right-sing").getByRole("button", { name: "English" }).click();
  await page.locator(".syl").nth(170).click();
  // and stays in view at another width; and Tab passes all of them in one press
  const size = page.viewportSize()!;
  await page.setViewportSize({ width: 320, height: size.height });
  await page.waitForTimeout(300);
  const turned = await inView();
  await page.setViewportSize(size);
  if (!turned) errors.push(`[${tag}] the next syllable is out of sight once the window is narrower`);
  await page.locator(".syl.next").focus();
  await page.keyboard.press("ArrowRight");
  const along = await page.evaluate(() => [...document.querySelectorAll(".syl")].indexOf(document.activeElement!) - [...document.querySelectorAll(".syl")].indexOf(document.querySelector(".syl.next")!));
  await page.locator(".syl.next").focus();
  const stops: string[] = [];
  for (let i = 0; i < 2 && !stops.includes("Sing"); i++) {
    await page.keyboard.press("Tab");
    stops.push(await page.evaluate(() => document.activeElement!.textContent!.trim()));
  }
  // from wherever the arrows left the focus, not back through the marked one
  await page.locator(".syl.next").focus();
  await page.keyboard.press("Home");
  await page.keyboard.press("Tab");
  if (await page.evaluate(() => document.activeElement!.classList.contains("syl"))) errors.push(`[${tag}] Tab from the first syllable went to another syllable`);
  await page.locator(".syl.next").focus();
  await page.keyboard.press("End");
  await page.keyboard.press("Shift+Tab");
  if (await page.evaluate(() => document.activeElement!.classList.contains("syl"))) errors.push(`[${tag}] Shift+Tab from the last syllable went to another syllable`);
  if (along !== 1 || !stops.includes("Sing")) errors.push(`[${tag}] from the marked syllable → moved ${along}, and Tab went to ${stops.join(", ")}, not Sing`);
  await lyricsBox.fill(ownLyrics);
  await page.getByRole("radio", { name: "Speak" }).click();
  await page.locator("button.ipa", { hasText: "ʃ" }).first().click();
  await page.waitForTimeout(700);
  await page.screenshot({ path: `${outDir}/${tag}-4-pad.png` });
  // IPA mode tells the person which symbols the voice will not say (it used to drop them without a
  // word: upstream issue 52), as they type; plain text and clean IPA get no notice
  const notice = page.locator(".say-skipped");
  const box_ = page.getByRole("textbox", { name: /to speak/ });
  const noticeText = async () => ((await notice.textContent()) ?? "").trim();
  if ((await notice.getAttribute("aria-live")) !== "polite") errors.push(`[${tag}] the skipped-symbols notice is not a polite live region`);
  if (await noticeText()) errors.push(`[${tag}] the skipped-symbols notice shows with IPA mode off: ${await noticeText()}`);
  await ipaChip.click(); // IPA mode on (a toggle button)
  await box_.fill("ɕiɛ˥˩");
  const shown = await noticeText();
  logs.push(`[${tag}] skipped-symbols notice: ${shown}`);
  if (!/Not said/.test(shown) || !shown.includes("˥") || !shown.includes("˩")) errors.push(`[${tag}] typing IPA with tone letters showed no notice naming them: "${shown}"`);
  // the notice keeps to its own row (the empty reading above it once pushed it onto the Speak button)
  const below = await notice.evaluate((e) => e.getBoundingClientRect().bottom - e.parentElement!.getBoundingClientRect().bottom);
  if (below > 1) errors.push(`[${tag}] the skipped-symbols notice hangs ${below.toFixed(1)} px out of its row, over the buttons`);
  await page.screenshot({ path: `${outDir}/${tag}-4-speak-skipped.png`, fullPage: true });
  // a long notice scrolls sideways, and the next one starts at its start
  const odd = (from: number) => Array.from({ length: 150 }, (_, i) => String.fromCodePoint(from + i)).join("");
  await box_.fill(odd(0x4e00));
  const scrolled = await notice.evaluate((e) => ((e.scrollLeft = 300), e.scrollLeft));
  await box_.fill(odd(0x5e00));
  const nextAt = await notice.evaluate((e) => e.scrollLeft);
  if (!scrolled || nextAt) errors.push(`[${tag}] the skipped-symbols notice was scrolled ${scrolled} px, and the next one starts ${nextAt} px in`);
  await box_.fill("ˈhɛloʊ");
  if (await noticeText()) errors.push(`[${tag}] the notice stayed for IPA the voice says: ${await noticeText()}`);
  await box_.fill("ɕiɛ˥˩");
  await box_.fill("");
  if (await noticeText()) errors.push(`[${tag}] clearing the box left the notice: ${await noticeText()}`);
  await box_.fill("ɕiɛ˥˩");
  await ipaChip.click(); // and off
  if (await noticeText()) errors.push(`[${tag}] turning IPA mode off left the notice: ${await noticeText()}`);
  // one language for Speak and Sing: TR chosen in Speak is lit in Sing, and still chosen when Speak
  // comes back (it was Speak's own state, reset whenever the tab remounted)
  const tr = (scope: string) => page.locator(scope).getByRole("button", { name: "Turkish" });
  await tr(".right-speak").click();
  await page.getByRole("radio", { name: "Sing" }).click();
  await page.waitForTimeout(200);
  const inSing = await tr(".right-sing").getAttribute("aria-pressed");
  await page.getByRole("radio", { name: "Speak" }).click();
  await page.waitForTimeout(200);
  const speakAgain = { chip: await tr(".right-speak").getAttribute("aria-pressed"), box: await sayBox.inputValue() };
  logs.push(`[${tag}] language: TR in Speak, in Sing ${inSing}; Speak again ${JSON.stringify(speakAgain)}`);
  if (inSing !== "true" || speakAgain.chip !== "true" || speakAgain.box !== "Merhaba, nasılsın?") errors.push(`[${tag}] Speak and Sing don't share the language (Sing ${inSing}, Speak again ${JSON.stringify(speakAgain)})`);
  await page.locator(".right-speak").getByRole("button", { name: "English" }).click();
  // sing mode: a key sings the marked syllable and moves the cursor; legato; a demo song
  await page.getByRole("radio", { name: "Sing" }).click();
  await page.waitForTimeout(600);
  const rms = () =>
    page.evaluate(() => {
      // @ts-expect-error debug handle
      return window.__chimeraEngine?.latest?.t?.outRms ?? -1;
    });
  const nextSyl = () => page.locator(".syl.next").textContent().catch(() => null);
  const sylBefore = await nextSyl();
  await page.keyboard.down("d");
  await page.waitForTimeout(450);
  const singing = await rms();
  await page.keyboard.down("g"); // legato into the next syllable
  await page.waitForTimeout(350);
  await page.keyboard.up("d");
  await page.waitForTimeout(250);
  await page.keyboard.up("g");
  await page.waitForTimeout(900);
  const after = await rms();
  const sylAfter = await nextSyl();
  logs.push(`[${tag}] sing: next syllable ${sylBefore} -> ${sylAfter}, rms while held ${singing.toFixed(4)}, then silence ${after.toFixed(4)}`);
  if (!(singing > 0.01)) errors.push(`[${tag}] a sung key made no sound (${singing})`);
  if (!(after < 1e-3)) errors.push(`[${tag}] voice still sounding after the sung notes: ${after}`);
  if (sylBefore === sylAfter) errors.push(`[${tag}] the syllable cursor did not move (${sylBefore})`);
  // a menu isn't an instrument: a letter typed in it picks an entry, it doesn't play a note
  await page.getByRole("combobox", { name: "Tune" }).focus();
  await page.keyboard.down("d");
  const menuNotes = await page.locator(".keys .key.down").count();
  await page.keyboard.up("d");
  if (menuNotes) errors.push(`[${tag}] a key typed in the tune menu played a note`);
  await page.getByRole("combobox", { name: "Tune" }).selectOption({ label: "Dreamy" });
  await page.getByRole("button", { name: /^Sing$/ }).click();
  await page.waitForTimeout(2200);
  const demoRms = await rms();
  const demoNow = await page.locator(".syl.now").textContent().catch(() => null);
  await page.screenshot({ path: `${outDir}/${tag}-5-sing.png`, fullPage: tag !== "desktop" });
  await page.getByRole("button", { name: /^Stop$/ }).click();
  await page.waitForTimeout(700);
  const demoStopped = await rms();
  logs.push(`[${tag}] sing a tune: rms ${demoRms.toFixed(4)} on "${demoNow}", after stop ${demoStopped.toFixed(4)}`);
  if (!(demoRms > 0.01) || !demoNow) errors.push(`[${tag}] the tune is not singing the lyrics (rms ${demoRms}, syllable ${demoNow})`);
  if (!(demoStopped < 1e-3)) errors.push(`[${tag}] the tune still sounding after stop: ${demoStopped}`);
  // bestiary: every creature, its first call, a key in held-voice mode, and the sustain toggle
  await page.getByRole("radio", { name: "Bestiary" }).click();
  await page.waitForTimeout(300);
  const names = await page.locator(".specimen-name").allTextContents();
  for (const [i, name] of names.entries()) {
    await page.locator(".specimen").nth(i).click();
    await page.waitForTimeout(250);
    await page.locator(".act-call").first().click();
    await page.waitForTimeout(1300);
    const slug = name.toLowerCase().replace(/[^a-z]+/g, "-");
    if (tag === "desktop" || i === 0) await page.screenshot({ path: `${outDir}/${tag}-5-${slug}.png`, fullPage: tag !== "desktop" });
    const state = await page.evaluate(() => {
      // @ts-expect-error debug handle
      const e = window.__chimeraEngine;
      const t = e?.latestCreature?.t;
      return t ? { id: t.id, rms: t.outRms, call: t.call, load: e.load } : null;
    });
    logs.push(`[${tag}] creature ${name}: ${JSON.stringify(state)}`);
  }
  // the sounding call's button reads Stop, and stops it (start one if the last has ended)
  const stop = page.getByRole("button", { name: /^Stop$/ });
  if (!(await stop.count())) {
    await page.locator(".act-call").first().click();
    await page.waitForTimeout(500);
  }
  await stop.click();
  await page.waitForTimeout(400);
  const callAfterStop = await page.evaluate(() => {
    // @ts-expect-error debug handle
    return window.__chimeraEngine?.latestCreature?.t?.call ?? null;
  });
  logs.push(`[${tag}] creature call after Stop: ${callAfterStop}`);
  if (callAfterStop !== null) errors.push(`[${tag}] the call kept sounding after Stop (${callAfterStop})`);
  await page.keyboard.down("g");
  await page.waitForTimeout(600);
  const held = await page.evaluate(() => {
    // @ts-expect-error debug handle
    const t = window.__chimeraEngine?.latestCreature?.t;
    return t ? { gate: t.gate, rms: t.outRms } : null;
  });
  await page.keyboard.up("g");
  logs.push(`[${tag}] held key: ${JSON.stringify(held)}`);
  // beatbox: preset, play, playhead + level from telemetry, a pad, stop
  await page.getByRole("radio", { name: "Beatbox" }).click();
  await page.waitForTimeout(300);
  await page.getByRole("combobox", { name: "Pattern" }).selectOption("Breakbeat");
  await page.getByRole("button", { name: /^Play beat$/ }).click();
  const beatSamples: { step: number; rms: number }[] = [];
  for (let i = 0; i < 8; i++) {
    await page.waitForTimeout(250);
    beatSamples.push(
      await page.evaluate(() => {
        // @ts-expect-error debug handle
        const t = window.__chimeraEngine?.latest;
        return { step: t?.beatStep ?? -2, rms: t?.t?.outRms ?? -1 };
      }),
    );
  }
  await page.screenshot({ path: `${outDir}/${tag}-6-beatbox.png`, fullPage: tag !== "desktop" });
  logs.push(`[${tag}] beatbox steps ${beatSamples.map((b) => b.step).join(",")} rms ${beatSamples.map((b) => b.rms.toFixed(3)).join(",")}`);
  await page.locator(".pad").first().dispatchEvent("pointerdown");
  await page.waitForTimeout(300);
  await page.getByRole("button", { name: /^Stop$/ }).click();
  await page.waitForTimeout(300);
  // Space presses the tab's main button (here: the beat on, then off), unless typing
  await page.locator("body").click({ position: { x: 2, y: 2 } });
  await page.keyboard.press("Space");
  await page.waitForTimeout(700);
  const spaceOn = await page.getByRole("button", { name: /^Stop$/ }).count();
  await page.keyboard.press("Space");
  await page.waitForTimeout(300);
  const spaceOff = await page.getByRole("button", { name: /^Play beat$/ }).count();
  logs.push(`[${tag}] beatbox space: playing ${spaceOn}, stopped ${spaceOff}`);
  if (spaceOn !== 1 || spaceOff !== 1) errors.push(`[${tag}] Space didn't start and stop the beat (${spaceOn}, ${spaceOff})`);
  // back to the human voice
  await page.getByRole("radio", { name: "Play" }).click();
  await page.waitForTimeout(600);
  const human = await page.evaluate(() => {
    // @ts-expect-error debug handle
    const e = window.__chimeraEngine;
    return { human: !!e?.latest, creature: !!e?.latestCreature };
  });
  logs.push(`[${tag}] back to play: ${JSON.stringify(human)}`);
  // a device that keeps up keeps the full rate through the whole run (the fallback is for slow ones)
  const rate = await page.evaluate(() => {
    // @ts-expect-error debug handle
    return window.__chimeraEngine?.ctx?.sampleRate ?? -1;
  });
  logs.push(`[${tag}] rate after the run: ${rate} Hz`);
  if (rate !== 48000) errors.push(`[${tag}] this machine fell back to ${rate} Hz (it keeps up at 48 kHz)`);
  await page.close();
}

// a start that failed (the worklet didn't load) can be retried from the same button: the retry
// builds the audio again instead of resuming the empty context and reporting success
{
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => errors.push(`[retry] pageerror: ${e.message}`));
  // the worklet's fetch isn't the page's (route() never sees it): fail the first addModule instead
  await page.addInitScript(() => {
    const add = AudioWorklet.prototype.addModule;
    let calls = 0;
    AudioWorklet.prototype.addModule = function (this: AudioWorklet, ...a: Parameters<typeof add>) {
      (window as unknown as { __worklets: number }).__worklets = ++calls;
      return calls === 1 ? Promise.reject(new Error("worklet blocked by the test")) : add.apply(this, a);
    };
  });
  await page.goto(url, { waitUntil: "networkidle" });
  await page.getByRole("radio", { name: "Play" }).click();
  await page.getByRole("button", { name: /^Breathe$/ }).click();
  const failed = await page.getByText(/Audio could not start/).waitFor({ timeout: 10000 }).then(() => true, () => false);
  await page.getByRole("button", { name: /^Breathe$/ }).click();
  await page.waitForTimeout(1500);
  const running = await page.evaluate(() => {
    // @ts-expect-error debug handle
    return !!window.__chimeraEngine?.latest;
  });
  const worklets = await page.evaluate(() => (window as unknown as { __worklets?: number }).__worklets ?? 0);
  logs.push(`[retry] first start failed: ${failed}, worklet requests ${worklets}, running after retry: ${running}`);
  if (!failed) errors.push("[retry] blocking the worklet didn't make the first start fail");
  if (!running) errors.push(`[retry] the retry after a failed start didn't start the audio (${worklets} worklet requests)`);
  await page.close();
}

// the very first key in Sing mode, before audio has started, still sings once audio is up
{
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => errors.push(`[first-key] pageerror: ${e.message}`));
  await page.goto(url, { waitUntil: "networkidle" });
  await page.getByRole("radio", { name: "Sing" }).click();
  await page.keyboard.down("d");
  await page.waitForTimeout(1200);
  const level = await page.evaluate(() => {
    // @ts-expect-error debug handle
    return window.__chimeraEngine?.latest?.t?.outRms ?? -1;
  });
  await page.keyboard.up("d");
  logs.push(`[first-key] sing before start: rms ${level.toFixed(4)}`);
  if (!(level > 0.01)) errors.push(`[first-key] the first sung key, pressed before audio started, made no sound (${level})`);
  await page.close();
}

// an arrow key moves every encoder, on every page of Sing and Beatbox: on one whose value is
// rounded (Key, Tempo), an arrow once moved a thousandth of the dial and the rounding put it back
{
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => errors.push(`[arrow-keys] pageerror: ${e.message}`));
  await page.goto(url, { waitUntil: "networkidle" });
  const stuck: string[] = [];
  let turned = 0;
  for (const mode of ["Sing", "Beatbox"]) {
    await page.getByRole("radio", { name: mode }).click();
    const tabs = page.locator(".right .enc-tab");
    for (let t = 0; t < Math.max(1, await tabs.count()); t++) {
      if (await tabs.count()) await tabs.nth(t).click();
      const inputs = page.locator(".right .enc-input");
      for (let i = 0; i < (await inputs.count()); i++) {
        const input = inputs.nth(i);
        const was = await input.inputValue();
        await input.focus();
        await page.keyboard.press("ArrowRight");
        // at the top of its range it can only go down
        if ((await input.inputValue()) === was) await page.keyboard.press("ArrowLeft");
        const now = await input.inputValue();
        turned++;
        if (now === was) stuck.push(`${mode} ${await input.getAttribute("aria-valuetext")}`);
      }
    }
  }
  logs.push(`[arrow-keys] ${turned} encoders turned by an arrow key, ${stuck.length} stuck`);
  if (!turned) errors.push("[arrow-keys] found no encoders to turn");
  if (stuck.length) errors.push(`[arrow-keys] an arrow key didn't move: ${stuck.join(", ")}`);
  await page.close();
}

// the voice runs at 48 kHz on a 192 kHz device: at the device's rate it took ~3x the CPU and
// starved the worklet (issue #33). The patched constructor plays a device whose default is 192 kHz.
{
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => errors.push(`[device-rate] pageerror: ${e.message}`));
  await page.addInitScript(() => {
    const Device = window.AudioContext;
    window.AudioContext = class extends Device {
      constructor(o: AudioContextOptions = {}) {
        super({ sampleRate: 192000, ...o });
      }
    };
  });
  await page.goto(url, { waitUntil: "networkidle" });
  await page.getByRole("radio", { name: "Play" }).click();
  await page.getByRole("button", { name: /^Breathe$/ }).click();
  await page.waitForTimeout(1500);
  const rate = await page.evaluate(() => {
    // @ts-expect-error debug handle
    return window.__chimeraEngine?.ctx?.sampleRate ?? -1;
  });
  logs.push(`[device-rate] a 192 kHz device runs the voice at ${rate} Hz`);
  if (rate !== 48000) errors.push(`[device-rate] the voice ran at ${rate} Hz on a 192 kHz device (want 48000)`);
  await page.close();
}

// a device too slow for 48 kHz falls back to 32 kHz and keeps sounding; one too slow for that says
// so (issues #86, #113). The patched node adds to the load the worklet reports: at 48 kHz only
// (it keeps up at 32), or at every rate. "-gesture": the browser holds the 32 kHz context, built
// without a gesture, until there is one (its resume() doesn't settle till then): the rebuild must
// still finish, and the next tap must bring the sound back.
for (const slowAt of ["48000", "any", "48000-gesture"]) {
  const tag = `slow-${slowAt}`;
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => errors.push(`[${tag}] pageerror: ${e.message}`));
  await page.addInitScript((slowAt) => {
    if (slowAt.endsWith("-gesture")) {
      let gestured = false;
      window.addEventListener("pointerdown", () => (gestured = true), { capture: true });
      const Device = window.AudioContext, resume = Device.prototype.resume;
      window.AudioContext = class extends Device {
        constructor(o?: AudioContextOptions) {
          super(o);
          // (the autoplay switch starts a context after its constructor: hold it at each start)
          // (only a tap after it counts: the one that started the audio came before)
          if (this.sampleRate === 32000) gestured = false;
          if (this.sampleRate === 32000) this.addEventListener("statechange", () => !gestured && this.state === "running" && void this.suspend());
        }
        override resume(): Promise<void> {
          return this.sampleRate !== 32000 || gestured ? resume.call(this) : new Promise<void>(() => {});
        }
      };
    }
    const Node = window.AudioWorkletNode;
    const onmessage = Object.getOwnPropertyDescriptor(MessagePort.prototype, "onmessage")!;
    window.AudioWorkletNode = class extends Node {
      constructor(ctx: BaseAudioContext, name: string, o?: AudioWorkletNodeOptions) {
        super(ctx, name, o);
        const port = this.port, slow = slowAt === "any" || String(ctx.sampleRate) === slowAt.split("-")[0];
        let h: ((e: MessageEvent) => void) | null = null;
        Object.defineProperty(port, "onmessage", {
          get: () => h,
          set(f: ((e: MessageEvent) => void) | null) {
            h = f;
            onmessage.set!.call(port, f && ((e: MessageEvent) => f(slow && "load" in e.data ? ({ data: { ...e.data, load: e.data.load + 1.5 } } as MessageEvent) : e)));
          },
        });
      }
    };
  }, slowAt);
  await page.goto(url, { waitUntil: "networkidle" });
  await page.getByRole("radio", { name: "Play" }).click();
  await page.getByRole("button", { name: /^Breathe$/ }).click();
  // the start's warm-up and the averaging, at each rate
  await page.waitForTimeout(10000);
  const state = await page.evaluate(() => {
    // @ts-expect-error debug handle
    const e = window.__chimeraEngine;
    return { rate: e?.ctx?.sampleRate ?? -1, rms: e?.latest?.t?.outRms ?? -1 };
  });
  if (slowAt.endsWith("-gesture")) {
    const held = await page.evaluate(() => {
      // @ts-expect-error debug handle
      return window.__chimeraEngine?.ctx?.state;
    });
    await page.locator(".wordmark").click();
    await page.waitForTimeout(1500);
    state.rms = await page.evaluate(() => {
      // @ts-expect-error debug handle
      return window.__chimeraEngine?.latest?.t?.outRms ?? -1;
    });
    logs.push(`[${tag}] the 32 kHz context was ${held} until a tap`);
    if (held !== "suspended") errors.push(`[${tag}] the held context was ${held} before the tap (the test's patch didn't hold it)`);
  }
  const warned = await page.getByText(/This device can't keep up/).isVisible();
  const badge = await page.getByText(/· 32 kHz/).isVisible();
  logs.push(`[${tag}] slow device: runs at ${state.rate} Hz, rms ${state.rms.toFixed(4)}, 32 kHz shown ${badge}, warning ${warned}`);
  if (state.rate !== 32000) errors.push(`[${tag}] a device too slow for 48 kHz ran at ${state.rate} Hz (want 32000)`);
  if (!badge) errors.push(`[${tag}] the top bar doesn't say the voice runs at 32 kHz`);
  if (!(state.rms > 0.01)) errors.push(`[${tag}] the breath stopped sounding across the fallback (rms ${state.rms})`);
  if (warned !== (slowAt === "any")) errors.push(`[${tag}] the can't-keep-up warning ${warned ? "showed" : "didn't show"}`);
  await page.close();
}

// Sing's Record video: sings the lyrics to the tune again into a clip to save; the face screen leaves out
// its readouts while it records
{
  const page = await browser.newPage({ viewport: { width: 390, height: 844 }, acceptDownloads: true });
  page.on("console", (m) => m.type() === "error" && errors.push(`[video] ${m.text()}`));
  page.on("pageerror", (e) => errors.push(`[video] pageerror: ${e.message}`));
  await page.goto(url, { waitUntil: "networkidle" });
  await page.locator(".lyrics textarea").fill("one two three");
  await page.getByRole("combobox", { name: "Tune" }).selectOption({ label: "Playful" });
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Cancel$/ }).waitFor({ timeout: 10000 });
  await page.waitForTimeout(800);
  await page.screenshot({ path: `${outDir}/video-recording.png` });
  const save = page.getByRole("link", { name: /^Save$/ });
  const saved = await save.waitFor({ timeout: 20000 }).then(() => true, () => false);
  if (!saved) errors.push("[video] Record video never offered a clip to save");
  else {
    const [dl] = await Promise.all([page.waitForEvent("download"), save.click()]);
    const size = (await (await dl.createReadStream()).toArray()).reduce((n, b: Buffer) => n + b.length, 0);
    logs.push(`[video] clip ${dl.suggestedFilename()}: ${size} bytes`);
    if (size < 10000) errors.push(`[video] the clip is nearly empty (${size} bytes)`);
  }
  // the words and the tune come back on reload
  await page.reload({ waitUntil: "networkidle" });
  const words = await page.locator(".lyrics textarea").inputValue();
  const tune = await page.getByRole("combobox", { name: "Tune" }).inputValue();
  if (words !== "one two three" || tune !== "playful") errors.push(`[video] the song didn't come back on reload: "${words}" to ${tune}`);
  await page.close();
}

// two taps on Record video while the audio is still starting make one clip: the first start gives way (it
// used to leave a second recorder running that Cancel couldn't reach)
{
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  page.on("pageerror", (e) => errors.push(`[video-twice] pageerror: ${e.message}`));
  await page.addInitScript(() => {
    const Rec = window.MediaRecorder;
    const w = window as unknown as { __recorders: number };
    w.__recorders = 0;
    window.MediaRecorder = class extends Rec {
      constructor(...a: ConstructorParameters<typeof Rec>) {
        super(...a);
        w.__recorders++;
      }
    };
  });
  await page.goto(url, { waitUntil: "networkidle" });
  await page.locator(".lyrics textarea").fill("one two");
  // both taps land before the first has started the audio (a second Playwright click would wait,
  // and then find Cancel)
  await page.evaluate(() => {
    const b = [...document.querySelectorAll<HTMLButtonElement>(".action-bar button")].find((x) => x.textContent === "Record video")!;
    b.click();
    b.click();
  });
  await page.getByRole("link", { name: /^Save$/ }).waitFor({ timeout: 20000 }).catch(() => errors.push("[video-twice] no clip after two taps"));
  const recorders = await page.evaluate(() => (window as unknown as { __recorders: number }).__recorders);
  logs.push(`[video-twice] two taps on Record video: ${recorders} recorder(s)`);
  if (recorders !== 1) errors.push(`[video-twice] two taps on Record video made ${recorders} recorders (want 1)`);
  await page.close();
}

// Record video pressed while a song is singing: the clip starts once that song has died away (it
// used to open on the stopped song's tail)
{
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  page.on("pageerror", (e) => errors.push(`[video-tail] pageerror: ${e.message}`));
  await page.addInitScript(() => {
    const w = window as unknown as { __startLevel: number | null; __chimeraEngine?: { level(): number } };
    w.__startLevel = null;
    const start = MediaRecorder.prototype.start;
    MediaRecorder.prototype.start = function (this: MediaRecorder, ...a: [number?]) {
      w.__startLevel = w.__chimeraEngine?.level() ?? null;
      return start.apply(this, a);
    };
  });
  await page.goto(url, { waitUntil: "networkidle" });
  await page.locator(".lyrics textarea").fill("one two three four five six seven eight");
  await page.getByRole("button", { name: /^Sing$/ }).click();
  await page.waitForTimeout(2500);
  const singing = await page.evaluate(() => (window as unknown as { __chimeraEngine: { level(): number } }).__chimeraEngine.level());
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Cancel$/ }).waitFor({ timeout: 10000 });
  const atStart = await page.evaluate(() => (window as unknown as { __startLevel: number | null }).__startLevel);
  logs.push(`[video-tail] output rms while singing ${singing.toFixed(4)}, as the clip starts ${atStart?.toFixed(4)}`);
  if (singing < 0.005) errors.push(`[video-tail] the song wasn't sounding when Record video was pressed (rms ${singing})`);
  if (atStart === null || atStart >= 0.003) errors.push(`[video-tail] the clip started on the last song's tail (rms ${atStart})`);
  await page.close();
}

// a recorder that fails partway (an encoder or resource failure): it lets go of the capture and the
// face's measurements come back then, no clip is offered, and nothing throws unhandled (the clip used
// to wait for the song's end, then reject, leaving its capture track running)
{
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => errors.push(`[video-breaks] pageerror: ${e.message}`));
  await page.addInitScript(() => {
    const w = window as unknown as { __unhandled: number; __tracks: MediaStreamTrack[]; __texts: string[] };
    w.__unhandled = 0;
    w.__tracks = [];
    w.__texts = [];
    window.addEventListener("unhandledrejection", () => w.__unhandled++);
    const start = MediaRecorder.prototype.start;
    MediaRecorder.prototype.start = function (this: MediaRecorder, ...a: [number?]) {
      w.__tracks.push(...this.stream.getVideoTracks());
      start.apply(this, a);
      setTimeout(() => {
        this.dispatchEvent(new Event("error"));
        if (this.state !== "inactive") this.stop();
      }, 800);
    };
    const fill = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function (this: CanvasRenderingContext2D, t: string, ...a: [number, number]) {
      if (w.__texts.length < 5000) w.__texts.push(t);
      return fill.call(this, t, ...a);
    };
  });
  await page.goto(url, { waitUntil: "networkidle" });
  await page.locator(".lyrics textarea").fill("one two three four five six seven eight nine ten");
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Cancel$/ }).waitFor({ timeout: 10000 });
  await page.waitForTimeout(1500); // the recorder has failed; the song is still singing
  await page.evaluate(() => ((window as unknown as { __texts: string[] }).__texts = []));
  await page.waitForTimeout(500);
  const mid = await page.evaluate(() => {
    const w = window as unknown as { __tracks: MediaStreamTrack[]; __texts: string[] };
    return { live: w.__tracks.filter((t) => t.readyState === "live").length, readouts: w.__texts.some((t) => /^RING O/.test(t)) };
  });
  await page.getByRole("button", { name: /^Record video$/ }).waitFor({ timeout: 30000 });
  await page.waitForTimeout(500);
  const save = await page.getByRole("link", { name: /^Save$/ }).count();
  const unhandled = await page.evaluate(() => (window as unknown as { __unhandled: number }).__unhandled);
  logs.push(`[video-breaks] recorder failed mid-song: capture tracks live ${mid.live}, readouts back ${mid.readouts}; after the song Save ${save}, unhandled rejections ${unhandled}`);
  if (mid.live) errors.push(`[video-breaks] the capture kept running after the recorder failed (${mid.live} live track(s))`);
  if (!mid.readouts) errors.push("[video-breaks] the face kept hiding its measurements after the recorder failed");
  if (save) errors.push("[video-breaks] a failed recording was offered to save");
  if (!(await page.getByText("The recording failed. Try again.").count())) errors.push("[video-breaks] a recorder that failed mid-song said nothing");
  if (unhandled) errors.push(`[video-breaks] ${unhandled} unhandled rejection(s)`);
  await page.close();
}

// switching 2D/3D while recording: the clip follows the face that's showing (it kept copying the
// replaced canvas, so the video froze at the switch while the sound went on)
{
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => errors.push(`[video-3d] pageerror: ${e.message}`));
  await page.addInitScript(() => {
    const w = window as unknown as { __draws: boolean[] };
    w.__draws = [];
    const draw = CanvasRenderingContext2D.prototype.drawImage as (...a: unknown[]) => void;
    CanvasRenderingContext2D.prototype.drawImage = function (this: CanvasRenderingContext2D, ...a: unknown[]) {
      // the clip's frame is 720x1280: note whether what it copies is still on the page
      if (this.canvas.width === 720 && this.canvas.height === 1280 && a[0] instanceof HTMLCanvasElement) w.__draws.push(a[0].isConnected);
      return draw.apply(this, a);
    } as typeof CanvasRenderingContext2D.prototype.drawImage;
  });
  await page.goto(url, { waitUntil: "networkidle" });
  await page.locator(".lyrics textarea").fill("one two three four five six seven eight nine ten");
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Cancel$/ }).waitFor({ timeout: 10000 });
  await page.waitForTimeout(500);
  await page.getByRole("checkbox", { name: "3D" }).check();
  await page.waitForTimeout(1000);
  await page.evaluate(() => ((window as unknown as { __draws: boolean[] }).__draws = []));
  await page.waitForTimeout(500);
  const draws = await page.evaluate(() => (window as unknown as { __draws: boolean[] }).__draws);
  const detached = draws.filter((c) => !c).length;
  logs.push(`[video-3d] after switching to 3D mid-clip: ${draws.length} frames, ${detached} from a canvas no longer on the page`);
  if (!draws.length) errors.push("[video-3d] the clip drew no frames after switching to 3D");
  if (detached) errors.push(`[video-3d] the clip kept copying the replaced 2D canvas (${detached} of ${draws.length} frames)`);
  await page.getByRole("button", { name: /^Cancel$/ }).click();
  await page.close();
}

// a recorder that fails to start (a type the browser claims but can't record): no clip, the Sing
// button comes back, and the face shows its readouts again (the clean view used to stay on)
{
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on("pageerror", (e) => errors.push(`[video-fails] pageerror: ${e.message}`));
  await page.addInitScript(() => {
    MediaRecorder.prototype.start = () => {
      throw new Error("start refused by the test");
    };
    const w = window as unknown as { __texts: string[] };
    w.__texts = [];
    const fill = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function (this: CanvasRenderingContext2D, t: string, ...a: [number, number]) {
      if (w.__texts.length < 5000) w.__texts.push(t);
      return fill.call(this, t, ...a);
    };
  });
  await page.goto(url, { waitUntil: "networkidle" });
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.waitForTimeout(2500);
  await page.evaluate(() => ((window as unknown as { __texts: string[] }).__texts = []));
  await page.waitForTimeout(500);
  const readouts = await page.evaluate(() => (window as unknown as { __texts: string[] }).__texts.some((t) => /^RING O/.test(t)));
  const sing = await page.getByRole("button", { name: /^(Sing|Stop)$/ }).count();
  if (!(await page.getByText("The recording failed. Try again.").count())) errors.push("[video-fails] a recording that couldn't start said nothing");
  logs.push(`[video-fails] after a recorder that won't start: readouts ${readouts}, Sing button ${sing}`);
  if (!readouts) errors.push("[video-fails] the face kept hiding its readouts after a recording failed to start");
  if (!sing) errors.push("[video-fails] the Sing button didn't come back after a recording failed to start");
  await page.close();
}

const installLiveRecSpy = () => {
  const w = window as unknown as {
    __recorders: MediaRecorder[];
    __texts: string[];
    /** ms the browser takes to finish a file after stop() */
    __slowStop: number;
  };
  w.__recorders = [];
  w.__texts = [];
  w.__slowStop = 0;
  const Rec = window.MediaRecorder;
  window.MediaRecorder = class extends Rec {
    constructor(...a: ConstructorParameters<typeof Rec>) {
      super(...a);
      w.__recorders.push(this);
    }
    override stop() {
      if (w.__slowStop) setTimeout(() => super.stop(), w.__slowStop);
      else super.stop();
    }
  };
  const fill = CanvasRenderingContext2D.prototype.fillText;
  CanvasRenderingContext2D.prototype.fillText = function (this: CanvasRenderingContext2D, t: string, ...a: [number, number]) {
    if (w.__texts.length < 5000) w.__texts.push(t);
    return fill.call(this, t, ...a);
  };
};

const installMidiMock = () => {
  const w = window as unknown as {
    __midiTest: {
      noteOn: (m: number, v?: number) => void;
      noteOff: (m: number) => void;
    };
  };
  const input: { id: string; name: string; state: "connected" | "disconnected"; onmidimessage: ((e: { data: Uint8Array }) => void) | null } = {
    id: "dev-1",
    name: "Test Keys",
    state: "connected",
    onmidimessage: null,
  };
  const inputs = new Map([["dev-1", input]]);
  const access: { inputs: typeof inputs; onstatechange: (() => void) | null } = { inputs, onstatechange: null };
  (navigator as unknown as { requestMIDIAccess: () => Promise<typeof access> }).requestMIDIAccess = async () => access;
  w.__midiTest = {
    noteOn: (m: number, v = 96) => input.onmidimessage?.({ data: new Uint8Array([0x90, m, v]) }),
    noteOff: (m: number) => input.onmidimessage?.({ data: new Uint8Array([0x80, m, 0]) }),
  };
};

// Sing with Live selected on a phone (no MIDI): Live is always in the Tune menu, Sing stays the
// main button until Live is picked, Record video arms silently with a clean face, starts on the
// first on-screen key press, and Stop mid-take exports the clip via Save.
{
  const page = await browser.newPage({ viewport: { width: 390, height: 844 }, acceptDownloads: true });
  page.on("console", (m) => m.type() === "error" && errors.push(`[live-video] ${m.text()}`));
  page.on("pageerror", (e) => errors.push(`[live-video] pageerror: ${e.message}`));
  await page.addInitScript(installLiveRecSpy);
  await page.goto(url, { waitUntil: "networkidle" });
  const tuneSelect = page.getByRole("combobox", { name: "Tune" });
  if ((await tuneSelect.locator("option", { hasText: "Live" }).count()) !== 1) errors.push("[live-video] Live option missing from Tune menu");
  if ((await tuneSelect.inputValue()) === "live") errors.push("[live-video] Live should not be selected by default");
  if ((await page.getByRole("button", { name: /^Sing$/ }).count()) !== 1) errors.push("[live-video] Sing main button missing before picking Live");
  await tuneSelect.selectOption("live");
  if ((await page.getByRole("button", { name: /^Sing$/ }).count()) !== 0) errors.push("[live-video] Sing button still shown in Live mode");
  await page.locator(".lyrics textarea").fill("one two three");
  await page.locator(".lyrics .syl").nth(1).click();
  if ((await page.locator(".lyrics .syl.next").textContent())?.trim() !== "two") errors.push("[live-video] clicking second syllable did not move cursor");
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 });
  if ((await page.locator(".lyrics .syl.next").textContent())?.trim() !== "one") errors.push("[live-video] Record video did not reset lyrics cursor to start");
  await page.getByRole("button", { name: /^Cancel$/ }).waitFor({ timeout: 5000 });
  await page.waitForTimeout(500);
  await page.evaluate(() => ((window as unknown as { __texts: string[] }).__texts = []));
  await page.waitForTimeout(250);
  const armed = await page.evaluate(() => {
    const w = window as unknown as { __recorders: MediaRecorder[]; __texts: string[]; __chimeraEngine: { level(): number } };
    return { recorders: w.__recorders.length, rms: w.__chimeraEngine.level(), readouts: w.__texts.some((t) => /^RING O/.test(t)) };
  });
  if (armed.recorders !== 0) errors.push(`[live-video] made ${armed.recorders} recorders while waiting for a note`);
  if (armed.rms >= 0.003) errors.push(`[live-video] built-in sound played while armed (rms ${armed.rms})`);
  if (armed.readouts) errors.push("[live-video] face readouts stayed visible while armed");

  const pressKey = async (idx: number, holdMs: number) => {
    const key = page.locator(".keys .key.white").nth(idx);
    await key.scrollIntoViewIfNeeded();
    const box = (await key.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height * 0.75);
    await page.mouse.down();
    await page.waitForTimeout(holdMs);
    await page.mouse.up();
  };

  const firstKey = page.locator(".keys .key.white").nth(2);
  await firstKey.scrollIntoViewIfNeeded();
  const firstBox = (await firstKey.boundingBox())!;
  await page.mouse.move(firstBox.x + firstBox.width / 2, firstBox.y + firstBox.height * 0.75);
  await page.mouse.down();
  await page.getByRole("button", { name: /^Stop$/ }).waitFor({ timeout: 5000 });
  await page.waitForTimeout(450);
  await page.evaluate(() => ((window as unknown as { __texts: string[] }).__texts = []));
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${outDir}/live-video-recording.png` });
  const recState = await page.evaluate(() => {
    const w = window as unknown as { __recorders: MediaRecorder[]; __texts: string[]; __chimeraEngine: { level(): number } };
    return { recorders: w.__recorders.length, state: w.__recorders[0]?.state ?? null, rms: w.__chimeraEngine.level(), readouts: w.__texts.some((t) => /^RING O/.test(t)) };
  });
  await page.mouse.up();
  if (recState.recorders !== 1 || recState.state !== "recording") errors.push(`[live-video] bad recorder state on first note: ${JSON.stringify(recState)}`);
  if (recState.rms <= 0.005) errors.push(`[live-video] on-screen key made no sound while recording (rms ${recState.rms})`);
  if (recState.readouts) errors.push("[live-video] face readouts stayed visible while recording");

  await pressKey(4, 450);
  await page.getByRole("button", { name: /^Stop$/ }).click();
  const save = page.getByRole("link", { name: /^Save$/ });
  const saved = await save.waitFor({ timeout: 15000 }).then(() => true, () => false);
  if (!saved) errors.push("[live-video] Stop never offered a clip to save");
  else {
    const [dl] = await Promise.all([page.waitForEvent("download"), save.click()]);
    const size = (await (await dl.createReadStream()).toArray()).reduce((n, b: Buffer) => n + b.length, 0);
    logs.push(`[live-video] clip ${dl.suggestedFilename()}: ${size} bytes`);
    if (!/^chimera-live\.(mp4|webm)$/.test(dl.suggestedFilename())) errors.push(`[live-video] unexpected filename ${dl.suggestedFilename()}`);
    if (size < 10000) errors.push(`[live-video] clip nearly empty (${size} bytes)`);
  }
  await page.evaluate(() => ((window as unknown as { __texts: string[] }).__texts = []));
  await page.waitForTimeout(350);
  const readoutsBack = await page.evaluate(() => (window as unknown as { __texts: string[] }).__texts.some((t) => /^RING O/.test(t)));
  if (!readoutsBack) errors.push("[live-video] face readouts never came back after Stop");
  await page.close();
}

// Live video edge cases (with MIDI connected): connecting MIDI does not auto-switch away from Sing,
// Cancel while waiting, simultaneous chord starts one recorder + Stop mid-take, and Cancel while recording.
{
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, acceptDownloads: true });
  page.on("console", (m) => m.type() === "error" && errors.push(`[live-video-edge] ${m.text()}`));
  page.on("pageerror", (e) => errors.push(`[live-video-edge] pageerror: ${e.message}`));
  await page.addInitScript(installLiveRecSpy);
  await page.addInitScript(installMidiMock);
  await page.goto(url, { waitUntil: "networkidle" });
  await page.getByRole("button", { name: /^MIDI$/ }).click();
  await page.getByRole("button", { name: /^MIDI: Test Keys$/ }).waitFor({ timeout: 5000 });
  // connecting starts the audio, and the button reads Starting… until it runs
  await page.getByRole("button", { name: /^Sing$/ }).waitFor({ timeout: 10000 }).catch(() => {});
  const tuneSelect = page.getByRole("combobox", { name: "Tune" });
  if ((await tuneSelect.inputValue()) === "live") errors.push("[live-video-edge] connecting MIDI auto-switched to Live");
  if ((await page.getByRole("button", { name: /^Sing$/ }).count()) !== 1) errors.push("[live-video-edge] Sing button disappeared when MIDI connected");
  await tuneSelect.selectOption("live");

  const savedFile = () => page.getByRole("link", { name: /^Save$/ }).getAttribute("href", { timeout: 15000 }).catch(() => null);
  const note = (on: boolean, m: number) =>
    page.evaluate(([on, m]) => {
      const t = (window as unknown as { __midiTest: { noteOn(m: number): void; noteOff(m: number): void } }).__midiTest;
      if (on) t.noteOn(m as number);
      else t.noteOff(m as number);
    }, [on, m] as const);
  const arm = async () => {
    await page.getByRole("button", { name: /^Record video$/ }).click();
    return page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 }).then(() => true, () => false);
  };
  /** a take of one short note, still recording */
  const takeOne = async () => {
    await arm();
    await note(true, 62);
    await page.getByRole("button", { name: /^Stop$/ }).waitFor({ timeout: 5000 });
    await page.waitForTimeout(400);
    await note(false, 62);
  };

  // 1. Cancel while waiting; the keys stay where they were as the player reaches for them
  const keysTop = () => page.locator(".keys").evaluate((e) => Math.round(e.getBoundingClientRect().top));
  const before = await keysTop();
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 });
  if ((await keysTop()) !== before) errors.push(`[live-video-edge] the keys moved ${(await keysTop()) - before}px when Record video was pressed`);
  await page.getByRole("button", { name: /^Cancel$/ }).click();
  await page.getByRole("button", { name: /^Record video$/ }).waitFor({ timeout: 5000 });
  await page.evaluate(() => ((window as unknown as { __texts: string[] }).__texts = []));
  await page.waitForTimeout(350);
  const afterCancelArm = await page.evaluate(() => {
    const w = window as unknown as { __recorders: MediaRecorder[]; __texts: string[] };
    return { recorders: w.__recorders.length, readouts: w.__texts.some((t) => /^RING O/.test(t)) };
  });
  if (afterCancelArm.recorders !== 0) errors.push(`[live-video-edge] cancelling while waiting left ${afterCancelArm.recorders} recorders`);
  if (!afterCancelArm.readouts) errors.push("[live-video-edge] readouts did not return after cancelling while waiting");
  if ((await page.getByRole("link", { name: /^Save$/ }).count()) !== 0) errors.push("[live-video-edge] Save appeared after cancelling while waiting");

  // 2. Simultaneous chord starts one recorder, and Stop mid-take saves a clip
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 });
  await page.evaluate(() => {
    const t = (window as unknown as { __midiTest: { noteOn(m: number, v?: number): void } }).__midiTest;
    t.noteOn(60, 96);
    t.noteOn(64, 96);
  });
  await page.getByRole("button", { name: /^Stop$/ }).waitFor({ timeout: 5000 });
  await page.waitForTimeout(450);
  const chordRecs = await page.evaluate(() => (window as unknown as { __recorders: MediaRecorder[] }).__recorders.length);
  const sound = await page.evaluate(() => (window as unknown as { __recorders: MediaRecorder[] }).__recorders[0].stream.getAudioTracks().map((t) => t.readyState));
  if (sound.join() !== "live") errors.push(`[live-video-edge] the clip's audio tracks: ${sound.join() || "none"}`);
  if (chordRecs !== 1) errors.push(`[live-video-edge] chord started ${chordRecs} recorders (want 1)`);
  // Stop mid-take while notes are still held
  await page.getByRole("button", { name: /^Stop$/ }).click();
  await page.evaluate(() => {
    const t = (window as unknown as { __midiTest: { noteOff(m: number): void } }).__midiTest;
    t.noteOff(60);
    t.noteOff(64);
  });
  const chordSave = page.getByRole("link", { name: /^Save$/ });
  const chordSaved = await chordSave.waitFor({ timeout: 15000 }).then(() => true, () => false);
  if (!chordSaved) errors.push("[live-video-edge] stopping mid-take offered no clip");
  else {
    const [dl] = await Promise.all([page.waitForEvent("download"), chordSave.click()]);
    const size = (await (await dl.createReadStream()).toArray()).reduce((n, b: Buffer) => n + b.length, 0);
    logs.push(`[live-video-edge] chord + stop mid-take: ${size} bytes`);
    if (size < 10000) errors.push(`[live-video-edge] mid-take clip nearly empty (${size} bytes)`);
  }

  // 3. Cancel while recording drops capture tracks, gives back the clip before it, restores readouts;
  // and the keys stay put through a second take
  const chordFile = await savedFile();
  const withClip = await keysTop();
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 });
  if ((await keysTop()) !== withClip) errors.push(`[live-video-edge] the keys moved ${(await keysTop()) - withClip}px on a second take`);
  if (await page.getByRole("link", { name: /^Save$/ }).count()) errors.push("[live-video-edge] the clip before could be saved as if it were this take's");
  await page.evaluate(() => (window as unknown as { __midiTest: { noteOn(m: number, v?: number): void } }).__midiTest.noteOn(62, 96));
  await page.getByRole("button", { name: /^Stop$/ }).waitFor({ timeout: 5000 });
  if ((await keysTop()) !== withClip) errors.push("[live-video-edge] the keys moved as a second take began");
  await page.waitForTimeout(300);
  await page.evaluate(() => (window as unknown as { __midiTest: { noteOff(m: number): void } }).__midiTest.noteOff(62));
  await page.getByRole("button", { name: /^Cancel$/ }).click();
  await page.getByRole("button", { name: /^Record video$/ }).waitFor({ timeout: 5000 });
  await page.evaluate(() => ((window as unknown as { __texts: string[] }).__texts = []));
  await page.waitForTimeout(350);
  const afterCancelRec = await page.evaluate(() => {
    const w = window as unknown as { __recorders: MediaRecorder[]; __texts: string[] };
    const tracks = w.__recorders[1]?.stream.getVideoTracks() ?? [];
    return { live: tracks.filter((t) => t.readyState === "live").length, readouts: w.__texts.some((t) => /^RING O/.test(t)) };
  });
  if (afterCancelRec.live !== 0) errors.push(`[live-video-edge] ${afterCancelRec.live} live capture track(s) after Cancel`);
  if (!afterCancelRec.readouts) errors.push("[live-video-edge] readouts did not return after Cancel while recording");
  if (!chordFile || (await savedFile()) !== chordFile) errors.push("[live-video-edge] cancelling a take lost the clip before it");

  // 4. A note played while it's getting ready, and held, sounds and is let go: the clip doesn't start on
  // it, and "Play a note…" comes only once it's silent
  const before4 = await page.evaluate(() => (window as unknown as { __recorders: MediaRecorder[] }).__recorders.length);
  await page.evaluate(() => {
    [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Record video")!.click();
    (window as unknown as { __midiTest: { noteOn(m: number, v?: number): void } }).__midiTest.noteOn(60, 96);
  });
  await page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 }).catch(() => errors.push("[live-video-edge] never ready after a note held too early"));
  const early = await page.evaluate(() => {
    const w = window as unknown as { __recorders: MediaRecorder[]; __chimeraEngine: { level(): number } };
    return { recorders: w.__recorders.length, rms: w.__chimeraEngine.level() };
  });
  if (early.recorders !== before4) errors.push("[live-video-edge] a note played while getting ready started the clip");
  if (early.rms >= 0.003) errors.push(`[live-video-edge] asked for a note over one still sounding (rms ${early.rms})`);
  await note(false, 60);

  // and one that comes at any moment of it, the last included (the audio has run since the first take,
  // so it is ready about 200 ms after the press)
  await page.getByRole("button", { name: /^Cancel$/ }).click();
  for (const ms of [60, 120, 160, 190, 220]) {
    await page.evaluate((ms) => {
      [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Record video")!.click();
      setTimeout(() => {
        if ([...document.querySelectorAll("button")].some((b) => b.textContent?.trim() === "Starting…")) (window as unknown as { __midiTest: { noteOn(m: number): void } }).__midiTest.noteOn(60);
      }, ms);
    }, ms);
    await page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 });
    await page.waitForTimeout(150);
    const rms = await page.evaluate(() => (window as unknown as { __chimeraEngine: { level(): number } }).__chimeraEngine.level());
    if (rms >= 0.003) errors.push(`[live-video-edge] a note ${ms} ms after the press still sounds at "Play a note…" (rms ${rms})`);
    await note(false, 60);
    await page.getByRole("button", { name: /^Cancel$/ }).click();
  }
  await arm();

  // 5. A recorder that stops by itself says so under the button, and the next try clears it
  await page.evaluate(() => (window as unknown as { __midiTest: { noteOn(m: number, v?: number): void } }).__midiTest.noteOn(64, 96));
  await page.getByRole("button", { name: /^Stop$/ }).waitFor({ timeout: 5000 });
  await page.waitForTimeout(300);
  await page.evaluate(() => {
    const w = window as unknown as { __recorders: MediaRecorder[]; __midiTest: { noteOff(m: number): void } };
    w.__recorders.at(-1)!.stop();
    w.__midiTest.noteOff(64);
  });
  const lost = page.getByText("The recording failed.");
  if (!(await lost.waitFor({ timeout: 5000 }).then(() => true, () => false))) errors.push("[live-video-edge] a recorder that failed said nothing");
  if ((await savedFile()) !== chordFile) errors.push("[live-video-edge] a failed take replaced the clip before it");
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 });
  if ((await lost.count()) !== 0) errors.push("[live-video-edge] the failure message stayed while recording again");
  await page.getByRole("button", { name: /^Cancel$/ }).click();

  // and one that stopped just before the player's Stop, its event still on the way
  await takeOne();
  await page.evaluate(() => {
    const r = (window as unknown as { __recorders: MediaRecorder[] }).__recorders.at(-1)!;
    const told = r.onstop!;
    r.onstop = (e) => void setTimeout(() => told.call(r, e), 600);
    r.stop();
    [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Stop")!.click();
  });
  if (!(await lost.waitFor({ timeout: 5000 }).then(() => true, () => false))) errors.push("[live-video-edge] Stop after the recorder had stopped by itself passed its clip off as whole");
  if ((await savedFile()) !== chordFile) errors.push("[live-video-edge] a cut-off clip replaced the one before it");

  // 6. A browser slow to hand the file over: Stop, pressed again and again with Space, loses nothing
  await page.evaluate(() => ((window as unknown as { __slowStop: number }).__slowStop = 1200));
  await takeOne();
  const made = await page.evaluate(() => (window as unknown as { __recorders: MediaRecorder[] }).__recorders.length);
  await page.evaluate(() => {
    const stop = [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Stop")!;
    stop.click();
    stop.click();
    (document.activeElement as HTMLElement | null)?.blur();
    document.body.dispatchEvent(new KeyboardEvent("keydown", { code: "Space", bubbles: true }));
  });
  if (!(await page.getByRole("button", { name: /^Finishing…$/ }).waitFor({ timeout: 1000 }).then(() => true, () => false))) errors.push("[live-video-edge] nothing says the clip is being finished");
  const slowFile = await savedFile();
  if (!slowFile || slowFile === chordFile) errors.push("[live-video-edge] a second press while the clip was being finished lost it");
  if ((await page.evaluate(() => (window as unknown as { __recorders: MediaRecorder[] }).__recorders.length)) !== made) errors.push("[live-video-edge] a second press of Stop began another clip");
  // and on another tab meanwhile
  await takeOne();
  await page.getByRole("button", { name: /^Stop$/ }).click();
  await page.getByRole("radio", { name: "Speak" }).click();
  await page.waitForTimeout(1600);
  await page.getByRole("radio", { name: "Sing" }).click();
  const awayFile = await savedFile();
  if (!awayFile || awayFile === slowFile) errors.push("[live-video-edge] leaving Sing while the clip was being finished lost it");
  await page.evaluate(() => ((window as unknown as { __slowStop: number }).__slowStop = 0));

  // 7. Another language, or other words, mid-take: the player's take goes on
  await takeOne();
  await page.getByRole("button", { name: "Turkish" }).click();
  await page.waitForTimeout(200);
  await page.getByRole("button", { name: /^Stop$/ }).click({ timeout: 3000 }).catch(() => errors.push("[live-video-edge] choosing a language ended the take"));
  await page.waitForFunction((old) => { const a = document.querySelector<HTMLAnchorElement>("a.chip"); return a && a.href !== old; }, awayFile, { timeout: 15000 }).catch(() => errors.push("[live-video-edge] no clip after choosing a language mid-take"));
  const langFile = await savedFile();

  // 8. The audio held by the system (a phone call) is resumed by the press; if it can't be, that's said
  // and no silent clip is made
  await page.evaluate(() => (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine.ctx.suspend());
  if (!(await arm())) errors.push("[live-video-edge] Record video didn't resume audio the system had held");
  if (!(await page.evaluate(() => (window as unknown as { __chimeraEngine: { running: boolean } }).__chimeraEngine.running))) errors.push("[live-video-edge] asked for a note with the audio held: a clip without sound");
  await page.getByRole("button", { name: /^Cancel$/ }).click();
  await page.evaluate(async () => {
    const { ctx } = (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine;
    await ctx.suspend();
    ctx.resume = () => new Promise(() => {});
  });
  await page.getByRole("button", { name: /^Record video$/ }).click();
  if (!(await lost.waitFor({ timeout: 15000 }).then(() => true, () => false))) errors.push("[live-video-edge] audio that wouldn't resume said nothing");
  await page.evaluate(() => {
    const { ctx } = (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine;
    delete (ctx as Partial<AudioContext>).resume;
    return ctx.resume();
  });

  // held in the middle of a note, the level stays where it was: that isn't a sound to wait for
  await note(true, 60);
  await page.waitForTimeout(400);
  await page.evaluate(async () => {
    const { ctx } = (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine;
    await ctx.suspend();
    ctx.resume = () => new Promise(() => {});
  });
  await note(false, 60);
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.waitForTimeout(100);
  if (!(await lost.waitFor({ timeout: 4000 }).then(() => true, () => false))) errors.push("[live-video-edge] audio held mid-note: still waiting after 4 s");
  const resume = () =>
    page.evaluate(() => {
      const { ctx } = (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine;
      delete (ctx as Partial<AudioContext>).resume;
      return ctx.resume();
    });
  await resume();

  // held during a take: it ends there, keeps what has sound, and says so; one with next to none is lost
  await arm();
  await note(true, 62);
  await page.waitForTimeout(1600);
  await page.evaluate(() => (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine.ctx.suspend());
  if (!(await page.getByText("The sound was interrupted, so the video ends there.").waitFor({ timeout: 5000 }).then(() => true, () => false))) errors.push("[live-video-edge] a take cut off by the system said nothing");
  const cutFile = await savedFile();
  if (!cutFile || cutFile === langFile) errors.push("[live-video-edge] a take cut off by the system wasn't kept");
  else {
    const s = await page.evaluate(async (u) => (await new OfflineAudioContext(1, 1, 48000).decodeAudioData(await (await fetch(u)).arrayBuffer())).duration, cutFile).catch(() => 0);
    logs.push(`[live-video-edge] a take cut off after 1.6 s: ${s.toFixed(2)} s of sound`);
    if (s < 1) errors.push(`[live-video-edge] the clip cut off after 1.6 s has ${s} s of sound`);
  }
  await note(false, 62);
  await resume();
  await arm();
  await note(true, 62);
  await page.evaluate(() => (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine.ctx.suspend());
  if (!(await lost.waitFor({ timeout: 5000 }).then(() => true, () => false))) errors.push("[live-video-edge] a take cut off at once said nothing");
  if ((await savedFile()) !== cutFile) errors.push("[live-video-edge] a take with no sound replaced the one before it");
  await note(false, 62);
  await resume();
  // the player's Stop can come before the browser says the audio went
  await arm();
  await note(true, 62);
  await page.waitForTimeout(250);
  // (news of the audio that finds it running, such as its coming back, ends nothing)
  await page.evaluate(() => (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine.ctx.dispatchEvent(new Event("statechange")));
  await page.waitForTimeout(100);
  if (!(await page.getByRole("button", { name: /^Stop$/ }).count())) errors.push("[live-video-edge] audio news while it runs ended the take");
  await page.evaluate(async () => {
    await (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine.ctx.suspend();
    [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Stop")?.click();
  });
  if (!(await lost.waitFor({ timeout: 5000 }).then(() => true, () => false))) errors.push("[live-video-edge] Stop on a take already cut off said nothing");
  if ((await savedFile()) !== cutFile) errors.push("[live-video-edge] Stop on a take already cut off replaced the one before it");
  await note(false, 62);
  await resume();
  // and it can go while Live is getting ready, a note sounding
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.waitForTimeout(40);
  await note(true, 62);
  await page.waitForTimeout(60);
  await page.evaluate(() => (window as unknown as { __chimeraEngine: { ctx: AudioContext } }).__chimeraEngine.ctx.suspend());
  if (!(await lost.waitFor({ timeout: 2500 }).then(() => true, () => false))) errors.push("[live-video-edge] audio taken while getting ready: still waiting after 2.5 s");
  await note(false, 62);
  await resume();

  // the clip doesn't open on the syllable sung before it, still flying off
  await page.locator(".lyrics textarea").fill("apple banana");
  await note(true, 62);
  await page.waitForTimeout(300);
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Play a note…$/ }).waitFor({ timeout: 10000 });
  const drawn = await page.evaluate(async () => {
    const w = window as unknown as { __opening: string[]; __midiTest: { noteOn(m: number): void } };
    w.__opening = [];
    const fill = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function (this: CanvasRenderingContext2D, t: string, ...a: [number, number]) {
      if (this.canvas.closest(".screen.left")) w.__opening.push(t);
      return fill.call(this, t, ...a);
    };
    (document.querySelectorAll(".lyrics .syl")[2] as HTMLElement).click();
    w.__midiTest.noteOn(64);
    await new Promise((r) => setTimeout(r, 150));
    CanvasRenderingContext2D.prototype.fillText = fill;
    return [...new Set(w.__opening)];
  });
  logs.push(`[live-video-edge] words over the face as a take opens: ${drawn.join(" ")}`);
  if (!drawn.length || drawn.some((t) => /^A/.test(t))) errors.push(`[live-video-edge] the face as a take opens says ${JSON.stringify(drawn)}`);
  await note(false, 64);
  await note(false, 62);
  await page.getByRole("button", { name: /^Cancel$/ }).click();

  // 9. The audio rebuilt for a slow device: a take ends with what it has
  await arm();
  await note(true, 62);
  await page.waitForTimeout(1300);
  await note(false, 62);
  await page.evaluate(() => (window as unknown as { __chimeraEngine: { rebuildLighter(): Promise<void> } }).__chimeraEngine.rebuildLighter());
  await page.waitForFunction((old) => { const a = document.querySelector<HTMLAnchorElement>("a.chip"); return a && a.href !== old; }, cutFile, { timeout: 15000 }).catch(() => errors.push("[live-video-edge] a take was lost when the audio was rebuilt"));
  // and a tune cut short by it says so
  await tuneSelect.selectOption("joyful");
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.getByRole("button", { name: /^Cancel$/ }).waitFor({ timeout: 10000 });
  await page.evaluate(() => (window as unknown as { __chimeraEngine: { rebuildLighter(): Promise<void> } }).__chimeraEngine.rebuildLighter());
  if (!(await lost.waitFor({ timeout: 5000 }).then(() => true, () => false))) errors.push("[live-video-edge] a tune's clip was lost to a rebuild without a word");
  if (await page.getByRole("button", { name: /^Stop$/ }).count()) errors.push("[live-video-edge] the button says Stop for a song the rebuild has ended");
  // while it's still getting ready too
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.evaluate(() => (window as unknown as { __chimeraEngine: { rebuildLighter(): Promise<void> } }).__chimeraEngine.rebuildLighter());
  await page.waitForTimeout(1500);
  if (!(await lost.count()) && !(await page.getByRole("button", { name: /^Cancel$/ }).count())) errors.push("[live-video-edge] a tune about to be recorded was dropped by a rebuild without a word");
  if (await page.getByRole("button", { name: /^Cancel$/ }).count()) await page.getByRole("button", { name: /^Cancel$/ }).click();
  await tuneSelect.selectOption("live");
  if (await lost.count()) errors.push("[live-video-edge] the failure message stayed after choosing another tune");

  // a tune stopped while its words' dictionary is still downloading: the bar comes back at once
  await page.route(/\.(gz|bin|txt|json)(\?|$)/, async (route) => {
    await new Promise((r) => setTimeout(r, 6000));
    await route.continue().catch(() => {});
  });
  await tuneSelect.selectOption({ label: "送别" });
  await page.getByRole("button", { name: /^Record video$/ }).click();
  await page.waitForTimeout(700);
  const waiting = await page.getByRole("button", { name: /^Stop$/ }).count();
  await page.getByRole("button", { name: "Finnish" }).click();
  await page.waitForTimeout(300);
  logs.push(`[live-video-edge] a slow dictionary: waiting ${waiting}`);
  if (!waiting) errors.push("[live-video-edge] the slow dictionary case didn't wait for one");
  if (!(await page.getByRole("button", { name: /^Sing$/ }).count())) errors.push("[live-video-edge] the button still says Stop for a tune cancelled while its dictionary loads");
  await page.unroute(/\.(gz|bin|txt|json)(\?|$)/);
  await tuneSelect.selectOption("live");

  // 10. Another tab mid-take: the capture ends, and the take is there on the way back
  const beforeLeaving = await savedFile();
  await takeOne();
  await page.getByRole("radio", { name: "Speak" }).click();
  await page.waitForTimeout(300);
  const left = await page.evaluate(() => (window as unknown as { __recorders: MediaRecorder[] }).__recorders.at(-1)!.stream.getVideoTracks().filter((t) => t.readyState === "live").length);
  if (left) errors.push(`[live-video-edge] ${left} capture track(s) still running on another tab`);

  // 11. Own words, then a song with its own, then Live: the next visit opens on the player's words and a
  // tune that sings them
  await page.getByRole("radio", { name: "Sing" }).click();
  if ((await savedFile()) === beforeLeaving) errors.push("[live-video-edge] leaving Sing mid-take lost the take");
  await tuneSelect.selectOption("joyful");
  await page.locator(".lyrics textarea").fill("words of mine");
  await tuneSelect.selectOption({ label: "Daisy Bell" });
  await page.reload({ waitUntil: "networkidle" });
  await tuneSelect.selectOption("live");
  await page.reload({ waitUntil: "networkidle" });
  const again = { words: await page.locator(".lyrics textarea").inputValue(), tune: await tuneSelect.inputValue() };
  if (again.words !== "words of mine" || again.tune !== "joyful") errors.push(`[live-video-edge] reopened on ${JSON.stringify(again)}`);
  logs.push("[live-video-edge] ran to its end");
  await page.close();
}

// The listening link overrides the language only on first open. It used to
// force English every time the user returned from Sing, even after picking TR.
{
  const page = await browser.newPage();
  await page.addInitScript(() => {
    localStorage.setItem("chimera-sing", JSON.stringify({ lang: "fi", lyrics: "Tässä on minun lauluni." }));
  });
  const link = new URL(url);
  link.searchParams.set("voice", "california");
  await page.goto(link.href, { waitUntil: "networkidle" });
  const box = page.getByLabel("Text to speak");
  const radio = (name: string) => page.getByRole("radio", { name, exact: true });
  const voice = page.getByRole("combobox", { name: "Voice", exact: true });
  const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("chimera-sing")!));
  if (saved.lang !== "fi" || saved.lyrics !== "Tässä on minun lauluni.") errors.push("[speech] listening changed the saved song");
  if (await box.getAttribute("lang") !== "en" || await voice.inputValue() !== "california")
    errors.push("[speech] the listening link missed California English");
  // leaving Speak ends the link's English, with no language picked
  await radio("Sing").click();
  await radio("Speak").click();
  if (await box.getAttribute("lang") !== "fi" || await voice.inputValue() !== "default")
    errors.push("[speech] the listening link kept English after leaving Speak");
  await page.goto(link.href, { waitUntil: "networkidle" });
  await box.fill("My bag is in the van.");
  const speak = page.getByRole("button", { name: "Speak", exact: true });
  for (const dialect of ["california", "default"]) {
    await voice.selectOption(dialect);
    await speak.click();
    await page.getByRole("button", { name: "Stop", exact: true }).first().waitFor();
    const ipa = await page.locator(".transcription").textContent();
    if (!ipa || (ipa.includes("æ̠") && ipa.includes("æ̝")) !== (dialect === "california"))
      errors.push(`[speech] ${dialect} read bag and van as ${ipa}`);
    await speak.waitFor();
  }
  // an accent on the voice chosen, which Sing keeps
  const shown = () => voice.locator("option:checked").textContent();
  const offered = () => voice.locator("option[value=california]").evaluate((o: HTMLOptionElement) => !o.disabled);
  await voice.selectOption("female1");
  await voice.selectOption("california");
  if (await shown() !== "California · Female 1") errors.push(`[speech] California on Female 1 reads ${await shown()}`);
  // text with Mandarin in it has another reader
  await box.fill("Say 你好 to them.");
  if (await voice.inputValue() !== "female1" || await offered()) errors.push("[speech] the Voice menu says California for Mandarin text");
  await box.fill("My bag is in the van.");
  if (await voice.inputValue() !== "california") errors.push("[speech] plain English text lost California");
  await radio("Sing").click();
  if (await voice.inputValue() !== "female1") errors.push("[speech] picking California changed Sing's voice");
  await radio("Speak").click();
  await page.goto(link.href, { waitUntil: "networkidle" });
  await page.locator(".right-speak").getByRole("button", { name: "Turkish" }).click();
  if (await voice.inputValue() !== "default" || await offered()) errors.push("[speech] the Voice menu offers California for Turkish");
  await radio("Sing").click();
  await radio("Speak").click();
  if (await box.getAttribute("lang") !== "tr" || await offered())
    errors.push("[speech] returning to Speak overrode Turkish");
  await page.close();
}

/**
 * Play before any audio (upstream issue 89): grabbing the tongue starts the audio and breathes, and
 * the engine keeps the tongue in the mouth. Since 704ed2c took away the start overlay over the face,
 * a drag before the audio existed moved only the drawing, up through the skull, in silence.
 */
async function grabTongueFirst(page: Page, tag: string) {
  const box = (await page.locator(".anatomy canvas").boundingBox())!;
  const anatomy = page.locator(".anatomy");
  // the tongue handle, found by hovering a grid finer than its 22 px hit radius
  const findTongue = async () => {
    for (let y = box.y + 6; y < box.y + box.height; y += 16)
      for (let x = box.x + 6; x < box.x + box.width; x += 16) {
        await page.mouse.move(x, y);
        if ((await anatomy.getAttribute("data-hover")) === "tongue") return { x, y };
      }
    return null;
  };
  const from = await findTongue();
  if (!from) return void errors.push(`[${tag}] found no tongue handle on the face`);
  const to = { x: from.x, y: box.y + 4 }; // above the skull
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  // heard with the tongue where it was: pressed to the palate it closes the mouth, and is silent
  await page
    .waitForFunction(() => {
      // @ts-expect-error debug handle
      const e = window.__chimeraEngine;
      return e?.ctx?.state === "running" && (e?.latest?.t?.outRms ?? 0) > 0.01;
    }, null, { timeout: 10000 })
    .catch(() => {});
  const sound = await page.evaluate(() => {
    // @ts-expect-error debug handle
    const e = window.__chimeraEngine;
    return { ctx: e?.ctx?.state ?? null, rms: e?.latest?.t?.outRms ?? -1 };
  });
  await page.mouse.move(to.x, to.y, { steps: 15 });
  await page.waitForTimeout(600);
  await page.mouse.up();
  const at = await findTongue();
  logs.push(`[${tag}] tongue grabbed first: audio ${sound.ctx}, rms ${sound.rms.toFixed(4)}; handle ${JSON.stringify(from)} dragged to ${JSON.stringify(to)}, rests at ${JSON.stringify(at)}`);
  if (sound.ctx !== "running" || !(sound.rms > 0.01)) errors.push(`[${tag}] grabbing the tongue before any audio made no sound (audio ${sound.ctx}, rms ${sound.rms})`);
  // the palate is a couple of centimetres above the tongue: a third of the way to the top is out of the mouth
  if (!at || at.y < to.y + (from.y - to.y) * 0.67) errors.push(`[${tag}] the tongue left the mouth: dragged from ${JSON.stringify(from)} to ${JSON.stringify(to)}, rests at ${JSON.stringify(at)}`);
}

// a deploy deletes the old build's files: on a page open across one, 3D blanked the whole page, and
// the first sound could find no worklet. Through a server of its own, whose files go away.
{
  let gone = (_path: string): boolean => false;
  const site = Bun.serve({
    port: 0,
    hostname: "127.0.0.1",
    async fetch(req) {
      const { pathname, search } = new URL(req.url);
      if (gone(pathname)) return new Response("not found", { status: 404 });
      const res = await fetch(new URL(pathname + search, url));
      const headers = new Headers({ "Content-Type": res.headers.get("Content-Type") ?? "" });
      // nothing from the browser's cache: WebKit doesn't look there for a worklet, Chromium would
      headers.set("Cache-Control", "no-store");
      return new Response(res.body, { status: res.status, headers });
    },
  });
  const open = async (tag: string) => {
    const page = await (await browser.newContext({ viewport: { width: 390, height: 844 } })).newPage();
    page.on("pageerror", (e) => errors.push(`[${tag}] pageerror: ${e.message}`));
    const fetched = (name: string) => page.waitForEvent("requestfinished", { predicate: (r) => r.url().includes(name), timeout: 15000 }).then(() => true, () => false);
    const late = Promise.all([fetched("/processor-"), fetched("/AnatomyView3D-")]);
    await page.goto(`http://127.0.0.1:${site.port}/`, { waitUntil: "load" });
    await page.getByRole("radio", { name: "Play" }).click();
    return { page, late };
  };
  const appears = (l: Locator) => l.first().waitFor({ timeout: 8000 }).then(() => true, () => false);
  // a click, not check(): on a page that went blank there is no box left to look at
  const threeD = (page: Page) => page.getByRole("checkbox", { name: "3D" }).click({ timeout: 5000 });
  const breathe = async (page: Page) => {
    await page.getByRole("button", { name: /^Breathe$/ }).click({ timeout: 5000 });
    return page
      .waitForFunction(() => {
        const e = (window as unknown as { __chimeraEngine: { running: boolean; latest: { t?: { outRms: number } } | null } }).__chimeraEngine;
        return e.running && (e.latest?.t?.outRms ?? 0) > 0.01;
      }, null, { timeout: 8000 })
      .then(() => true, () => false);
  };
  try {
    // the deploy comes once the late files are in: both still work
    const { page, late } = await open("deploy");
    if ((await late).includes(false)) errors.push("[deploy] the late files weren't fetched after the page opened");
    gone = (path) => path.startsWith("/assets/");
    const sound = await breathe(page);
    if (!sound) errors.push("[deploy] no sound on a page open across a deploy");
    await threeD(page);
    const head = await appears(page.locator(".anatomy.three canvas"));
    if (!head) errors.push("[deploy] no 3D head on a page open across a deploy");
    logs.push(`[deploy] page open across a deploy: 3D head ${head}, sound ${sound}`);
    await page.context().close();
  } catch (e) {
    errors.push(`[deploy] ${e}`);
  }
  try {
    // the 3D file can't be had at all: its screen says so, the page and its sound stay, and
    // turning 3D off brings the head back
    gone = (path) => path.includes("AnatomyView3D");
    const { page } = await open("no-3d");
    await threeD(page);
    const said = await appears(page.getByRole("alert").getByText("Untick 3D"));
    if (!said) errors.push("[no-3d] nothing says the 3D view could not load");
    await page.screenshot({ path: `${outDir}/no-3d.png` });
    if (!(await breathe(page))) errors.push("[no-3d] no sound beside a 3D view that could not load");
    await threeD(page);
    if (!(await appears(page.locator(".anatomy canvas")))) errors.push("[no-3d] turning 3D off didn't bring the head back");
    logs.push(`[no-3d] a 3D view that can't load says so: ${said}`);
    await page.context().close();
  } catch (e) {
    errors.push(`[no-3d] ${e}`);
  }
  site.stop(true);
}

await run({ width: 1440, height: 980 }, "desktop");
await run({ width: 390, height: 844 }, "mobile");
await browser.close();
console.log("console errors:", errors.length ? "\n" + errors.join("\n") : "none");
console.log(logs.filter((l) => /load|rate|slow|warn|transcription|example|creature|held|back to|beatbox|silence|sing|octave|retry|tongue|song|video|arrow|deploy/i.test(l)).slice(0, 60).join("\n"));
// a run that collected errors fails, so CI and agents can't read it as a pass
if (errors.length) process.exit(1);
