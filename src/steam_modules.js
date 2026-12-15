window.skinnerSteam ??= (() => {
  let require;
  window.webpackChunksteamui.push([[Symbol("skinner")], {}, (r) => { require = r; }]);
  let modules;
  const all = () =>
    (modules ??= Object.keys(require.m).map((id) => {
      try {
        return require(id);
      } catch {
        return null;
      }
    }));
  const passes = (test) => (value) => {
    try {
      return !!value && test(value);
    } catch {
      return false;
    }
  };
  const exportsOf = (module) => {
    try {
      return module && typeof module === "object" ? Object.values(module) : [];
    } catch {
      return [];
    }
  };
  return {
    findModule: (test) => all().find(passes(test)),
    findExport: (test) => all().flatMap(exportsOf).find(passes(test)),
  };
})();
