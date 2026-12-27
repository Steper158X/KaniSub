// Puts files of the page together that were cut, because the page of Cloudflare
// a folder is dragged onto takes none larger than 5 MiB (tools/web_folder.py).
// nsh's first script has begun to ask for all others; its last takes the
// answers from `fetches`, and compiles while they come.
for (const [name, parts] of Object.entries(JSON.parse(document.getElementById("kanisub-parts").textContent))) {
  const at = (path) => new URL(path, document.baseURI).href;
  const answers = parts.map((part) => fetch(at(part)));
  // One that fails is told of where it is read.
  for (const answer of answers) answer.catch(() => {});
  const { readable, writable } = new TransformStream();
  (async () => {
    for (const coming of answers) {
      const answer = await coming;
      if (!answer.ok) throw new Error(`${answer.url}: HTTP ${answer.status}`);
      await answer.body.pipeTo(writable, { preventClose: true });
    }
    await writable.close();
  })().catch((error) => writable.abort(error).catch(() => {}));
  fetches.set(at(name), Promise.resolve(new Response(readable, { headers: { "Content-Type": "application/wasm" } })));
}
