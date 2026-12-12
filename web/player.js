const clock = t => Number.isFinite(t) ? Math.floor(t/60)+":"+String(Math.floor(t%60)).padStart(2,"0") : "–:––";

export function setupPlayer({$,send,notify,icon,isBusy}) {
  let expanded=false,view=null,historyView=null,serial=0,transferring=false;
  function expand(on){
    expanded=on;
    document.body.classList.toggle("nowPlaying",on);
    $("#collapseMusic").hidden=!on;
    $("#expandMusic").hidden=on;
    $(".music").hidden=!on && page!==0;
    paint();
    window.dispatchEvent(new Event("playerresize"));
  }
  $("#expandMusic").innerHTML=icon(20);
  $("#expandMusic").onclick=$("#bigPlayer").onclick=$("#miniTitle").onclick=()=>expand(true);
  $("#collapseMusic").onclick=()=>expand(false);
  $(".art").onclick=()=>expand(!expanded);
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
    const preview = !remote && !!(state?.spotify && api?.title && (page===1 || expanded || !state.media?.title));
    const media = (remote || preview ? api : state?.media) || {};
    const available = !transferring && !preview && !!media.available;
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
    $("#mode").textContent=!state?"Conecte o PC para ouvir.":!state.spotify?"Para navegar pelas playlists e escolher uma saída, autorize o Spotify Premium no painel do PC. O player do Windows continua disponível.":transferring?"Conectando à saída…":remote?"Saída confirmada · "+api.device:"Escolha uma saída para controlar o Spotify.";
    $("#advanced").hidden=$("#devices").hidden=!state?.spotify;
    $("#nowOptions").hidden=!expanded||!state?.spotify;
    $("#chooseOutput").textContent=remote?api.device:"Escolher saída";
    $("#devices").textContent=remote?"Trocar saída":"Escolher saída";
    if(view)for(const row of $("#results").children)row.classList.toggle("currentSong",row.dataset.uri===api?.uri);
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
        if(action==="play"&&value)expand(true);
        nextCheck=0;
        setTimeout(refresh,700);
        if (action==="transfer") setTimeout(()=>{
          if (api && !api.confirmed && nextCheck<Date.now()+10000) refresh();
        },3000);
      }
    } catch(err) { notify(err.message); }
  }
  async function idle(){
    for(let n=0;n<50 && isBusy();n++)await new Promise(r=>setTimeout(r,100));
    if(!state?.spotify)throw Error("Reconecte o Spotify no PC.");
  }
  async function outputs(){
    const box=$("#deviceList"),dialog=$("#outputs");
    if(!dialog.open)dialog.showModal();
    box.textContent="Procurando dispositivos…";$("#reloadOutputs").disabled=true;
    try{
      await idle();
      const rows=await web("devices");
      box.textContent=rows.length?"":"Abra o Spotify em um dispositivo e atualize a lista.";
      for(const d of rows){
        const b=document.createElement("button");
        b.textContent=(d.name||d.type)+(d.active?" · ativo":"");
        b.onclick=async()=>{
          if(!confirm("Ouvir em "+d.name+"? Se houver música tocando, ela será transferida."))return;
          dialog.close();transferring=true;paint();
          try{
            await idle();
            await web("transfer",{id:d.id,confirm:true});
            api=null;
            for(const delay of [600,1200,2200]){
              await new Promise(r=>setTimeout(r,delay));
              await idle();await refresh();
              if(api?.confirmed && api.deviceId===d.id)break;
            }
            if(!api?.confirmed)notify("Saída ainda não confirmada. Abra o Spotify no dispositivo.");
          }catch(e){notify(e.message)}
          finally{transferring=false;paint()}
        };
        box.append(b);
      }
    }catch(e){box.textContent=e.message}
    finally{$("#reloadOutputs").disabled=false}
  }
  function playSelection(value){
    if(transferring)return;
    if(!api?.confirmed){notify("Confirme a saída e toque na faixa novamente.");return outputs()}
    command("play",value);
  }
  function drawLibrary(){
    const box=$("#results");
    box.replaceChildren();box.classList.toggle("albums",view.action==="playlists");
    $("#collectionTitle").textContent=view.title;
    $("#returnLists").hidden=view.action!=="tracks";
    $("#playListAll").hidden=view.action!=="tracks";
    $("#moreTracks").hidden=view.next==null;
    $("#resultNote").textContent=view.rows.length?"":"Nenhuma faixa ou playlist disponível.";
    for(const item of view.rows){
      const b=document.createElement("button");
      b.dataset.uri=item.uri;
      b.classList.toggle("currentSong",item.uri===api?.uri);
      const art=document.createElement("span");art.className="thumb";art.innerHTML=icon(1);
      if(item.cover){
        const img=new Image();img.alt="";img.loading="lazy";img.referrerPolicy="no-referrer";
        img.onerror=()=>art.innerHTML=icon(1);img.src=item.cover;art.replaceChildren(img)
      }
      const info=document.createElement("span"),name=document.createElement("b"),artist=document.createElement("small");
      name.textContent=item.title||"Sem título";artist.textContent=item.artist||"Spotify";info.append(name,artist);
      b.append(art,info);
      if(view.action==="playlists"){
        b.onclick=()=>{historyView={...view,scroll:$("#library").scrollTop};browse("tracks",item.uri,item.title)};
      }else{
        const length=document.createElement("small");length.textContent=clock(item.duration);b.append(length);
        b.onclick=()=>playSelection(view.action==="tracks"?{playlist:view.query,position:item.position}:item.uri);
      }
      box.append(b);
    }
  }
  async function browse(action,query,title,more=false){
    const turn=++serial;
    if(!more){
      view={action,query,title,rows:[],next:null};drawLibrary();$("#library").scrollTop=0;
    }
    $("#resultNote").textContent="Carregando…";$("#moreTracks").disabled=true;
    try{
      await idle();if(turn!==serial)return;
      const data=await web(action,action==="search"?query:{playlist:query,offset:view.next||0});
      if(turn!==serial)return;
      view.rows.push(...(Array.isArray(data)?data:data.rows));view.next=data.next??null;
      drawLibrary();
    }catch(e){if(turn===serial)$("#resultNote").textContent=e.message}
    finally{if(turn===serial)$("#moreTracks").disabled=false}
  }
  $("#devices").onclick=$("#chooseOutput").onclick=$("#reloadOutputs").onclick=outputs;
  $("#playlists").onclick=()=>browse("playlists",null,"Minhas playlists");
  $("#moreTracks").onclick=()=>browse(view.action,view.query,view.title,true);
  $("#playListAll").onclick=()=>playSelection(view.query);
  $("#returnLists").onclick=()=>{
    if(!historyView)return;
    serial++;view=historyView;historyView=null;drawLibrary();
    $("#moreTracks").disabled=false;$("#library").scrollTop=view.scroll;
  };
  $("#search").onsubmit=e=>{
    e.preventDefault();const q=e.target.elements[0].value.trim();
    if(q)browse("search",q,"Resultados para “"+q+"”")
  };

  $("#save").innerHTML = icon(16);
  $("#save").onclick = () => command("save",api.uri);
  $("#shuffle").onclick = () => command("shuffle",!api.shuffle);
  $("#repeat").onclick = () => command("repeat",({off:"context",context:"track",track:"off"})[api.repeat] || "context");
  volume.onchange = () => command("volume",+volume.value);
  progress.oninput = () => progress.previousElementSibling.textContent = clock(+progress.value);
  return (current,index) => {
    state = current;
    page = index;
    if(!document.body.classList.contains("nowPlaying")&&expanded)expand(false);
    if(!state?.spotify && view){view=null;historyView=null;serial++;$("#results").replaceChildren();$("#moreTracks").hidden=true;$("#deviceList").replaceChildren()}
    if (!state?.spotify) { api=null; nextCheck=0; }
    else if (Date.now()>=nextCheck && (expanded || page===1 || api?.confirmed || (page===0 && !state.media?.title))) refresh();
    paint();
  };
}
