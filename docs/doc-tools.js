(() => {
  const button = document.querySelector("[data-copy-markdown]");
  const status = document.querySelector("[data-markdown-status]");
  const link = document.querySelector(".doc-tools a");
  if (!button || !status || !link) return;
  button.addEventListener("click", async () => {
    try {
      const response = await fetch(link.href);
      if (!response.ok) throw new Error("Markdown unavailable");
      await navigator.clipboard.writeText(await response.text());
      status.textContent = "Markdown copied.";
    } catch {
      status.textContent = "Open Markdown to copy it manually.";
    }
  });
})();
