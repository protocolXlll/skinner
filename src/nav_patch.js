(() => {
  if (window.skinnerNavPatched) return "already";
  let require;
  window.webpackChunksteamui.push([[Symbol("skinner")], {}, (r) => { require = r; }]);
  const exportsOf = (id) => {
    try {
      const module = require(id);
      return module && typeof module === "object" ? Object.values(module) : [];
    } catch {
      return [];
    }
  };
  const isNavNode = (value) => {
    try {
      return typeof value?.prototype?.FindFocusableNode === "function";
    } catch {
      return false;
    }
  };
  const NavNode = Object.keys(require.m).flatMap(exportsOf).find(isNavNode);
  if (!NavNode) return "not found";

  const isHidden = (element) =>
    !!element && getComputedStyle(element).display !== "contents" && !element.checkVisibility();
  const findFocusableNode = NavNode.prototype.FindFocusableNode;
  NavNode.prototype.FindFocusableNode = function (...args) {
    return isHidden(this.m_element) ? null : findFocusableNode.apply(this, args);
  };
  window.skinnerNavPatched = true;
  return "patched";
})()
