// The keys are persisted by the native app. Display labels and the picker
// order are independent of the order of the samples in tray_icon::index.
function initTrayPicker() {
  const fonts = { classic: "Classic", inter: "Sans", grid: "Dot Grid", mosaic: "Mosaic",
                  wide: "Wide", community: "Segmented", wire: "Outline", soft: "Soft Dots" };
  const meters = ["none", "underline", "dual", "ring", "glyph", "arc"];
  const radial = meters.slice(3);
  const batteries = ["dot_battery", "battery_numeric"];
  const types = ["digits", "device", "radial", "battery", "dual_bars"];
  const defaults = { digits: "classic", device: "buds_ring", radial: "ring", battery: "dot_battery", dual_bars: "dual_bars" };
  const digits = (font, meter) => meter === "none" ? font : font + "_" + meter;
  const samples = [
    ...meters.slice(1).map(m => "buds_" + m),
    ...["classic", "grid", "inter", "mosaic", "wide", "community", "wire", "soft"].flatMap(f => meters.map(m => digits(f, m))),
    ...batteries, "dual_bars", ...radial
  ];
  const dialog = $("#tray-picker"), options = $("#tray-options"), selector = $("#tray-types .anc");
  const current = $$(".tray-sample");
  let type = "radial", choices = { ...defaults }, single = false;
  let lastLang, lastBattery, lastPreview, pending = 0, saves = Promise.resolve();

  function family(key) {
    if (radial.includes(key)) return "radial";
    if (batteries.includes(key)) return "battery";
    if (key === "dual_bars") return key;
    return key.startsWith("buds_") ? "device" : "digits";
  }

  function sample(key) {
    const span = document.createElement("span");
    span.className = "tray-sample";
    span.style.setProperty("--index", samples.indexOf(key));
    return span;
  }

  // Only request new pixels when the actual style, battery or theme changes.
  // A disconnected device (or the browser demo) keeps the 65% design sample.
  async function updatePreview() {
    const key = choices[type], token = key + theme + lastBattery;
    if (lastPreview === token) return;
    lastPreview = token;
    for (const view of current) {
      view.style.setProperty("--index", samples.indexOf(key));
      view.classList.remove("live");
    }
    if (!api?.tray_preview || !lastBattery) return;
    try {
      const bytes = await api.tray_preview(key, theme === "light");
      if (lastPreview !== token || bytes.byteLength !== 1024) return;
      const pixels = new ImageData(new Uint8ClampedArray(bytes), 16, 16);
      for (const view of current) {
        view.querySelector("canvas").getContext("2d").putImageData(pixels, 0, 0);
        view.classList.add("live");
      }
    } catch (error) { lastPreview = null; console.warn(error); }
  }

  function select(next, key = choices[next]) {
    type = next;
    choices[type] = key;
    draw();
    // Serialize fast clicks and ignore older snapshots while a write is pending.
    pending++;
    saves = saves.then(() => api.set_option("tray_style", key))
      .catch(error => console.error(error)).finally(() => pending--);
  }

  function button(value, label, selected) {
    const b = document.createElement("button");
    b.dataset.choice = value;
    b.setAttribute("aria-pressed", selected);
    b.classList.toggle("sel", selected);
    b.setAttribute("aria-label", label);
    return b;
  }

  function card(title, rows, selected, key) {
    const section = document.createElement("div");
    section.className = "card";
    section.setAttribute("role", "group");
    section.setAttribute("aria-label", T(title));
    const heading = document.createElement("h2");
    heading.className = "mono";
    const number = document.createElement("b");
    number.textContent = "0" + (options.childElementCount + 1);
    heading.append(T(title), number);
    section.append(heading);
    for (const values of rows) {
      const row = document.createElement("div");
      row.className = "tray-row";
      for (const value of values) {
        const label = fonts[value] || T("tray_" + value);
        const b = button(value, label, value === selected);
        b.classList.add("chip");
        b.append(sample(key(value)), label);
        b.onclick = () => select(type, key(value));
        row.append(b);
      }
      section.append(row);
    }
    options.append(section);
  }

  function draw() {
    lastLang = lang;
    $("#tray-label").textContent = T("tray_" + type);
    updatePreview();
    if (!dialog.open) return;
    const focus = document.activeElement?.dataset.choice;
    options.replaceChildren();
    selector.replaceChildren();
    const key = choices[type];
    const lines = single ? ["underline"] : ["underline", "dual"];
    if (type === "digits") {
      const [font, meter = "none"] = key.split("_");
      const faces = Object.keys(fonts);
      card("tray_font", [faces.slice(0, 4), faces.slice(4)], font, f => f);
      card("tray_meter", [["none", ...lines], radial], meter, m => digits(font, m));
    } else if (type === "device") {
      card("tray_meter", [[...lines, "ring"], ["glyph", "arc"]], key.slice(5), m => "buds_" + m);
    } else if (type === "battery") {
      card("tray_battery_style", [batteries], key, v => v);
    } else if (type === "radial") {
      card("tray_radial_style", [radial], key, v => v);
    }
    $("#tray-types b").textContent = "0" + (options.childElementCount + 1);
    for (const name of types) {
      if (single && name === "dual_bars") continue;
      const text = T("tray_" + name);
      const b = button(name, text, type === name);
      const well = document.createElement("span"), label = document.createElement("span");
      well.className = "ic";
      well.append(sample(defaults[name]));
      label.className = "mono";
      label.textContent = text;
      b.append(well, label);
      b.onclick = () => select(name);
      selector.append(b);
    }
    if (focus) dialog.querySelector('[data-choice="' + focus + '"]')?.focus({ preventScroll: true });
  }

  function sync(saved, isSingle, battery) {
    const changed = single !== isSingle;
    single = isSingle;
    lastBattery = battery.left || battery.right || battery.single ? JSON.stringify(battery) : "";
    let key = samples.includes(saved) ? saved : defaults.radial;
    if (changed) {
      // A remembered split meter must not reappear when switching tabs.
      if (choices.digits.endsWith("_dual")) choices.digits = choices.digits.slice(0, -5);
      if (choices.device === "buds_dual") choices.device = "buds_underline";
    }
    if (single && (key === "dual_bars" || key.endsWith("_dual"))) key = defaults.radial;
    if (changed || (!pending && key !== choices[type]) || lastLang !== lang) {
      if (changed || !pending) { type = family(key); choices[type] = key; }
      draw();
    } else updatePreview();
    $("#tray-open").disabled = false;
  }

  $("#tray-open").onclick = () => { dialog.showModal(); draw(); };
  $("#tray-back").onclick = () => dialog.close();
  $("#tray-theme").onclick = () => setTheme(theme === "oled" ? "light" : "oled");
  $("#tray-reset").onclick = () => { choices = { ...defaults }; select("radial"); };
  dialog.onclick = e => {
    if (e.target === dialog && e.clientY < dialog.getBoundingClientRect().top) dialog.close();
  };
  return { sync, updatePreview };
}
