// What a browser page does for KaniSub that Rust cannot ask the web runtime
// for: handing the user a file (kanisub-ui/src/platform/web.rs).
const functions = new Map([
  ["file.save", ({ name, text }) => {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([text], { type: "text/x-ssa" }));
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
    return true;
  }],
]);

export function createHost() {
  return {
    call(name, args) {
      const run = functions.get(name);
      if (!run) throw new Error(`no host function ${name}`);
      return run(args);
    },
  };
}
