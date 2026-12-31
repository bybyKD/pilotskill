(() => {
  const panel = document.querySelector(".compare-panel");
  if (!panel) return;
  const slides = [
    ["Browse skill folders", "Search local folders and read skill descriptions to decide what fits."],
    ["Name a skill directly", "Include a known skill name in your prompt. You need to know its name and when it applies."],
    ["Review a recommendation", "Read a task-based shortlist and its reasons before deciding how to use the skills."]
  ];
  const count = panel.querySelector(".compare-count");
  const title = panel.querySelector("[data-compare-title]");
  const description = panel.querySelector("[data-compare-description]");
  const pause = panel.querySelector("[data-compare-pause]");
  const status = panel.querySelector("[data-compare-status]");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let index = 0, paused = reduced.matches, visible = false, hovering = false;
  function show(next, manual) {
    index = (next + slides.length) % slides.length;
    count.textContent = String(index + 1).padStart(2, "0") + " / 03";
    title.textContent = slides[index][0];
    description.textContent = slides[index][1];
    if (manual) status.textContent = "Comparison " + (index + 1) + " of 3: " + slides[index][0];
    if (document.documentElement.classList.contains("motion-enabled") && title.animate) {
      title.parentElement.animate([{opacity:.5, transform:"translateY(5px)"}, {opacity:1, transform:"translateY(0)"}], {duration:250, easing:"ease-out"});
    }
  }
  function updatePause() {
    pause.textContent = paused ? "Resume rotation" : "Pause rotation";
  }
  panel.querySelector("[data-compare-prev]").addEventListener("click", () => show(index - 1, true));
  panel.querySelector("[data-compare-next]").addEventListener("click", () => show(index + 1, true));
  pause.addEventListener("click", () => { paused = !paused; updatePause(); });
  reduced.addEventListener("change", () => { paused = reduced.matches; updatePause(); });
  panel.addEventListener("pointerenter", () => { hovering = true; });
  panel.addEventListener("pointerleave", () => { hovering = false; });
  if ("IntersectionObserver" in window) {
    new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; }).observe(panel);
    setInterval(() => {
      if (visible && !paused && !hovering && !panel.contains(document.activeElement) &&
          !document.hidden && document.documentElement.classList.contains("motion-enabled")) show(index + 1, false);
    }, 7000);
  } else {
    paused = true;
  }
  updatePause();
})();
