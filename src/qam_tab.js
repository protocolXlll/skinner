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
      h("path", { fillRule: "evenodd", d: "M6.57 2.34L22.78 1.00L21.48 8.70L19.84 8.48L19.40 7.20L18.45 7.85L17.28 8.70L15.52 9.11L14.55 9.72L13.48 10.72L12.41 11.70L11.42 12.27L10.33 13.22L8.99 13.74L8.03 14.07L5.79 13.93L4.74 13.30L3.74 11.95ZM19.18 4.28L19.10 4.64L18.80 5.07L18.33 5.50L17.73 5.88L17.08 6.17L16.46 6.34L15.94 6.36L15.59 6.23L15.45 5.98L15.54 5.63L15.85 5.22L16.33 4.80L16.93 4.42L17.57 4.12L18.18 3.94L18.69 3.90L19.04 4.02ZM4.57 10.88L5.16 11.82L6.20 12.43L8.42 12.53L9.37 12.18L10.71 11.64L11.79 10.68L12.77 10.10L13.84 9.10L14.47 8.49L14.36 9.02L13.72 9.63L12.65 10.62L11.67 11.20L10.58 12.15L9.25 12.69L8.29 13.03L6.06 12.92L5.02 12.30L4.43 11.35ZM9.30 17.55L10.30 17.85L10.91 18.32L12.01 18.23L13.02 18.55L14.16 18.25L15.25 18.14L16.42 17.61L17.28 16.82L18.09 16.24L19.21 15.88L20.32 15.52L19.06 23.00L8.36 21.48Z" }));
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
