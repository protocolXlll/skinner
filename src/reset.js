(styles, version) => {
  const failed = [];
  for (const cleanup of window.skinnerCleanups ?? []) {
    try {
      cleanup();
    } catch (error) {
      failed.push(String(error));
    }
  }
  window.skinnerCleanups = [];
  document.querySelectorAll("style.skinner-style").forEach((old) => old.remove());
  for (const { id, code } of styles) {
    const style = document.createElement("style");
    style.className = "skinner-style";
    style.dataset.skinnerId = id;
    style.textContent = code;
    document.head.append(style);
  }
  if (version) document.documentElement.dataset.skinner = version;
  else delete document.documentElement.dataset.skinner;
  return failed;
}
