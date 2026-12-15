if (window.skinnerUi?.version !== window.skinnerTabVersion) window.skinnerUi = (() => {
  const TAB_KEY = 9000;
  const MENU_MARK = '"quick-access-menu"';
  const steam = window.skinnerSteam;
  const React = steam.findModule((m) => m.createElement && m.useReducer && m.useEffect);
  const Toggle = steam.findExport((v) => typeof v.prototype.OnToggleChange === "function");
  const menuClasses = steam.findModule((m) => typeof m.Title === "string" && typeof m.TabPanelHidden === "string");
  const sectionClasses = steam.findModule((m) => typeof m.PanelSection === "string" && typeof m.PanelSectionRow === "string");
  const missing = !React ? "no React" : !Toggle ? "no toggle" : !menuClasses || !sectionClasses ? "no classes" : null;

  const listeners = new Set();
  let skins = [];
  let toggles = [];
  let menu = null;
  let renderMenu = null;

  const notify = () => listeners.forEach((rerender) => rerender());
  const switchSkin = (folder, enabled) => {
    toggles = [...toggles.filter((t) => t.folder !== folder), { folder, enabled }];
    skins = skins.map((s) => (s.folder === folder ? { ...s, enabled } : s));
    notify();
  };

  const h = React?.createElement;
  const useSkins = () => {
    const [, rerender] = React.useReducer((n) => n + 1, 0);
    React.useEffect(() => {
      listeners.add(rerender);
      return () => listeners.delete(rerender);
    }, []);
    return skins;
  };
  const SkinList = () => {
    const list = useSkins();
    const rows = list.length
      ? list.map((skin) =>
          h("div", { key: skin.folder, className: sectionClasses.PanelSectionRow },
            h(Toggle, { label: skin.name, checked: skin.enabled, onChange: (on) => switchSkin(skin.folder, on) })))
      : h("div", { className: sectionClasses.PanelSectionRow }, "No skins installed");
    return h("div", { className: sectionClasses.PanelSection }, rows);
  };
  const icon = () =>
    h("svg", { viewBox: "0 0 24 24", width: "1em", height: "1em", fill: "currentColor" },
      h("path", { d: "M12 3a9 9 0 1 0 0 18c1.1 0 1.6-.8 1.3-1.7-.3-.8.2-1.8 1.2-1.8H17a4 4 0 0 0 4-4c0-5-4-10.5-9-10.5Zm-5 10a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3Zm3-4a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3Zm5 0a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3Z" }));
  const tab = missing ? null : {
    key: TAB_KEY,
    tab: icon(),
    title: h("div", { className: menuClasses.Title }, "Skinner"),
    strTitle: "Skinner",
    panel: h(SkinList),
    vrPopupSize: "fit-content",
    vrLocation: "quick-access-menu",
  };

  const tabsIn = (node, depth = 0) => {
    if (!node || typeof node !== "object" || depth > 40) return null;
    if (Array.isArray(node)) {
      for (const child of node) {
        const found = tabsIn(child, depth + 1);
        if (found) return found;
      }
      return null;
    }
    if (Array.isArray(node.props?.tabs)) return node.props.tabs;
    return tabsIn(node.props?.children, depth + 1);
  };
  const findMenu = () => {
    const doc = g_PopupManager.GetExistingPopup("SP BPM_uid0")?.m_popup?.document;
    const host = doc && [...doc.querySelectorAll("div")].find((el) => Object.keys(el).some((k) => k.startsWith("__reactFiber")));
    if (!host) return null;
    let root = host[Object.keys(host).find((k) => k.startsWith("__reactFiber"))];
    while (root.return) root = root.return;
    const stack = [root];
    while (stack.length) {
      const fiber = stack.pop();
      const type = fiber.type?.skinnerOriginal ?? fiber.type;
      if (typeof type === "function" && fiber.memoizedProps?.onFocusNavDeactivated !== undefined && type.toString().includes(MENU_MARK)) return fiber;
      if (fiber.sibling) stack.push(fiber.sibling);
      if (fiber.child) stack.push(fiber.child);
    }
    return null;
  };
  const isPatched = (fiber) => !!fiber?.return && (fiber.type === renderMenu || fiber.alternate?.type === renderMenu);
  const ensureTab = () => {
    if (missing) return missing;
    if (isPatched(menu)) return "ready";
    menu = findMenu();
    if (!menu) return "no menu";
    const original = menu.type.skinnerOriginal ?? menu.type;
    renderMenu = function (props) {
      const out = original(props);
      const tabs = tabsIn(out);
      // Into Steam's own array, not a copy: the menu picks the open tab from it on the next render.
      const at = tabs ? tabs.findIndex((t) => t.key === TAB_KEY) : -1;
      if (tabs && at < 0) tabs.push(tab);
      else if (tabs && tabs[at] !== tab) tabs[at] = tab;
      return out;
    };
    renderMenu.skinnerOriginal = original;
    menu.type = renderMenu;
    if (menu.alternate) menu.alternate.type = renderMenu;
    return "ready";
  };

  return {
    version: window.skinnerTabVersion,
    exchange(next) {
      const state = ensureTab();
      if (JSON.stringify(next) !== JSON.stringify(skins) && !toggles.length) {
        skins = next;
        notify();
      }
      const taken = toggles;
      toggles = [];
      return { tab: state, toggles: taken };
    },
  };
})();
