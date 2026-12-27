// What the page does for KaniSub in a browser: files, and telling the
// measurements when a change was on the screen.

// The browser saves a file of its own; it never overwrites the one opened.
function save({ name, text, base64 }) {
  const link = document.createElement("a");
  // What came out of a script is never of a kind the page could run.
  const bytes = base64 && Uint8Array.from(atob(base64), (letter) => letter.charCodeAt(0));
  const what = bytes ? new Blob([bytes], { type: "application/octet-stream" }) : new Blob([text], { type: "text/plain" });
  link.href = URL.createObjectURL(what);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
  return null;
}

// `?open=<path>` opens a script served beside the page.
async function atStart() {
  const path = new URLSearchParams(location.search).get("open");
  if (!path) return null;
  const url = new URL(path, location.href);
  if (url.origin !== location.origin) throw new Error("only scripts of this site can be opened by address");
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${answer.status} ${url.pathname}`);
  return { name: url.pathname.split("/").pop(), text: await answer.text() };
}

// What the authors of the parts of the page want said with it: beside the
// page, in a tab of its own, which cannot reach this one.
function licences() {
  window.open(new URL("licences/", document.baseURI), "_blank", "noopener");
  return null;
}

// `?bench=<name>`: see src/bench.rs.
function setting(name) {
  return new URLSearchParams(location.search).get(name);
}

const functions = new Map([
  ["file.save", save],
  ["file.at_start", atStart],
  ["licences.show", licences],
  ["page.title", ({ title }) => { document.title = title; return null; }],
  ["bench.done", (result) => { globalThis.kanisubBench = result; return null; }],
]);

function probe(ctx) {
  const element = document.createElement("div");
  const channel = new MessageChannel();
  let rev = 0;
  // The first message after a frame's callbacks comes when it was painted.
  channel.port1.onmessage = () => ctx.emit("drawn", { rev });
  return {
    element,
    setProp(name, value) {
      if (name !== "rev") return;
      rev = value;
      requestAnimationFrame(() => channel.port2.postMessage(0));
    },
  };
}

export function createHost(player) {
  const bench = setting("bench");
  if (bench) player.registerComponent("kanisub.probe", probe);
  return {
    call(name, args) {
      if (name === "bench.name") return bench;
      const f = functions.get(name);
      if (!f) throw new Error(`no host function ${name}`);
      return f(args);
    },
  };
}
