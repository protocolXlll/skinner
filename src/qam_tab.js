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
      h("g", { transform: "rotate(-6 12 12)" },
        h("path", { opacity: 0.6, fillRule: "evenodd", d: "M2.6 3.4C8 2.4 14.6 3.2 21.2 2.6C21.6 5.6 21 8.6 21.2 11.6C19.6 12.6 18.2 11.2 16.6 12.2C15 13.2 13.6 11.8 11.9 13.3C10.2 14.8 8.6 13.2 6.9 14.5C5.4 15.6 4.1 14.6 2.8 15.6C2.4 11.6 3.1 7.4 2.6 3.4ZM18.05 6.08L17.94 6.51L17.48 6.96L16.74 7.35L15.82 7.63L14.87 7.75L14.03 7.69L13.42 7.47L13.15 7.12L13.26 6.69L13.72 6.24L14.46 5.85L15.38 5.57L16.33 5.45L17.17 5.51L17.78 5.73Z" }),
        h("path", { d: "M2.8 15.6C4.1 14.6 5.4 15.6 6.9 14.5C8.6 13.2 10.2 14.8 11.9 13.3C13.6 11.8 15 13.2 16.6 12.2C18.2 11.2 19.6 12.6 21.2 11.6L21.1 14.1C19.6 14.9 18.3 13.9 16.8 14.8C15.2 15.8 13.8 14.6 12.3 16C10.6 17.5 9 16.1 7.4 17.2C5.8 18.2 4.4 17.2 2.9 18.2Z" }),
        h("path", { opacity: 0.6, d: "M21.2 15.8L21.3 21.4L10.4 21.6C11.2 20.6 10.6 19.8 11.7 19C12.7 18.3 12.3 17.4 13.5 16.9C14.7 16.5 14.9 16 16.3 16C17.9 16 18.9 15.4 21.2 15.8Z" })));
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
