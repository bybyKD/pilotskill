// Pixel scenes are drawn at a low resolution and enlarged without smoothing.
(() => {
  const canvases = [...document.querySelectorAll(".scene-canvas")];
  const toggle = document.querySelector(".motion-toggle");
  const output = document.querySelector(".hero-terminal-output");
  if (!canvases.length || !toggle) return;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const root = document.documentElement;
  const examples = window.PILOTSKILL_EXAMPLES || [];
  function transcript(example) {
    return [
      '$ pilotskill preview "' + example.prompt + '"', "",
      ...(example.recommendations.length
        ? example.recommendations.map(s => s.name + " — " + s.reasons.join(", "))
        : ["No skills recommended."]),
      "", "Estimated context: " + example.estimated_tokens + "/" + example.token_budget + " tokens"
    ].join("\n");
  }
  const bayer = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
  const heroPalette = [[20,25,19],[38,45,25],[73,77,32],[120,82,30],[186,91,28],[241,115,31]];
  const landPalette = [[29,27,33],[64,38,34],[110,53,30],[171,73,25],[226,108,28],[255,169,62],[255,215,118]];
  const scenes = canvases.map(canvas => ({
    canvas, ctx:canvas.getContext("2d", {alpha:canvas.classList.contains("hero-scene")}), hero:canvas.classList.contains("hero-scene"),
    visible:true, width:0, height:0, data:null, seed:null
  })).filter(scene => scene.ctx);
  let playing = !reduced.matches, elapsed = 0, last = 0, frame = 0, lastText = "";
  const hash = (x, y) => {
    let n = Math.imul(x + 11, 374761393) + Math.imul(y + 23, 668265263);
    n = Math.imul(n ^ (n >>> 13), 1274126177);
    return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
  };
  function resize(scene) {
    const rect = scene.canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const cell = 4;
    const scale = scene.hero ? 4 : 1;
    const w = Math.ceil(rect.width / cell), h = Math.ceil(rect.height / cell);
    if (w === scene.width && h === scene.height) return;
    scene.width = w; scene.height = h;
    scene.canvas.width = w * scale; scene.canvas.height = h * scale;
    scene.data = scene.ctx.createImageData(w * scale, h * scale);
    scene.seed = new Float32Array(w * h);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) scene.seed[y*w+x] = hash(x,y);
    draw(scene);
    scene.canvas.classList.add("scene-ready");
  }
  function draw(scene) {
    const {width:w, height:h, data, seed} = scene;
    if (!data) return;
    const pixels = data.data, t = elapsed / 1000;
    if (scene.hero) pixels.fill(0);
    const compact = w < 145;
    const cx = w * (compact ? .65 : .79), cy = h * (compact ? .48 : .43);
    const r = Math.min(w * (compact ? .30 : .175), h * .34);
    for (let y = 0; y < h; y++) {
      const v = y / h;
      for (let x = 0; x < w; x++) {
        const u = x / w, i = y*w+x, noise = seed[i], threshold = (bayer[(y&3)*4+(x&3)] + .5)/16;
        let color;
        if (scene.hero) {
          const dx = (x-cx)/r, dy = (y-cy)/r, d = dx*dx+dy*dy;
          if (d >= 1) continue;
          const z = Math.sqrt(1-d);
          const longitude = Math.atan2(dx, z) + t * .38;
          const latitude = Math.asin(Math.max(-1, Math.min(1, dy)));
          const bands = Math.sin(longitude*8 + Math.sin(latitude*6)*1.8) * Math.cos(latitude*5 - longitude*2);
          const density = .58 + .32*z + .07*bands - .16*dy;
          if (density <= threshold) continue;
          color = heroPalette[4 + (z > .3 && noise > .12 ? 1 : 0)];
          const size = z > .55 ? 3 : 2;
          for (let sy = 0; sy < size; sy++) for (let sx = 0; sx < size; sx++) {
            const p = ((y*4+sy)*w*4 + x*4+sx)*4;
            pixels[p] = color[0]; pixels[p+1] = color[1]; pixels[p+2] = color[2]; pixels[p+3] = 255;
          }
          continue;
        } else {
          const sunX = .76 + .025*Math.sin(t*.12), sunY = .27;
          const sun = Math.hypot((u-sunX)*w/h, v-sunY);
          const ridge1 = .56 + .085*Math.sin(u*10+t*.13) + .045*Math.sin(u*23-1);
          const ridge2 = .70 + .10*Math.sin(u*8-1.3+t*.10) + .045*Math.sin(u*19);
          const ridge3 = .87 + .08*Math.sin(u*11+1.5-t*.08);
          let value = .72 + .18*Math.cos(u*8-v*4+t*.12) - v*.12;
          if (sun < .16) value = .99;
          if (v > ridge1) value = .53 + .10*Math.sin(u*21+v*15+t*.1);
          if (v > ridge2) value = .31 + .10*Math.sin(u*15-v*12);
          if (v > ridge3) value = .15 + .08*Math.cos(u*22+v*13);
          const dither = value + (noise-.5)*.13;
          const index = Math.max(0, Math.min(6, Math.floor(dither*6 + (dither > threshold ? .85 : 0))));
          color = landPalette[index];
        }
        const p = i*4;
        pixels[p] = color[0]; pixels[p+1] = color[1]; pixels[p+2] = color[2]; pixels[p+3] = 255;
      }
    }
    scene.ctx.putImageData(data, 0, 0);
  }
  function tick(now) {
    frame = 0;
    if (!playing || document.hidden || !scenes.some(s => s.visible)) return;
    if (!last || now-last >= 50) {
      if (last) elapsed += Math.min(now-last, 100);
      last = now;
      scenes.filter(s => s.visible).forEach(draw);
      if (output && examples.length && scenes[0].visible) {
        const cycle = elapsed % 12000;
        const example = examples[Math.floor(elapsed / 12000) % examples.length];
        const full = transcript(example);
        const firstLine = full.indexOf("\n") + 1;
        const count = cycle < 1800 ? full.length : Math.min(full.length, firstLine + Math.floor((cycle-1800)/25));
        const text = full.slice(0, count);
        if (text !== lastText) { output.textContent = text; lastText = text; }
      }
    }
    frame = requestAnimationFrame(tick);
  }
  function sync() {
    if (frame) cancelAnimationFrame(frame);
    frame = 0; last = 0;
    root.classList.toggle("motion-enabled", playing);
    toggle.textContent = playing ? "Pause motion" : "Resume motion";
    if (!playing) {
      scenes.forEach(draw);
      if (output && examples.length) { lastText = transcript(examples[0]); output.textContent = lastText; }
    } else if (!document.hidden && scenes.some(s => s.visible)) frame = requestAnimationFrame(tick);
  }
  scenes.forEach(scene => {
    resize(scene);
    new ResizeObserver(() => resize(scene)).observe(scene.canvas);
    if ("IntersectionObserver" in window) new IntersectionObserver(([entry]) => {
      scene.visible = entry.isIntersecting; sync();
    }).observe(scene.canvas);
  });
  toggle.hidden = false;
  toggle.addEventListener("click", () => { playing = !playing; sync(); });
  reduced.addEventListener("change", () => { playing = !reduced.matches; sync(); });
  document.addEventListener("visibilitychange", sync);
  if ("IntersectionObserver" in window) {
    const reveals = new IntersectionObserver(entries => entries.forEach(entry => {
      if (!entry.isIntersecting) return;
      if (playing) entry.target.classList.add("enter-section");
      reveals.unobserve(entry.target);
    }), {threshold:.12});
    document.querySelectorAll(".section-head, .strip, .feature-panels, .learn-grid, .faq details").forEach(el => reveals.observe(el));
  }
  sync();
})();
