(() => {
  if (window.skinnerNavPatched) return "already";
  const NavNode = window.skinnerSteam.findExport(
    (value) => typeof value.prototype.FindFocusableNode === "function",
  );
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
