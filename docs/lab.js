(() => {
  const tabs = [...document.querySelectorAll("[data-example]")];
  const panel = document.querySelector("#lab-output");
  const output = document.querySelector("#example-output");
  const examples = window.PILOTSKILL_EXAMPLES || [];
  function activate(index) {
    const example = examples[index];
    if (!example) return;
    tabs.forEach((tab, i) => {
      tab.setAttribute("aria-selected", String(i === index));
      tab.tabIndex = i === index ? 0 : -1;
    });
    panel.setAttribute("aria-labelledby", tabs[index].id);
    const lines = example.recommendations.length
      ? example.recommendations.map(item => item.name + " — " + item.reasons.join(", "))
      : ["No skills recommended."];
    if (document.documentElement.classList.contains("motion-enabled") && output.animate) {
      output.animate([{opacity:.45, transform:"translateY(4px)"}, {opacity:1, transform:"translateY(0)"}], {duration:220, easing:"ease-out"});
    }
    output.textContent = '$ pilotskill preview "' + example.prompt + '"\n\n' +
      lines.join("\n") + "\n\nEstimated context: " + example.estimated_tokens + "/" + example.token_budget + " tokens";
  }
  tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => activate(index));
    tab.addEventListener("keydown", event => {
      let next;
      if (event.key === "ArrowDown" || event.key === "ArrowRight") next = (index + 1) % tabs.length;
      else if (event.key === "ArrowUp" || event.key === "ArrowLeft") next = (index + tabs.length - 1) % tabs.length;
      else if (event.key === "Home") next = 0;
      else if (event.key === "End") next = tabs.length - 1;
      else return;
      event.preventDefault();
      activate(next);
      tabs[next].focus();
    });
  });
  activate(0);
})();
