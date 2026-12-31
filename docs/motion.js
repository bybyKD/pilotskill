// The sphere and terminal illustrate the same recorded examples used by the routing lab.
(() => {
  const canvas = document.querySelector(".route-sphere");
  const stage = document.querySelector(".sphere-stage");
  const toggle = document.querySelector(".motion-toggle");
  const output = document.querySelector(".hero-terminal-output");
  if (!canvas || !stage || !toggle || !output) return;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const root = document.documentElement;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const example = window.PILOTSKILL_EXAMPLES?.[0];
  const lines = example && [
    '$ pilotskill preview "' + example.prompt + '"',
    "",
    ...example.recommendations.map(skill => skill.name + " — " + skill.reasons.join(", ")),
    "",
    "Estimated context: " + example.estimated_tokens + "/" + example.token_budget + " tokens"
  ].join("\n");
  const points = Array.from({length: 3600}, (_, i) => {
    const y = 1 - 2 * (i + .5) / 3600;
    const radius = Math.sqrt(1 - y * y);
    const angle = i * Math.PI * (3 - Math.sqrt(5));
    return [Math.cos(angle) * radius, y, Math.sin(angle) * radius];
  });
  let playing = !reduced.matches;
  let visible = true;
  let frame = 0;
  let last = 0;
  let elapsed = 0;
  let width = 0;
  let height = 0;
  let ratio = 1;
  let previousText = "";
  function resize() {
    const box = stage.getBoundingClientRect();
    width = box.width;
    height = box.height;
    ratio = Math.min(devicePixelRatio || 1, 2);
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    draw();
  }
  function draw() {
    if (!width || !height) return;
    ctx.clearRect(0, 0, width, height);
    const cx = width * .53, cy = height * .48;
    const r = Math.min(width * .37, height * .46);
    const angle = elapsed * .00017 + .55;
    const sin = Math.sin(angle), cos = Math.cos(angle);
    const tilt = .22;
    const sinTilt = Math.sin(tilt), cosTilt = Math.cos(tilt);
    for (const [x, y, z] of points) {
      const rx = x * cos + z * sin;
      const rz = z * cos - x * sin;
      const ry = y * cosTilt - rz * sinTilt;
      const depth = y * sinTilt + rz * cosTilt;
      if (depth < -.12) continue;
      const light = Math.max(0, Math.min(1, (depth + .12) / 1.12));
      const band = Math.pow(Math.max(0, Math.sin(Math.atan2(z, x) * 3 + y * 4 + elapsed * .0012)), 8);
      const red = Math.round(198 + 40 * band);
      const green = Math.round(232 - 70 * band);
      const blue = Math.round(121 - 23 * band);
      ctx.fillStyle = `rgba(${red},${green},${blue},${.18 + light * .65})`;
      const size = .7 + light * .75;
      ctx.fillRect(cx + rx * r, cy + ry * r, size, size);
    }
    for (const [rotation, flatten, color, speed] of [
      [-.45, .37, "#d0e77b", 1], [.56, .44, "#e8a16b", -.8]
    ]) {
      ctx.save();
      ctx.translate(cx, cy);
      ctx.rotate(rotation);
      ctx.beginPath();
      ctx.ellipse(0, 0, r * 1.35, r * flatten, 0, 0, Math.PI * 2);
      ctx.strokeStyle = color;
      ctx.globalAlpha = .42;
      ctx.lineWidth = 1;
      ctx.stroke();
      const phase = elapsed * .00055 * speed;
      ctx.globalAlpha = 1;
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.arc(Math.cos(phase) * r * 1.35, Math.sin(phase) * r * flatten, 2.5, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }
  }
  function renderTerminal() {
    if (!lines) return;
    const cycle = elapsed % 12000;
    const count = !playing || cycle > 6500 ? lines.length : Math.floor(cycle / 24);
    const next = lines.slice(0, count);
    if (next !== previousText) {
      output.textContent = next;
      previousText = next;
    }
  }
  function tick(now) {
    frame = 0;
    if (!playing || !visible || document.hidden) return;
    if (!last || now - last >= 33) {
      if (last) elapsed += Math.min(now - last, 100);
      last = now;
      draw();
      renderTerminal();
    }
    frame = requestAnimationFrame(tick);
  }
  function sync() {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    last = 0;
    root.classList.toggle("motion-enabled", playing);
    toggle.textContent = playing ? "Pause motion" : "Resume motion";
    if (!playing) {
      if (lines) output.textContent = lines;
      previousText = lines || "";
      draw();
    } else if (visible && !document.hidden) {
      frame = requestAnimationFrame(tick);
    }
  }
  toggle.hidden = false;
  toggle.addEventListener("click", () => { playing = !playing; sync(); });
  reduced.addEventListener("change", () => { playing = !reduced.matches; sync(); });
  document.addEventListener("visibilitychange", sync);
  new ResizeObserver(resize).observe(stage);
  if ("IntersectionObserver" in window) {
    new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; sync(); }).observe(stage);
    const reveals = new IntersectionObserver(entries => {
      entries.forEach(entry => {
        if (!entry.isIntersecting) return;
        if (playing) entry.target.classList.add("enter-section");
        reveals.unobserve(entry.target);
      });
    }, {threshold: .12});
    document.querySelectorAll(".section-head, .strip, .steps, .learn-grid, .faq details").forEach(el => reveals.observe(el));
  }
  resize();
  stage.classList.add("canvas-ready");
  sync();
})();
