export function safeURL(raw) {
  const text = raw.trim();
  if (!/^https:\/\/[^/\s\\]/i.test(text)) throw Error("Use um endereço completo com https://");
  const url = new URL(text);
  if (url.username || url.password) throw Error("Use um endereço sem credenciais.");
  return url.href;
}

export function videoSource(raw, site = "") {
  const url = new URL(safeURL(raw));
  if (site) {
    if (url.origin !== new URL(safeURL(site)).origin) throw Error("Use o mesmo domínio do catálogo configurado.");
    return url.href;
  }
  let id;
  const parts = url.pathname.split("/");
  if (url.hostname === "youtu.be") id = parts[1];
  else if (/^((www|m|music)\.)?youtube\.com$/.test(url.hostname)) {
    id = parts[1] === "watch" ? url.searchParams.get("v") :
      ["live","shorts","embed"].includes(parts[1]) ? parts[2] : "";
  }
  if (!id || !/^[a-zA-Z0-9_-]{11}$/.test(id)) throw Error("Cole o link de um vídeo do YouTube.");
  return "https://www.youtube-nocookie.com/embed/" + id;
}

export function setupSites({$, read, save, notify, icon}) {
  const links = read("links", []);
  let edit = -1, only = false;
  const form = $("#bookmark"), config = $("#configure"), watch = $("#watch");
  const reset = () => {
    edit = -1;
    form.reset();
    form.querySelector("button").textContent = "Adicionar";
    $("#cancelEdit").hidden = true;
  };
  function render() {
    const list = $("#links");
    list.replaceChildren();
    links.forEach(({name,url}, index) => {
      const row = document.createElement("div");
      row.className = "row";
      const link = document.createElement("a");
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      link.href = safeURL(url);
      link.textContent = name + " ↗";
      row.append(link);
      function add(label, glyph, click, disabled = false) {
        const button = document.createElement("button");
        button.setAttribute("aria-label", label + " " + name);
        button.innerHTML = icon(glyph);
        button.disabled = disabled;
        button.onclick = click;
        row.append(button);
      }
      function move(to) {
        const [item] = links.splice(index, 1);
        if (to !== null) links.splice(to, 0, item);
        save("links",links);
        reset();
        render();
      }
      add("Subir",25,() => move(index-1), !index);
      add("Descer",26,() => move(index+1), index === links.length-1);
      add("Editar",23,() => {
        edit = index;
        form.elements[0].value = name;
        form.elements[1].value = url;
        form.querySelector("button").textContent = "Salvar";
        $("#cancelEdit").hidden = false;
        form.elements[0].focus();
      });
      add("Remover",21,() => { if (confirm("Remover " + name + "?")) move(null); });
      list.append(row);
    });
  }
  render();
  $("#cancelEdit").onclick = reset;
  form.onsubmit = e => {
    e.preventDefault();
    try {
      const name = form.elements[0].value.trim();
      if (!name) throw Error("Informe o nome do site.");
      links[edit < 0 ? links.length : edit] = {name, url:safeURL(form.elements[1].value)};
      save("links",links);
      reset();
      render();
    } catch (error) { notify(error.message); }
  };
  document.addEventListener("click", e => {
    const link = e.target.closest("a[href]");
    if (link && !confirm("Abrir " + link.host + " fora do painel, neste iPad?")) e.preventDefault();
  });
  config.onsubmit = e => {
    e.preventDefault();
    try {
      save("onlyflix",safeURL(config.elements[0].value));
      show(3);
    } catch (error) { notify(error.message); }
  };
  watch.onsubmit = e => {
    e.preventDefault();
    const frame = $("#frame");
    frame.replaceChildren();
    $("#direct").hidden = true;
    try {
      const href = safeURL(watch.elements[0].value);
      const src = videoSource(href,only ? read("onlyflix","") : "");
      $("#direct").href = href;
      $("#direct").hidden = false;
      const player = document.createElement("iframe");
      player.title = "Vídeo no iPad";
      if (!only) player.referrerPolicy = "strict-origin";
      player.allow = "fullscreen; encrypted-media; picture-in-picture";
      player.sandbox = "allow-scripts allow-same-origin allow-presentation";
      if (new URL(src).origin === location.origin) throw Error("Escolha um site externo.");
      player.src = src;
      frame.append(player);
      player.scrollIntoView({block:"nearest"});
    } catch (error) { notify(error.message); }
  };
  function show(page) {
    $("#frame").replaceChildren();
    if (![2,3].includes(page)) return;
    only = page === 3;
    config.hidden = !only;
    watch.reset();
    $("#direct").hidden = true;
    $("#video h2").textContent = only ? "OnlyFlix" : "YouTube";
    const home = only ? read("onlyflix","") : "https://www.youtube.com/";
    config.elements[0].value = only ? home : "";
    $("#catalog").hidden = watch.hidden = !home;
    if (home) $("#catalog").href = safeURL(home);
  }
  show.refreshLinks=()=>{links.splice(0,links.length,...read("links",[]));render()};
  return show;
}
