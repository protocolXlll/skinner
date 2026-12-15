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
      h("g", { transform: "rotate(-14 12 12)" },
        h("path", { opacity: 0.5, d: "M13.95 3.30C15.6 2.7 17.9 3.4 19.8 4.6C20.3 7.1 21.3 9.4 20.7 12.2C20.2 15 21 17.4 19.6 19.6C18.6 20.5 17.6 20.1 16.75 20.4C15.55 14.50 14.95 8.50 13.95 3.30Z" }),
        h("path", { fillRule: "evenodd", d: "M13.40 3.30C14.40 8.50 15.00 14.50 16.20 20.40C15.2 20.9 14.3 20.3 13.3 20.8C11.9 21.4 10.8 20.3 9.4 20.9C8 21.4 6.9 20.4 5.4 20.6C4.6 18.9 5.2 17.2 4.6 15.5C4 13.6 4.9 11.8 4.3 9.9C3.9 8.4 3.4 6.2 2.2 3.9C5.2 4.3 6.9 4.9 8.7 4.1C10.3 3.4 11.9 3.9 13.4 3.3ZM3.9 7.3C5.4 6.9 6.6 5.9 7.4 4.5L8.2 4.3C7.4 6.3 5.9 7.6 4 8.2Z" }),
        h("path", { d: "M12.69 6.22L15.59 3.77L14.97 3.03L12.07 5.48ZM13.20 9.51L16.15 7.12L15.54 6.37L12.59 8.77ZM13.70 12.94L16.66 10.55L16.06 9.80L13.10 12.19ZM14.25 16.45L17.18 14.03L16.56 13.29L13.63 15.71ZM14.82 19.65L17.69 17.16L17.06 16.43L14.19 18.92Z" })));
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
