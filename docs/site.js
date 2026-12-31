(() => {
  const root = document.documentElement;
  const theme = document.querySelector(".theme");
  const applyTheme = (value) => {
    root.dataset.theme = value;
    theme.setAttribute("aria-label", value === "light" ? "Switch to dark theme" : "Switch to light theme");
    theme.textContent = value === "light" ? "☾" : "◐";
  };
  let saved = "dark";
  try { saved = localStorage.getItem("pilotskill-theme") || "dark"; } catch {}
  applyTheme(saved === "light" ? "light" : "dark");
  theme.addEventListener("click", () => {
    const next = root.dataset.theme === "light" ? "dark" : "light";
    applyTheme(next);
    try { localStorage.setItem("pilotskill-theme", next); } catch {}
  });
  document.querySelectorAll("[data-copy]").forEach((button) => {
    button.addEventListener("click", async () => {
      const text = document.getElementById(button.dataset.copy).textContent;
      const status = button.closest(".command-wrap").querySelector(".copy-status");
      try {
        if (!navigator.clipboard) throw new Error("Clipboard unavailable");
        await navigator.clipboard.writeText(text);
        status.textContent = "Copied install command.";
      } catch {
        const range = document.createRange();
        range.selectNodeContents(document.getElementById(button.dataset.copy));
        const selection = window.getSelection();
        selection.removeAllRanges();
        selection.addRange(range);
        status.textContent = "Command selected. Copy it with your keyboard.";
      }
    });
  });
})();

document.querySelectorAll("[data-code-copy]").forEach((button) => {
  button.addEventListener("click", async () => {
    const block = button.closest(".code-block");
    const code = block.querySelector("code");
    const status = block.querySelector(".code-status");
    try {
      if (!navigator.clipboard) throw new Error("Clipboard unavailable");
      await navigator.clipboard.writeText(code.textContent);
      status.textContent = "Copied.";
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      status.textContent = "Code selected. Copy it with your keyboard.";
    }
  });
});
