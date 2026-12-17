(() => {
  if (window.skinnerNavPatched) return "already";
  const findNavNode = () => {
    const seen = new Set();
    const stack = [...(window.FocusNavController?.m_rgAllContexts ?? [])];
    while (stack.length) {
      const value = stack.pop();
      if (!value || typeof value !== "object" || seen.has(value) || value instanceof Node) continue;
      seen.add(value);
      if (typeof value.FindFocusableNode === "function" && "m_element" in value) return value;
      for (const key of Object.keys(value)) stack.push(value[key]);
    }
    return null;
  };
  let NavNode = findNavNode();
  while (NavNode && !Object.hasOwn(NavNode, "FindFocusableNode")) NavNode = Object.getPrototypeOf(NavNode);
  if (!NavNode) return "not found";

  const isHidden = (element) =>
    !!element && getComputedStyle(element).display !== "contents" && !element.checkVisibility();
  const findFocusableNode = NavNode.FindFocusableNode;
  NavNode.FindFocusableNode = function (...args) {
    return isHidden(this.m_element) ? null : findFocusableNode.apply(this, args);
  };
  window.skinnerNavPatched = true;
  return "patched";
})()
