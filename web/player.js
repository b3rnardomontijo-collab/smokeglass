const clock = t => Number.isFinite(t) ? Math.floor(t/60)+":"+String(Math.floor(t%60)).padStart(2,"0") : "–:––";

export function setupPlayer({$,send,notify,icon,isBusy}) {
  const progress = $(".progress input"), volume = $("#spotifyVolume input");
  let state, api, nextCheck = 0, polling = false, artwork, page;
  const controls = [...document.querySelectorAll(".controls")].map(group =>
    ["Anterior","Reproduzir","Próxima"].map((label,i) => {
      const b = document.createElement("button");
      b.setAttribute("aria-label", label);
      if (i===1) b.className = "play";
      group.append(b);
      return b;
    }));
  const web = (action,value) => send("spotify."+action,value);
  function paint() {
    const remote = !!(api?.confirmed && state?.spotify);
    const preview = !remote && !!(state?.spotify && api?.title && !state.media?.title);
    const media = (remote || preview ? api : state?.media) || {};
    const available = !preview && !!media.available;
    const supports = action => available && ((remote && !media.controls) || media.controls?.includes(action));
    const title = media.title || "Spotify";
    const artist = media.artist || (state ? "Abra o Spotifast ou o Spotify no PC" : "Conecte o PC para ouvir");
    $(".title strong").textContent = title;
    $(".title small").textContent = artist;
    $("#mini span").textContent = title+" · "+artist;
    $("#destination").innerHTML = icon(6);
    $("#destination").append(document.createTextNode(preview ? (media.device || "Spotify") + " · só leitura" : media.device || state?.outputName || (state ? "Windows" : "Sem conexão")));
    if (artwork !== (media.cover || "")) {
      artwork = media.cover || "";
      const art = $(".art");
      art.innerHTML = icon(1);
      if (/^(data:image\/|https:\/\/)/.test(artwork)) {
        const img = new Image();
        img.alt = "";
        img.onerror = () => { if (art.contains(img)) art.innerHTML = icon(1); };
        img.src = artwork;
        art.replaceChildren(img);
      }
    }
    for (const group of controls) group.forEach((b,i) => {
      const action = ["prev",media.playing?"pause":"play","next"][i];
      b.disabled = !supports(action);
      b.innerHTML = icon([12,media.playing?13:15,14][i]);
      if (i===1) b.setAttribute("aria-label",media.playing?"Pausar":"Reproduzir");
      b.onclick = () => command(action,null,remote);
    });
    if (!progress.matches(":active")) {
      progress.disabled = !supports("seek") || !media.duration;
      progress.max = media.duration || 1;
      progress.value = media.position || 0;
      progress.style.setProperty("--v",progress.value / progress.max * 100 + "%");
      progress.previousElementSibling.textContent = clock(media.duration ? media.position : null);
      progress.nextElementSibling.textContent = clock(media.duration || null);
      progress.onchange = () => command("seek",+progress.value,remote);
    }
    $("#mode").textContent = !state ? "Conecte o PC para controlar a música." : !state.spotify ?
      "Modo básico do Windows. Para buscar músicas e acessar playlists, autorize o Spotify Premium no PC." :
      remote ? "Destino confirmado • " + api.device : "Confirme o PC antes de controlar a reprodução pela conta.";
    $("#advanced").hidden = !state?.spotify;
    $("#save").hidden = !remote || !api.uri?.startsWith("spotify:track:");
    $("#shuffle").hidden = !remote || !supports("shuffle");
    $("#repeat").hidden = !remote || !supports("repeat");
    $("#spotifyVolume").hidden = !remote || api.volume == null;
    if (remote) {
      $("#shuffle").setAttribute("aria-pressed",!!api.shuffle);
      $("#repeat").textContent = "Repetir • " + ({off:"não",context:"lista",track:"faixa"}[api.repeat] || "não");
      if (!volume.matches(":active")) {
        volume.value = api.volume || 0;
        volume.style.setProperty("--v",volume.value+"%");
      }
    }
  }
  async function refresh() {
    if (polling || document.hidden || !state?.spotify || isBusy()) return;
    polling = true;
    nextCheck = Date.now()+10000;
    try { api = await web("status"); }
    catch (err) {
      api = null;
      nextCheck = Date.now()+60000;
      if (page === 1 && state) notify(err.message);
    }
    finally { polling=false; paint(); }
  }
  async function command(action,value,remote=true) {
    try {
      if (!remote) return await send(action,value);
      await web(action,value);
      if (action === "save") notify("Música salva.");
      else {
        nextCheck=0;
        setTimeout(refresh,700);
        if (action==="transfer") setTimeout(()=>{
          if (api && !api.confirmed && nextCheck<Date.now()+10000) refresh();
        },3000);
      }
    } catch(err) { notify(err.message); }
  }
  async function list(action,query) {
    const box = action === "devices" ? $("#deviceList") : $("#results");
    box.textContent = "Buscando…";
    try {
      const rows = await web(action,query);
      box.textContent = rows.length ? "" : "Nenhum resultado.";
      for (const item of rows) {
        const b = document.createElement("button");
        if (action === "devices") {
          b.textContent = item.name;
          b.onclick = () => {
            if (confirm(item.name + " é o seu PC? Transferir a reprodução para esse computador?")) {
              command("transfer",{id:item.id,confirm:true});
              box.replaceChildren();
            }
          };
        } else {
          b.textContent = [item.title,item.artist].filter(Boolean).join(" · ");
          b.onclick = () => api?.confirmed ? command("play",item.uri) : notify("Escolha e confirme o PC primeiro.");
        }
        box.append(b);
      }
    } catch(err) { box.textContent = err.message; }
  }
  $("#devices").onclick = () => list("devices");
  $("#playlists").onclick = () => list("playlists");
  $("#search").onsubmit = e => { e.preventDefault(); list("search",e.target.elements[0].value.trim()); };
  $("#save").innerHTML = icon(16);
  $("#save").onclick = () => command("save",api.uri);
  $("#shuffle").onclick = () => command("shuffle",!api.shuffle);
  $("#repeat").onclick = () => command("repeat",({off:"context",context:"track",track:"off"})[api.repeat] || "context");
  volume.onchange = () => command("volume",+volume.value);
  progress.oninput = () => progress.previousElementSibling.textContent = clock(+progress.value);
  return (current,index) => {
    state = current;
    page = index;
    if (!state?.spotify) { api=null; nextCheck=0; }
    else if (Date.now()>=nextCheck && (page===1 || api?.confirmed || (page===0 && !state.media?.title))) refresh();
    paint();
  };
}
