// Step 1 of updating the Mayhem augments. This runs inside a browser tab that is on
// https://op.gg/lol/modes/aram-mayhem/brand/augments, not in Node. It reads that page for every champion,
// one after the other with a second in between, and stops at the first refusal.
// The badges beside the cards are drawings, so they are told apart by the length of the path of their letter.
(() => {
  const BADGE = { 129: "0", 64: "1", 95: "2", 88: "3", 53: "4", 33: "5" };
  const champs = [...new Set([...document.querySelectorAll("a")].map((a) => (a.pathname || "").match(/^\/lol\/modes\/aram-mayhem\/([a-z0-9]+)\//)?.[1]).filter(Boolean))].sort();
  const w = (window.peel = { champs, got: {}, patches: new Set(), error: "", done: false });
  (async () => {
    for (const c of champs) {
      const r = await fetch(`/lol/modes/aram-mayhem/${c}/augments`);
      if (!r.ok) return void (w.error = `${c}: ${r.status}`);
      const d = new DOMParser().parseFromString(await r.text(), "text/html");
      w.patches.add(d.title.match(/Patch ([\d.]+)/)?.[1]);
      w.got[c] = [...d.querySelectorAll("li")].filter((l) => l.querySelector("strong") && l.querySelector("img[alt]") && l.querySelector("svg"))
        .map((l) => (BADGE[l.querySelectorAll("svg path")[1]?.getAttribute("d").length] ?? "?") + l.querySelector("strong").textContent.trim());
      await new Promise((f) => setTimeout(f, 1000));
    }
    w.done = true;
  })().catch((e) => (w.error = String(e)));
  // Once `done` is true: peel.part(1), peel.part(2) and so on until one is empty, all saved below each other in one text file.
  // It has the patch, the cards, and for each champion the number of cards per badge and two letters per card. Only letters, because the
  // browser tool blanks long numbers. In blocks of a thousand signs and parts of 45,000, because it cuts off anything longer.
  const text = () => {
    const cards = [...new Set(Object.values(w.got).flat().map((x) => x.slice(1)))].sort(), at = new Map(cards.map((n, i) => [n, String.fromCharCode(97 + Math.floor(i / 26), 97 + (i % 26))]));
    const rows = Object.entries(w.got).map(([c, v]) => `${c} ${[..."012345?"].map((b) => v.filter((x) => x[0] === b).length).join(",")} ${v.map((x) => at.get(x.slice(1))).join("")}`);
    return [`patch ${[...w.patches].join("+")}`, `cards ${cards.length}`, ...cards, `champions ${rows.length}`, ...rows, "end"];
  };
  w.part = (n) => text().reduce((a, l) => { if (a.length && a.at(-1).length + l.length < 980) a[a.length - 1] += "\n" + l; else a.push(l); return a; }, []).slice((n - 1) * 45, n * 45);
  return `${champs.length} champions`;
})();
