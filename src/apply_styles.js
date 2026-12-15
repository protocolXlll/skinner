(styles, version) => {
  document.querySelectorAll("style.skinner-style").forEach((old) => old.remove());
  for (const { id, css } of styles) {
    const style = document.createElement("style");
    style.className = "skinner-style";
    style.dataset.skinnerId = id;
    style.textContent = css;
    document.head.append(style);
  }
  document.documentElement.dataset.skinner = version;
}
