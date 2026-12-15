function watchWindowFact(name, changed) {
  const listeners = new AbortController();
  const watch = (source, event) =>
    source?.addEventListener(event, changed, { signal: listeners.signal });
  let read, inset;
  if (name === "displayMode") {
    const modes = ["picture-in-picture", "fullscreen", "window-controls-overlay",
      "tabbed", "minimal-ui", "standalone"];
    const queries = modes.map(mode => matchMedia("(display-mode: "+mode+")"));
    for (const query of queries) watch(query, "change");
    read = () => modes[queries.findIndex(q => q.matches)] ??
      (navigator.standalone ? "standalone" : "browser");
  } else if (name === "keyboardHeight") {
    const view = globalThis.visualViewport, keyboard = navigator.virtualKeyboard;
    watch(keyboard, "geometrychange");
    watch(view, "resize");
    watch(view, "scroll");
    watch(globalThis, "resize");
    read = () => Math.round(Math.max(0, keyboard?.boundingRect.height ?? 0,
      view?.scale === 1 ? innerHeight - view.height - view.offsetTop : 0));
  } else {
    inset = document.createElement("div");
    inset.style.cssText = "position:fixed;display:none;padding-bottom:env(safe-area-inset-bottom,0px)";
    document.documentElement.append(inset);
    watch(globalThis, "resize");
    read = () => Math.round(parseFloat(getComputedStyle(inset).paddingBottom) || 0);
  }
  return { read, refresh() {}, close() { listeners.abort(); inset?.remove(); } };
}
