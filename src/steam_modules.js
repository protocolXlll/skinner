window.skinnerSteam ??= (() => {
  const steam = { ready: false, modules: [], exports: [] };
  // Steam's UI is ES modules: importing a file it has already loaded, by the exact same URL,
  // hands back that instance without running it again.
  const loadedFiles = () => [
    ...new Set(
      performance
        .getEntriesByType("resource")
        .map((entry) => entry.name)
        .filter((url) => /\/chunk~[^/?]*\.js\?/.test(url)),
    ),
  ];
  const isCommonJsModule = (value) =>
    typeof value === "function" && value.length === 0 && /exports:\{\}/.test(String(value));
  const passes = (test) => (value) => {
    try {
      return !!value && test(value);
    } catch {
      return false;
    }
  };
  (async () => {
    for (const url of loadedFiles()) {
      let namespace;
      try {
        namespace = await import(url);
      } catch {
        continue;
      }
      for (const value of Object.values(namespace)) {
        steam.exports.push(value);
        if (isCommonJsModule(value)) steam.modules.push(value());
      }
    }
    steam.ready = true;
  })();
  steam.findModule = (test) => steam.modules.find(passes(test));
  steam.findExport = (test) => steam.exports.find(passes(test));
  return steam;
})();
