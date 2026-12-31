(() => {
  const dialog = document.querySelector(".search-dialog");
  const input = document.querySelector("#search-input");
  const results = document.querySelector("#search-results");
  const label = document.querySelector(".search-label");
  const root = document.documentElement.dataset.root || (location.pathname.includes("/docs/") ? "../" : "");
  const pages = window.PILOTSKILL_DOCS || [];
  let selected = 0;
  let previousFocus;
  const words = (value) => value.toLowerCase().match(/[a-z0-9]+/g) || [];
  function render() {
    const terms = words(input.value);
    const scored = pages.map((page, index) => {
      const title = page.title.toLowerCase();
      const tags = (page.keywords + " " + page.description).toLowerCase();
      const body = page.text.toLowerCase();
      let score = terms.length ? 0 : 100 - index;
      for (const term of terms) {
        if (title.includes(term)) score += 12;
        else if (tags.includes(term)) score += 6;
        else if (body.includes(term)) score += 2;
        else return {page, score:0};
      }
      return {page, score};
    }).filter(item => item.score > 0).sort((a,b) => b.score-a.score).slice(0,8);
    results.replaceChildren();
    label.textContent = terms.length ? `${scored.length} matching guides` : "Suggested guides";
    if (!scored.length) {
      const empty = document.createElement("p");
      empty.className = "empty";
      empty.textContent = "No matching guides. Try “install”, “routing” or “hooks”.";
      results.append(empty);
    }
    scored.forEach(({page}, i) => {
      const link = document.createElement("a");
      link.id = `result-${i}`;
      link.href = root + page.path;
      link.setAttribute("role", "option");
      link.setAttribute("tabindex", "-1");
      const title = document.createElement("strong");
      title.textContent = page.title;
      const detail = document.createElement("small");
      detail.textContent = page.group + " / " + page.description;
      link.append(title, detail);
      results.append(link);
    });
    selected = 0;
    select();
  }
  function select() {
    const links = [...results.querySelectorAll("a")];
    links.forEach((link, i) => link.setAttribute("aria-selected", String(i === selected)));
    if (links[selected]) {
      input.setAttribute("aria-activedescendant", links[selected].id);
      links[selected].scrollIntoView({block:"nearest"});
    } else input.removeAttribute("aria-activedescendant");
  }
  function open() {
    if (dialog.open) return;
    previousFocus = document.activeElement;
    dialog.showModal();
    input.value = "";
    render();
    input.focus();
  }
  document.querySelectorAll("[data-search-open]").forEach(button => button.addEventListener("click", open));
  document.querySelector(".search-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => previousFocus?.focus());
  dialog.addEventListener("click", event => { if (event.target === dialog) dialog.close(); });
  document.addEventListener("keydown", event => {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      open();
    }
  });
  input.addEventListener("input", render);
  input.addEventListener("keydown", event => {
    const links = [...results.querySelectorAll("a")];
    if (!links.length) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      selected = (selected + (event.key === "ArrowDown" ? 1 : -1) + links.length) % links.length;
      select();
    } else if (event.key === "Enter") {
      event.preventDefault();
      links[selected].click();
    }
  });
  const toc = [...document.querySelectorAll(".toc a")];
  if (toc.length) {
    const headings = toc.map(link => document.getElementById(link.hash.slice(1)));
    let pending = false;
    const update = () => {
      let current = -1;
      headings.forEach((heading, i) => { if (heading && heading.getBoundingClientRect().top < 150) current = i; });
      toc.forEach((link, i) => {
        if (i === current) link.setAttribute("aria-current", "location");
        else link.removeAttribute("aria-current");
      });
      pending = false;
    };
    window.addEventListener("scroll", () => {
      if (!pending) { pending = true; requestAnimationFrame(update); }
    }, {passive:true});
    update();
  }
})();
