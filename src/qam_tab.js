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
            h(Toggle, { label: skin.name, checked: skin.enabled, bottomSeparator: "none", onChange: (on) => switchSkin(skin.folder, on) })))
      : h("div", { className: sectionClasses.PanelSectionRow }, "No skins installed");
    return h("div", { className: sectionClasses.PanelSection }, rows);
  };
  const icon = () =>
    h("svg", { viewBox: "0 0 24 24", width: "1em", height: "1em", fill: "currentColor" },
      h("path", { fillRule: "evenodd", d: "M9.73 2.88C10.89 2.59 11.71 3.41 12.93 3.32C14.53 3.12 15.16 1.52 17.25 1.62C18.36 2.79 17.68 4.19 18.21 5.50C18.84 7.20 20.39 8.46 20.73 9.82C21.07 11.18 20.29 13.02 20.54 14.82C20.68 16.23 21.94 17.15 21.50 18.70C19.71 19.77 18.40 18.65 16.89 19.23C15.78 19.72 15.44 20.83 14.27 21.12C13.11 21.41 12.29 20.59 11.07 20.68C9.47 20.88 8.84 22.48 6.75 22.38C5.64 21.21 6.32 19.81 5.79 18.50C5.16 16.80 3.61 15.54 3.27 14.18C2.93 12.82 3.71 10.98 3.46 9.18C3.32 7.77 2.06 6.85 2.50 5.30C4.29 4.23 5.60 5.35 7.11 4.77C8.22 4.28 8.56 3.17 9.73 2.88ZM9.00 7.39L12.49 6.52L12.78 7.68L9.29 8.55ZM9.72 10.30L13.21 9.43L13.50 10.59L10.01 11.47ZM10.45 13.21L13.94 12.34L14.23 13.51L10.74 14.38ZM11.17 16.12L14.67 15.25L14.96 16.42L11.46 17.29Z" }));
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
