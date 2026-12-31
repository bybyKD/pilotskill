"use strict";
const token = document.querySelector('meta[name="pilotskill-token"]').content;
const view = document.querySelector("#view");
const notice = document.querySelector("#notice");
const dialog = document.querySelector("#preview");
let applyChange = null;
let pageVersion = 0;
const el = (tag, text, cls) => {
  const node = document.createElement(tag);
  if (text !== undefined && text !== null) node.textContent = String(text);
  if (cls) node.className = cls;
  return node;
};
const add = (parent, ...children) => { parent.append(...children); return parent; };
const button = (label, fn, secondary = false) => {
  const b = el("button", label, secondary ? "secondary" : "");
  b.type = "button";
  b.addEventListener("click", async () => {
    b.disabled = true;
    try { await fn(); } catch (e) { message(e.message); }
    finally { b.disabled = false; }
  });
  return b;
};
function message(text = "") { notice.textContent = text; }
async function api(path, data) {
  const headers = {Authorization: "Bearer " + token};
  const options = {headers, cache: "no-store"};
  if (data !== undefined) {
    options.method = "POST";
    headers["Content-Type"] = "application/json";
    options.body = JSON.stringify(data);
  }
  const response = await fetch("/api/" + path, options);
  const body = await response.text();
  let parsed;
  try { parsed = JSON.parse(body); } catch { throw Error("Local workspace request failed."); }
  if (!response.ok) throw Error(parsed.error || "Local workspace request failed.");
  return parsed;
}
function heading(title, description) {
  view.replaceChildren(el("h1", title), el("p", description, "lead"));
}
function panel(title, detail) {
  const p = el("section", null, "panel");
  if (title) p.append(el("h2", title));
  if (detail) p.append(el("p", detail));
  return p;
}
function stat(label, value, detail) {
  return add(el("div", null, "card"), el("small", label), el("strong", value), el("small", detail));
}
function tag(text) { return el("span", text, "tag"); }
function review(plan, apply) {
  document.querySelector("#plan").textContent = JSON.stringify(plan, null, 2);
  applyChange = apply;
  document.querySelector("#apply").disabled = !apply;
  dialog.showModal();
}
document.querySelector("#cancel").onclick = () => { applyChange = null; dialog.close(); };
dialog.addEventListener("close", () => { applyChange = null; });
document.querySelector("#apply").onclick = async () => {
  const fn = applyChange;
  if (!fn) return;
  const b = document.querySelector("#apply");
  b.disabled = true;
  try {
    await fn();
    dialog.close();
    await render();
    message("Changes applied.");
  } catch (e) { dialog.close(); message(e.message); }
  finally { b.disabled = false; }
};
async function bundleReview(selection, action) {
  const request = {selection, action};
  const plan = await api("bundle/preview", request);
  review(plan, plan.approval ? () => api("bundle/apply", {...request, approval: plan.approval}) : null);
}
async function overview() {
  const data = await api("overview");
  heading("Workspace overview", "Inspect your project, installed skills and available PilotSkill packs.");
  add(view, add(el("div", null, "grid"),
    stat("Detected technologies", data.project.technologies.length, data.project.technologies.join(", ") || "No manifests found"),
    stat("Local skills", data.skills.length, "Across configured skill locations"),
    stat("Health findings", data.conflicts.length, "Duplicate or configured conflicts")));
  add(view, panel("Project context", data.destination));
  const packs = panel("Project presets", "Preview a pack before installing it into the workspace.");
  for (const preset of data.presets) {
    packs.append(add(el("div", null, "row"), tag(preset.name),
      button("Preview install", () => bundleReview(preset.name, "install"), true)));
  }
  view.append(packs);
  if (data.warnings.length || data.conflicts.length) {
    const p = panel("Health details");
    for (const warning of data.warnings) p.append(el("p", warning));
    for (const conflict of data.conflicts) p.append(el("p", conflict.name + " · " + conflict.detail));
    view.append(p);
  }
}
async function library() {
  const [catalog, data] = await Promise.all([api("catalog"), api("overview")]);
  const statuses = new Map(data.bundle_plan.entries.map(e => [e.name, e.status]));
  heading("Skill library", "Browse bundled, licensed skills. Every installation is reviewed before files change.");
  const search = el("input");
  search.placeholder = "Search skills or descriptions";
  search.setAttribute("aria-label", "Search skills");
  const filter = el("select");
  filter.setAttribute("aria-label", "Filter by pack");
  for (const pack of ["All packs", ...new Set(catalog.map(s => s.pack))]) {
    const option = el("option", pack); option.value = pack; filter.append(option);
  }
  const toolbar = add(el("div", null, "toolbar"), search, filter,
    button("Preview all", () => bundleReview("all", "install"), true));
  const grid = el("div", null, "library");
  function draw() {
    grid.replaceChildren();
    const q = search.value.toLowerCase();
    for (const skill of catalog) {
      if (filter.value !== "All packs" && filter.value !== skill.pack) continue;
      if (!(skill.name + " " + skill.description).toLowerCase().includes(q)) continue;
      const status = statuses.get(skill.name);
      const card = add(el("article", null, "card"),
        add(el("div", null, "row"), el("h3", skill.name), tag(skill.pack)),
        el("p", skill.description), el("small", skill.license + " · " + status));
      card.append(add(el("div", null, "actions"),
        button("Preview install", () => bundleReview(skill.name, "install"), true),
        button("Remove", () => bundleReview(skill.name, "uninstall"), true)));
      grid.append(card);
    }
    if (!grid.childElementCount) grid.append(el("p", "No matching skills."));
  }
  search.oninput = draw; filter.onchange = draw;
  add(view, toolbar, grid); draw();
}
async function recommend() {
  heading("Recommendations", "Describe your task to see the skills PilotSkill would select and why.");
  const input = el("textarea");
  input.placeholder = "For example, review a Rust API for security issues";
  input.setAttribute("aria-label", "Task description");
  const results = el("div");
  const form = panel("Task");
  form.append(input, add(el("div", null, "actions"), button("Find skills", async () => {
    const data = await api("recommend", {prompt: input.value});
    results.replaceChildren();
    results.append(el("p", data.note));
    for (const skill of data.suggestions) {
      const card = panel(skill.name, skill.installed ? "Installed" : "Available skill");
      for (const reason of skill.reasons) card.append(el("p", reason));
      card.append(el("small", skill.source, "muted"));
      results.append(card);
    }
    if (!data.suggestions.length) results.append(el("p", "No matching skills found."));
  })));
  add(view, form, results);
}
async function updates() {
  const data = await api("sources");
  heading("Trusted sources", "Check a configured GitHub source for changes. Network access occurs only when you request a check or apply an update.");
  if (!data.sources.length) {
    view.append(panel("No sources configured", "Add a trusted source with the CLI using pilotskill sources add. Bundled skills are pinned to the installed PilotSkill release."));
  }
  for (const source of data.sources) {
    const result = el("div");
    const p = panel(source.alias, source.repository + " / " + source.path);
    p.append(button("Check upstream", async () => {
      const check = await api("source/check", {alias: source.alias});
      result.replaceChildren(el("pre", JSON.stringify(check, null, 2)));
      if (check.approval) result.append(button("Review update", () => review(check,
        () => api("source/apply", {alias: source.alias, approval: check.approval}))));
    }, true), result);
    view.append(p);
  }
}
async function analytics() {
  const data = await api("analytics");
  heading("Token & quality analytics", "Measurements are imported from a local file. Token totals include cached input; quality checks are reported alongside usage.");
  const stats = data.local_evidence;
  if (stats) view.append(add(el("div", null, "grid"),
    stat("Recorded runs", stats.runs, "Opt-in local evidence"),
    stat("Helpful", stats.helpful, stats.unhelpful + " unhelpful · " + stats.unknown + " unknown"),
    stat("Recommendations", stats.recommendations, stats.path_references + " path references")));
  const p = panel("Measured comparisons");
  if (!data.measurements.length) p.append(el("p", "No measurements loaded. Restart with pilotskill web --measurements PATH to view a report."));
  else {
    const table = el("table");
    table.append(add(el("thead"), add(el("tr"), ...["Configuration / task", "Input", "Cached", "Output", "Checks"].map(x => el("th", x)))));
    const body = el("tbody");
    for (const m of data.measurements) body.append(add(el("tr"),
      ...[m.configuration + " / " + m.task, m.input_tokens, m.cached_input_tokens, m.output_tokens, m.checks_passed + "/" + m.checks_total].map(x => el("td", x))));
    table.append(body); p.append(table);
  }
  view.append(p);
}
async function marketplace() {
  const data = await api("marketplace");
  heading("Marketplace", "Browse the pinned bundle catalog and reviewed external listings.");
  const p = panel("Bundled collections", data.bundled.length + " skills included in this release.");
  p.append(button("Open skill library", () => { location.hash = "library"; }, true));
  view.append(p);
  const reviewed = panel("Reviewed listings");
  if (!data.reviewed.length) reviewed.append(el("p", "No external listings have been approved yet."));
  for (const listing of data.reviewed) reviewed.append(add(el("div", null, "card"),
    el("h3", listing.source.alias), el("p", listing.description), tag(listing.license)));
  reviewed.append(el("p", "To submit a collection, use the CLI marketplace submission command."));
  view.append(reviewed);
}
const pages = {overview, library, recommend, updates, analytics, marketplace};
async function render() {
  const name = location.hash.slice(1) in pages ? location.hash.slice(1) : "overview";
  const version = ++pageVersion;
  message();
  document.querySelectorAll("nav a").forEach(a => {
    a.classList.toggle("active", a.dataset.page === name);
    if (a.dataset.page === name) a.setAttribute("aria-current", "page"); else a.removeAttribute("aria-current");
  });
  view.replaceChildren(el("p", "Loading workspace…"));
  try { await pages[name](); } catch (e) {
    if (version === pageVersion) { view.replaceChildren(el("h1", "Workspace unavailable")); message(e.message); }
  }
}
window.addEventListener("hashchange", render);
render();
