import {icon,glyphSets,glyphNames} from "./icons.js";
import {glass} from "./glass.js";
import {Connection} from "./connection.js";
import {setupSites} from "./sites.js";
import {setupPlayer} from "./player.js";

const $ = s => document.querySelector(s);
const tabs = ["Início","Spotify","YouTube","OnlyFlix","Sites","Ferramentas"];
const base = ["mic","mute","discord","capture","notes","desktop"].map((action,i) => ({
  name:["Microfone","Fone","Discord","Captura","Notas","Área de trabalho"][i], glyph:5+i, action
}));
const songsActions = [
  {action:"play",name:"Reproduzir Spotify",glyph:15},
  {action:"pause",name:"Pausar Spotify",glyph:13},
  {action:"prev",name:"Faixa anterior",glyph:12},
  {action:"next",name:"Próxima faixa",glyph:14}
];
const changesFocus = id => ["discord","notes","desktop"].includes(id) || id.startsWith("custom:");
let toast;
function notify(text) {
  const box = $("#notice");
  const target = $("dialog[open]") || document.body;
  target.append(box);
  box.hidden = false;
  box.textContent = text;
  clearTimeout(toast);
  toast = setTimeout(() => box.hidden = true, 4200);
}
function read(key, fallback) {
  try { return JSON.parse(localStorage.getItem("sg-" + key)) ?? fallback; }
  catch { return fallback; }
}
const desktop=location.hostname==="127.0.0.1" && /^#[a-f0-9]{64}$/.test(location.hash);
const shared=["profiles","theme","solid","links","onlyflix","library","wallpaper","shade"];
const dirty=new Set(read("dirty",[]));
let live=false,busy=false,revision=read("rev",null),deferSync;
function save(key, data) {
  if (live && shared.includes(key) && !fits(key,data)) return false;
  try { localStorage.setItem("sg-" + key, JSON.stringify(data));
    if(live && shared.includes(key) && location.protocol!=="file:"){
      dirty.add(key);save("dirty",[...dirty]);
      clearTimeout(deferSync);deferSync=setTimeout(exchange,250);
    }
  }
  catch { notify("Sem espaço para salvar. Remova uma imagem e tente novamente.");return false }
  return true;
}

const prefs = read("profiles", {active:0, profiles:[{name:"Perfil de jogos", keys:base.slice()}]});
const profile = () => prefs.profiles[prefs.active];
let state = null, token = read("token",""), page = 0, latency = "";
// Identificadores estáveis preservam vínculos ao renomear ou excluir um perfil.
const newId = () => crypto.randomUUID?.() || Array.from(crypto.getRandomValues(new Uint32Array(4))).join("-");
for (const p of prefs.profiles) p.id ||= newId();
const historyIds = [];
const findProfile = id => prefs.profiles.findIndex(p=>p.id===id);
let lastApp = "";
function switchProfile(index, remember=false) {
  if (index < 0 || index === prefs.active) return;
  if (remember) historyIds.push(profile().id);
  else historyIds.length=0;
  prefs.active = index;
  persist();
}
$("#back").onclick = () => {
  const i = findProfile(historyIds.pop());
  if (i>=0) prefs.active=i;
  persist();
};
function followApp() {
  const exe = state?.foreground?.trim().toLowerCase();
  $("#useCurrent").disabled = !exe;
  if (!exe || exe===lastApp || $("dialog[open]")) return;
  lastApp=exe;
  switchProfile(prefs.profiles.findIndex(p=>p.app===exe));
}
$("#useCurrent").onclick = () => $("#foreground").value = state?.foreground || "";
$("#unlink").onclick = () => { delete profile().app; persist(); };
$("#saveApp").onclick = () => {
  const app = $("#foreground").value.trim().toLowerCase();
  if (!app.endsWith(".exe") || /[/:\\]/.test(app)) return notify("Informe só o nome do programa com .exe.");
  if (prefs.profiles.some(p=>p!==profile() && p.app===app)) return notify("Esse programa já está ligado a outro perfil.");
  profile().app=app;
  persist();
};
const theme = $("#theme");
theme.value = read("theme","smoke");
document.body.dataset.theme = theme.value;
theme.onchange=()=>save("theme",document.body.dataset.theme=theme.value);

let ticking;
function countdown(key) {
  const n=Math.ceil((key.until-Date.now())/1000);
  return Math.floor(n/60)+":"+String(n%60).padStart(2,"0");
}
function tick() {
  clearTimeout(ticking);
  let running=false, changed=false;
  for (const p of prefs.profiles) for (const key of p.keys) {
    if (!key.until) continue;
    if (key.until>Date.now()) running=true;
    else {
      delete key.until;
      notify("Tempo esgotado • "+key.name);
      changed=true;
    }
  }
  if (changed) save("profiles",prefs);
  renderKeys();
  if (running) ticking=setTimeout(tick,1000);
}
function drawGlyph(el,n) {
  el.replaceChildren();
  if (typeof n==="number") el.innerHTML=icon(n);
  else if (n.startsWith("data:image/")) {
    const img=new Image();
    img.alt="";
    img.src=n;
    el.append(img);
  } else {
    const keycap=document.createElement("strong");
    keycap.textContent=n;
    el.append(keycap);
  }
}
const conn = new Connection({
  update(next) {
    const first=!state;
    state=next;finishKey();followApp();sync();
    if(live && next && (first || dirty.size || next.layoutRev!==revision)) exchange();
  },
  revoked() {
    save("token",token = "");
    sync();
    notify("Acesso revogado. Conecte o PC de novo.");
  }
});
const send = (action,value) => conn.send(action,value);
async function perform(action,value) {
  const before = performance.now();
  try {
    await send(action,value);
    latency = "Último comando confirmado em " + Math.round(performance.now()-before) + " ms.";
    if (action === "capture") notify("Captura enviada ao Windows.");
    syncAudio();
  } catch (err) { notify(err.message); }
}
const showVideo = setupSites({$,read,save,notify,icon});
window.addEventListener("playerresize",glass);
const updatePlayer = setupPlayer({$,send,notify,icon,isBusy:()=>conn.pending.size>0});
const elements = tabs.map((name,i) => {
  const b = document.createElement("button");
  b.innerHTML = icon(i) + name;
  b.onclick = () => navigate(i);
  $("nav").append(b);
  return b;
});
function navigate(index) {
  page = index;
  document.body.classList.remove("nowPlaying");
  document.body.dataset.tab = index;
  elements.forEach((b,i) => {
    b.classList.toggle("active",i===index);
    b.setAttribute("aria-current",i===index ? "page" : "false");
  });
  $("#deck").hidden = page !== 0;
  $("#library").hidden = page !== 1;
  $(".music").hidden = page !== 0;
  $("#video").hidden = ![2,3].includes(page);
  $("#sites").hidden = page !== 4;
  $("#tools").hidden = page !== 5;
  $("#mini").hidden = page === 0;
  $("article").classList.toggle("local",page>0);
  showVideo(index);
  updatePlayer(state,page);
  glass();
}
function syncAudio() {
  const inputs = state?.inputs || [];
  const input = $("#input");
  const options = inputs.map(i => new Option(i.name,i.id));
  if (!inputs.some(i => i.id === state?.micId)) options.unshift(new Option("Escolha uma entrada",""));
  const signature = JSON.stringify([inputs,state?.micId]);
  if (input.dataset.signature !== signature) {
    input.dataset.signature = signature;
    input.replaceChildren(...options);
    input.value = state?.micId || "";
    if (!input.value) input.selectedIndex = 0;
  }
  input.disabled = !inputs.length;
  $("#audio").textContent = state ? "Saída do Windows • " + (state.outputName || "indisponível") + ". " + latency : "";
}
function sync() {
  document.body.classList.toggle("online",!!state);
  $("#status span").textContent = state ? "PC" : token ? "Sem conexão" : "Conectar PC";
  $("#pair").hidden = !!token;
  $("#forget").hidden = !token;
  $("#instructions").textContent = state ? "PC conectado." : token ? "Tentando reconectar ao PC. Os favoritos continuam disponíveis." : "Digite o código temporário exibido no PC e aprove a conexão no Windows.";
  syncAudio();
  if(desktop){
    $("#status span").textContent="Editor do PC";
    $("#pair").hidden=$("#forget").hidden=true;
    $("#instructions").textContent="Clique nas teclas para editar. As alterações são sincronizadas com o dispositivo.";
  }
  $("#propose").hidden=desktop||!state;
  renderKeys();
  const volume = $("#volume");
  volume.disabled = state?.volume == null;
  if (!volume.matches(":active")) {
    volume.value = state?.volume || 0;
    $("output").textContent = volume.disabled ? "—" : volume.value + "%";
    fill(volume);
  }
  $("#mute").disabled = state?.muted == null;
  $("#mute").innerHTML = icon(state?.muted ? 22 : 11);
  $("#mute").setAttribute("aria-label", state?.muted ? "Restaurar saída" : "Silenciar saída");
  updatePlayer(state,page);
}
function fill(el) {
  el.style.setProperty("--v", (el.value / (+el.max || 100))*100+"%");
}
document.addEventListener("input",e => { if (e.target.type === "range") fill(e.target); });
$("#volume").oninput = e => $("output").textContent = e.target.value + "%";
$("#volume").onchange = e => perform("volume", +e.target.value);
$("#mute").onclick = () => perform("mute");
$("#input").onchange = e => {
  if (e.target.value) {
    if(desktop)layoutPost({op:"input",value:e.target.value}).then(r=>r.json()).then(d=>d.error?notify(d.error):exchange()).catch(()=>notify("Não foi possível alterar o microfone."));
    else perform("input", e.target.value);
    e.target.value = state?.micId || "";
  }
};

const buttons = base.map(() => {
  const b = document.createElement("button");
  $(".keys").append(b);
  return b;
});
function renderKeys() {
  $("#profile strong").textContent = profile().name;
  profile().keys.forEach((key, i) => {
    const {action,name,glyph}=key;
    const b = buttons[i], [id, value] = action.split(":");
    const custom=id==="custom" && state?.custom?.find(a=>a.id===value);
    b.classList.toggle("activated",!!custom?.active);
    if (custom?.toggle) b.setAttribute("aria-pressed",!!custom.active);
    else b.removeAttribute("aria-pressed");
    const muted = id === "mic" ? state?.micMuted : id === "mute" ? state?.muted : false;
    const reason = id==="timer"  ? "" : id==="folder" ? (findProfile(value)<0 ? "Pasta removida" : "") : !state ? "PC desconectado"
      : id === "mic" && muted == null ? "Escolha a entrada"
      : id === "mute" && muted == null ? "Sem saída"
      : id === "discord" && state.discordAvailable === false ? "Não instalado"
      : id === "custom" && !custom ? "Indisponível"
      : songsActions.some(a=>a.action===id) && !state.media?.controls?.includes(id) ? "Sem controle" : "";
    b.disabled = !desktop && !!reason;
    b.classList.toggle("on", !!muted);
    const caption = id==="timer" ? (key.until ? countdown(key) : key.seconds+" s") : id==="folder" ? (reason || "Pasta") : muted ? "Silenciado" : reason && state ? reason :
      custom?.toggle ? (custom.active ? "Ativo · foco" : "Inativo · foco") : changesFocus(action) ? (id === "custom" ? "Pode mudar o foco" : "Muda o foco") : "";
    b.title = reason || (id === "mic" ? state.micName : caption);
    if (b.dataset.key !== JSON.stringify([glyph,name,caption,muted])) {
      b.dataset.key = JSON.stringify([glyph,name,caption,muted]);
      drawGlyph(b,muted ? (id==="mic"?18:22) : glyph);
      const span = document.createElement("span");
      span.textContent = name;
      b.append(span);
      if (caption) {
        const sub = document.createElement("small");
        sub.textContent = caption;
        b.append(sub);
      }
    }
    b.onclick = () => {
      if (id==="folder") return switchProfile(findProfile(value),true);
      if (id==="timer") {
        if (key.until) delete key.until;
        else key.until=Date.now()+key.seconds*1000;
        save("profiles",prefs);
        return tick();
      }
      perform(id,value);
    };
  });
}
function persist() {
  if(!save("profiles",prefs)){
    Object.assign(prefs,read("profiles",prefs));refreshProfiles();return false;
  }
  refreshProfiles();return true;
}
function refreshProfiles(){
  $("#profiles").replaceChildren(...prefs.profiles.map((p,i)=>new Option(p.name,i)));
  $("#profiles").selectedIndex = prefs.active;
  $("#back").hidden=!historyIds.length;
  $("#foreground").value=profile().app || "";
  $("#linked").textContent=profile().app ? "Ativação automática • "+profile().app : "Ativação manual";
  $("#unlink").hidden=!profile().app;
  $("#remove").disabled = prefs.profiles.length===1;
  renderKeys();
}
$("#profiles").onchange = e => { switchProfile(e.target.selectedIndex); };
$("#create").onclick = () => {
  const name = prompt("Nome do perfil")?.trim().slice(0,30);
  if (!name) return;
  historyIds.length=0;
  prefs.active = prefs.profiles.push({name,id:newId(),keys:base.slice()}) - 1;
  persist();
};
$("#rename").onclick = () => {
  const name = prompt("Nome do perfil",profile().name)?.trim().slice(0,30);
  if (name) { profile().name = name; persist(); }
};
$("#remove").onclick = () => {
  if (!confirm("Excluir o perfil " + profile().name + "?")) return;
  historyIds.length=0;
  prefs.profiles.splice(prefs.active,1);
  prefs.active = 0;
  persist();
};
const recipes=[];
function addRecipes(group,rows){
  for(const [glyph,name,command="",kind="shortcut",query=""] of rows)
    recipes.push({glyph,name,command,kind,query,group,action:"new:"+recipes.length});
}
addRecipes("Aplicativos",[
 [24,"Abrir aplicativo","","app"],[21,"Fechar aplicativo","","close"],[20,"Trazer janela para frente","","focus"],
 [27,"Abrir arquivo ou pasta","","file"],[4,"Abrir site no PC","https://","url"],
 [39,"Minecraft","","app","Minecraft"],[40,"Forza Horizon 6","","app","Forza"],
 [41,"Fortnite","","app","Fortnite"],[42,"Roblox","","app","Roblox"]
]);
addRecipes("Personalizar",[
 [0,"Atalho de teclado","ctrl+shift+k"],[16,"Sequência de ações","ctrl+c\ndelay:250\nctrl+v","macro"],
 [17,"Alternar dois atalhos","ctrl+shift+1","toggle"],[9,"Digitar texto","","text"],
 [4,"Webhook HTTPS","https://","get"]
]);
addRecipes("Sistema",[
 [19,"Ajustes do Windows","win+i"],[0,"Visão de tarefas","win+tab"],[20,"Maximizar","win+up"],[26,"Minimizar","win+down"],
 [21,"Fechar janela","alt+f4"],[16,"Nova aba","ctrl+t"],[17,"Confirmar","enter"],
 [27,"Explorador de arquivos","win+e"],[25,"Subir uma pasta","alt+up"],[26,"Downloads","ctrl+j"],
 [30,"Capturar região","win+shift+s"],[23,"Anotar captura","win+shift+s"],[29,"Câmera do Windows","open:ms-settings:privacy-webcam"],
 [36,"Segurança do Windows","open:ms-settings:windowsdefender"],[38,"Gerenciador de tarefas","ctrl+shift+escape"],
 [19,"Bluetooth","open:ms-settings:bluetooth"],[19,"Wi-Fi","open:ms-settings:network-wifi"],
 [19,"Notificações","win+n"],[10,"Projetar tela","win+p"],[7,"Alternar janela","alt+tab"],
 [33,"Mixer de volume","open:ms-settings:apps-volume"],[34,"Xbox Game Bar","win+g"],[35,"Capturar clipe","win+alt+g"],
 [37,"Abrir Xbox","","app","Xbox"],[31,"Gravar ou parar • Game Bar","win+alt+r"]
]);
addRecipes("Mídia",[
 [1,"Reproduzir ou pausar","playpause"],[13,"Parar mídia","stop"],[12,"Faixa anterior do sistema","prev"],
 [14,"Próxima faixa do sistema","next"],[11,"Aumentar volume","volumeup"],[26,"Diminuir volume","volumedown"],
 [22,"Silenciar ou restaurar","mute"],[2,"YouTube","https://www.youtube.com/","url"],[3,"Cinema • abrir site","https://","url"],
 [1,"Abrir Spotify","","app","Spotify"],[2,"Tela cheia no navegador","f11"],[15,"Avançar no YouTube","l"],[12,"Voltar no YouTube","j"]
]);
addRecipes("Edição",[
 [32,"Recortar","ctrl+x"],[9,"Copiar","ctrl+c"],[9,"Colar","ctrl+v"],[9,"Colar e enviar","ctrl+v\nenter","macro"],
 [9,"Selecionar tudo","ctrl+a"],[9,"Salvar","ctrl+s"],[9,"Desfazer","ctrl+z"],[9,"Refazer","ctrl+y"],
 [32,"Dividir • Premiere","ctrl+k"],[32,"Dividir • Resolve","ctrl+b"],[25,"Exportar • Premiere","ctrl+m"],
 [26,"Importar","ctrl+i"],[23,"Marcador","m"],[32,"Excluir e fechar espaço","shift+delete"],[30,"Abrir imagem","","file"]
]);
addRecipes("Transmissão e chamadas",[
 [18,"Discord • microfone","ctrl+shift+m"],[6,"Discord • fone","ctrl+shift+d"],
 [29,"Zoom • câmera","alt+v"],[5,"Zoom • microfone","alt+a"],[7,"Zoom • chat","alt+h"],
 [31,"OBS • gravar ou parar","ctrl+shift+f9"],[2,"OBS • iniciar transmissão","ctrl+shift+f10"],
 [13,"OBS • encerrar transmissão","ctrl+shift+f11"],[30,"OBS • trocar cena","ctrl+shift+f8"],
 [29,"OBS • câmera","ctrl+shift+f7"],[18,"OBS • microfone","ctrl+shift+f6"],
 [30,"OBS • mostrar ou ocultar fonte","ctrl+shift+f5"],[28,"OBS • intervalo","ctrl+shift+f4"],[37,"OBS • salvar replay","ctrl+shift+f3"]
]);
addRecipes("Teclas",glyphSets.slice(4).flat().map(s=>[s,"Tecla "+s,s.toLowerCase()]));
const fold=s=>s.normalize("NFD").replace(/[\u0300-\u036f]/g,"").toLowerCase();
let installed=null,loadingApps=false;
const chosen=()=>actions?.find(a=>a.action===$("#action").value);
function listChoices(filter="",keep=""){
  const select=$("#action");select.replaceChildren();
  const groups=new Map();
  for(const a of actions){
    const title=a.group||"Painel e ações salvas";
    if(!fold(title+" "+a.name).includes(fold(filter.trim())))continue;
    if(!groups.has(title)){
      const group=document.createElement("optgroup");group.label=title;
      select.append(group);groups.set(title,group);
    }
    groups.get(title).append(new Option(a.name,a.action));
  }
  if(keep)select.value=keep;
  else {select.selectedIndex=-1;select.add(new Option(select.options.length?"Escolha uma ação":"Nenhuma ação encontrada","",true,true),0)}
}
$("#findAction").oninput=e=>{listChoices(e.target.value);configure(null)};
function targets(){
 const a=chosen(),list=$("#appList");
 if(!a?.kind)return;
 const opening=a.kind==="app",optional=["shortcut","text","macro","toggle"].includes(a.kind);
 const q=fold($("#appQuery").value);
 const items=opening?(installed?.apps||[]):(installed?.windows||[]).map(name=>({name,target:name}));
 const matches=items.filter(x=>fold(x.name).includes(q)).sort((x,y)=>x.name.localeCompare(y.name));
 list.replaceChildren(new Option(optional?"Janela em foco":loadingApps?"Buscando…":matches.length?"Escolha um aplicativo":"Nenhum resultado",""));
 for(const x of matches)list.add(new Option(x.name+(opening && desktop?" · "+x.target:""),x.target));
 if(matches.length===1&&opening&&a.query&&q===fold(a.query)&&!$("#manualPath").value)list.selectedIndex=1;
}
async function scanApps(){
 if(loadingApps)return;
 if(location.protocol==="file:"){$("#bindingStatus").textContent="A lista de apps aparece no painel conectado ao PC.";return}
 loadingApps=true;targets();
 try{
   const res=await layoutPost({op:"programs"});
   if(!res.ok)throw Error();
   installed=await res.json();
   $("#bindingStatus").textContent="";
 }catch{$("#bindingStatus").textContent="Conecte o PC e atualize a lista."}
 finally{loadingApps=false;targets()}
}
$("#rescan").onclick=scanApps;
$("#chooseFile").onclick=async e=>{
 const b=e.currentTarget,a=chosen();b.disabled=true;
 try{
  const data=await (await layoutPost({op:"chooseFile"})).json();
  if(data.path==null)throw Error();
  if(data.path && chosen()===a){
   $("#manualPath").value=data.path;$("#manualPath").oninput();
   if(!a.query)$("#name").value=data.path.split(/[/\\]/).pop().replace(/\.(exe|lnk|url)$/i,"").slice(0,24);
  }
 }catch{$("#bindingStatus").textContent="Cole o caminho completo do arquivo."}
 finally{b.disabled=false}
};
$("#appQuery").oninput=targets;
$("#appList").onchange=()=>{
 const a=chosen(),list=$("#appList");
 if(list.value){
   $("#manualPath").value="";
   if(a.kind==="app"&&!a.query)$("#name").value=list.selectedOptions[0].text.split(" · ")[0].slice(0,24)
 }
};
$("#manualPath").oninput=()=>$("#appList").selectedIndex=0;
function configure(a){
 const kind=a?.kind;
 $("#binding").hidden=!kind;
 $("#saveKey").textContent=kind&&!desktop?"Pedir ao PC":"Salvar";
 $("#up").disabled=!!kind||!selected;$("#down").disabled=!!kind||selected===5;
 if(!kind)return;
 const optional=["shortcut","text","toggle","macro"].includes(kind);
 const pick=optional||["app","focus","close"].includes(kind);
 $("#appQuery").value=a.query;$("#manualPath").value="";
 $("#targetGroup").hidden=$("#rescan").hidden=!pick;
 $("#manualGroup").hidden=kind!=="file"&&!(kind==="app"&&desktop);
 $("#chooseFile").hidden=!desktop||$("#manualGroup").hidden;
 $("#targetLabel").textContent=optional?"Enviar para (opcional)":kind==="app"?"Abrir no PC":"Janela aberta no PC";
 $("#keysGroup").hidden=!optional&&!["url","get"].includes(kind);
 $("#keysTitle").textContent=({text:"Texto para digitar",url:"Endereço HTTPS",get:"URL do webhook",macro:"Um passo por linha",toggle:"Primeiro toque"})[kind]||"Atalho ou comando";
 $("#altGroup").hidden=!["macro","toggle"].includes(kind);
 $("#otherCommand").value=kind==="toggle"?"ctrl+shift+2":"";
 $("#command").value=a.command;
 $("#bindingStatus").textContent="";
 $("#bindingHint").textContent=kind==="app"?"Escolha o jogo, o atalho ou o launcher. Se faltar, crie um atalho na área de trabalho e atualize a lista.":kind==="file"?"Informe o caminho completo no Windows.":kind==="close"?"Pede o fechamento de todas as janelas desse programa.":kind==="focus"?"O aplicativo já deve estar aberto.":kind==="macro"?"Exemplos: ctrl+c, delay:300, text:Olá, enter, open:https://example.org. Até 20 passos.":a.name.startsWith("OBS")?"Defina este mesmo atalho em OBS → Configurações → Teclas de atalho.":optional?"Escolha uma janela aberta ou use a janela em foco. Confira o atalho no aplicativo.":"O endereço será acessado pelo PC.";
 if(pick){targets();if(!installed)scanApps()}
}
function makeItem(a,name){
 const kind=a.kind,app=$("#appList").value,raw=$("#command").value,manual=$("#manualPath").value.trim().replace(/^"|"$/g,"");
 const steps=[],alternate=[];
 if(kind==="app"||kind==="file"){
    const path=manual||(kind==="app"?app:"");
    if(!path)throw Error( "Escolha o programa ou informe o caminho.");
    steps.push(path.startsWith("app:")?path:"open:"+path)
 }else if(kind==="close"||kind==="focus"){
    if(!app)throw Error("Escolha uma janela aberta.");
    steps.push(kind+":"+app)
 }else if(kind==="get"||kind==="url"){
    if(!/^https:\/\/[^/\s]+/i.test(raw))throw Error("Informe uma URL HTTPS completa.");
    steps.push((kind==="get"?"get:":"open:")+raw.trim())
 }else{
    if(!raw.trim())throw Error("Informe o comando.");
    const cmds=s=>s.split(/\r?\n/).map(t=>t.trim()).filter(Boolean);
    if(app)steps.push("focus:"+app);
    steps.push(...(kind==="text"?["text:"+raw]:cmds(raw)));
    if(!$("#altGroup").hidden){
      const other=cmds($("#otherCommand").value);
      if(kind==="toggle"&&!other.length)throw Error("Informe o segundo atalho.");
      if(other.length)alternate.push(...(app?["focus:"+app]:[]),...other)
    }
 }
 return {name,steps,...(alternate.length?{alternate}:{})};
}
async function createKey(a,name){
 const btn=$("#saveKey");
 if(btn.disabled)return;
 const status=$("#bindingStatus");
 btn.disabled=true;
 try{
   const item=makeItem(a,name);
   if(location.protocol==="file:")throw Error("Abra o painel conectado ao PC para salvar comandos.");
   const slot=selected,owner=profile(),old=owner.keys[slot],image=glyph;
   if(!fits("profiles",{...prefs,profiles:prefs.profiles.map(p=>p===owner?{...p,keys:p.keys.map((k,i)=>i===slot?{name,glyph:image,action:"custom:"+"x".repeat(32)}:k)}:p)}))return;
   const id=newId().replaceAll("-","").slice(0,32);
   const res=await layoutPost(desktop?{op:"append",item:{...item,id}}:{proposal:item});
   if(!res.ok)throw Error(res.status===409?"Revise o pedido anterior no PC.":"Confira o comando e a conexão com o PC.");
   const data=await res.json();
   if(data.error)throw Error("Confira os atalhos, o caminho e os limites da sequência.");
   const key={name,glyph:image,action:"custom:"+(desktop?id:data.id)};
   if(desktop){
     if(profile()===owner&&owner.keys[slot]===old){owner.keys[slot]=key;if(!persist())return}
     exchange();
   }else{
     save("pendingKey",{owner:owner.id,slot,old,key})
   }
   $("#editor").close();
   notify(desktop?"Ação salva no PC.":"No PC, abra o pedido, revise e salve. A tecla será atualizada após a aprovação.");
 }catch(e){status.textContent=e.message}
 finally{btn.disabled=false}
}
function finishKey(){
 const pending=read("pendingKey",null);
 if(!pending||!state?.custom?.some(a=>"custom:"+a.id===pending.key.action))return;
 const p=prefs.profiles.find(p=>p.id===pending.owner);
 save("pendingKey",null);
 if(!p||JSON.stringify(p.keys[pending.slot])!==JSON.stringify(pending.old))return notify("Ação aprovada. Escolha a tecla para associá-la.");
 p.keys[pending.slot]=pending.key;
 if(persist())notify("Ação aprovada e vinculada.");
}

let selected, glyph, actions;
function editor(i) {
  selected = i;
  const keys = profile().keys;
  const key = keys[i];
  $("#order").replaceChildren(...keys.map((k,n)=>{
    const b = document.createElement("button");
    b.textContent = k.name;
    b.setAttribute("aria-pressed", i===n);
    b.onclick = () => editor(n);
    return b;
  }));
  actions = base.concat(songsActions,(state?.custom || []).map(a=>({action:"custom:"+a.id, name:a.name,glyph:0})));
  actions.push({action:"timer",name:"Temporizador",glyph:28});
  for (const p of prefs.profiles) if (p!==profile()) actions.push({action:"folder:"+p.id,name:"Pasta • "+p.name,glyph:27});
  if (!actions.some(a=>a.action===key.action)) actions.push(key);
  actions.push(...recipes);
  $("#findAction").value="";
  listChoices("",key.action);configure(null);
  $("#name").value = key.name;
  $("#timerLabel").hidden=key.action!=="timer";
  $("#seconds").disabled=$("#timerLabel").hidden;
  $("#seconds").value=key.seconds||60;
  setGlyph(key.glyph,true);
  $("#up").disabled = !i;
  $("#down").disabled = i===5;
}
let pictureVersion=0;
const catalog=document.createElement("input");
catalog.placeholder="Pesquisar em inglês, ex. camera, steam";
catalog.type="search";
catalog.hidden=true;
catalog.setAttribute("aria-label","Pesquisar no Iconify");
$("#icons").before(catalog);
for(const [id,label] of [["lucide","Lucide · online"],["simple-icons","Marcas · online"]])$("#category").add(new Option(label,id));
const collections=new Map();
async function browse(prefix){
  const box=$("#icons"),version=++pictureVersion;
  box.textContent="Carregando catálogo…";
  try{
    if(!collections.has(prefix)){
      const r=await fetch("https://api.iconify.design/collection?prefix="+prefix,{referrerPolicy:"no-referrer"});
      if(!r.ok)throw Error();
      const data=await r.json();
      const names=[...new Set([...(data.uncategorized||[]),...Object.values(data.categories||{}).flat()])].filter(n=>/^[a-z0-9-]+$/.test(n)).sort();
      if(!names.length)throw Error();
      collections.set(prefix,names);
    }
    if(version!==pictureVersion)return;
    const query=catalog.value.toLowerCase().replace(/[^a-z0-9]/g,"");
    const names=collections.get(prefix).filter(n=>n.replaceAll("-","").includes(query));
    box.textContent=names.length?"":"Nenhum resultado.";
    let start=0;
    function more(){
      for(const name of names.slice(start,start+24)){
        const b=document.createElement("button"),img=new Image();
        b.type="button";b.title=name;b.setAttribute("aria-label",name);
        img.width=32;img.height=32;img.alt=name;img.crossOrigin="anonymous";img.referrerPolicy="no-referrer";
        img.src="https://api.iconify.design/"+prefix+"/"+name+".svg?color=%23ffffff&height=128";
        b.append(img);box.append(b);
        b.onclick=async()=>{
          try{
            await img.decode();
            if(version!==pictureVersion)return;
            const c=document.createElement("canvas");c.width=c.height=128;
            c.getContext("2d").drawImage(img,0,0,128,128);
            glyph=c.toDataURL();suggest(glyph);drawGlyph($("#sample"),glyph);
          }catch{notify("Não foi possível baixar este ícone.")}
        };
      }
      start+=24;
      if(start<names.length){
        const b=document.createElement("button");b.type="button";b.textContent="Mais";b.onclick=()=>{b.remove();more()};box.append(b);
      }
    }
    more();
  }catch{if(version===pictureVersion)box.textContent="Catálogo indisponível. Use os ícones locais ou importe uma imagem."}
}
catalog.oninput=()=>browse($("#category").value);
function suggest(n){
 const button=$("#useGlyph");
 const fallback=n===18?5:n;
 const suggestion=actions?.find(a=>a.glyph===fallback && a.action!==undefined && !a.action.startsWith("custom:")) || recipes.find(a=>a.kind==="app");
 button.hidden=!suggestion||chosen()===suggestion;
 if(!suggestion)return;
 button.textContent="Usar ação: "+suggestion.name;
 button.onclick=()=>{
   $("#findAction").value="";listChoices("",suggestion.action);
   $("#action").onchange();setGlyph(n,true);
   $("#action").scrollIntoView({block:"nearest"})
 };
}
function setGlyph(n,auto=false) {
  pictureVersion++;
  glyph=n;
  suggest(n);
  const select=$("#category");
  if (auto) select.selectedIndex=Math.max(0,glyphSets.findIndex(group=>group.includes(n)));
    catalog.hidden=select.selectedIndex<glyphSets.length;
    if(!catalog.hidden)return browse(select.value);
  drawGlyph($("#sample"),n);
  $("#icons").replaceChildren(...glyphSets[select.selectedIndex].map(i=>{
    const b=document.createElement("button");
    b.type="button";
    drawGlyph(b,i);
    const label=glyphNames[i] || i;
    b.title=label;
    b.setAttribute("aria-label",label);
    b.setAttribute("aria-pressed",i===n);
    if(typeof i==="number"&&i>=39){b.className="gameIcon";b.append(document.createTextNode(label))}
    b.onclick=()=>setGlyph(i);
    return b;
  }));
}
$("#category").onchange=()=>setGlyph(glyph);
$("#ipHint").textContent=desktop?"indicado no painel de conexão":location.hostname;
let collection=read("library",[]);
function paintCollection(){
  $("#collection").replaceChildren(...collection.map((src,i)=>{
    const b=document.createElement("button");b.type="button";drawGlyph(b,src);b.title="Usar ícone "+(i+1);
    b.onclick=()=>setGlyph(src,true);
    const del=document.createElement("button");del.type="button";del.textContent="×";del.setAttribute("aria-label","Remover ícone "+(i+1));
    del.onclick=()=>{collection.splice(i,1);save("library",collection);paintCollection()};
    const row=document.createElement("span");row.append(b,del);return row;
  }));
}
function pin(src){
  if(typeof src!=="string"||!src.startsWith("data:image/"))return notify("Escolha uma imagem ou um ícone online.");
  if(collection.includes(src))return;
  if(collection.length>=32||src.length>105000)return notify("Limite de 32 imagens de até 100 KB.");
  if(!save("library",[...collection,src]))return false;
  collection.push(src);paintCollection();return true;
}
paintCollection();$("#pinIcon").onclick=()=>pin(glyph);
async function imageFile(file,wall){
 if(!["image/png","image/jpeg","image/webp"].includes(file.type)||file.size>20000000)throw Error("Use PNG, JPEG ou WebP até 20 MB.");
 const image=new Image(),url=URL.createObjectURL(file);
 try{
   image.src=url;await image.decode();
   const c=document.createElement("canvas");
   const ratio=Math.min(1,(wall?1440:128)/Math.max(image.naturalWidth,image.naturalHeight));
   c.width=Math.max(1,Math.round(image.naturalWidth*ratio));c.height=Math.max(1,Math.round(image.naturalHeight*ratio));
   c.getContext("2d").drawImage(image,0,0,c.width,c.height);
   const src=c.toDataURL(wall?"image/jpeg":"image/webp",wall?.72:.84);
   if(src.length>940000)throw Error("Imagem muito grande. Escolha uma foto menor.");
   return src;
 }finally{URL.revokeObjectURL(url)}
}
$("#logo").onchange=async e=>{
 const files=Array.from(e.target.files).slice(0,32);e.target.value="";
 for(const f of files)try{const src=await imageFile(f,false);if(pin(src)===false)break;setGlyph(src,true)}catch(err){notify(err.message)}
};
const papers={sky:"linear-gradient(150deg,#242f4a,#5491a5 54%,#dca57f)",forest:"linear-gradient(30deg,#061a18,#236254,#9fa679)",dusk:"linear-gradient(150deg,#271937,#af4545,#eeac55)"};
function wallpaper(src){
 const photo=/^data:image\/(jpeg|webp|png);base64,[a-zA-Z0-9+/=]+$/.test(src);
 $("#wall").value=photo?"photo":src;
 $("main").style.backgroundImage=photo?'url("'+src+'")':papers[src]||"none";
 document.body.classList.toggle("paper",photo||!!papers[src]);
}
$("#wall").onchange=e=>{wallpaper(e.target.value);save("wallpaper",e.target.value)};
$("#photo").onchange=async e=>{
 const f=e.target.files[0];e.target.value="";if(!f)return;
 try{const src=await imageFile(f,true);if(save("wallpaper",src))wallpaper(src)}catch(err){notify(err.message)}
};
$("#shade").value=read("shade",35);
$("#shade").oninput=()=>document.body.style.setProperty("--shade",$("#shade").value/100);
$("#shade").onchange=()=>save("shade",Number($("#shade").value));
$("#shade").oninput();wallpaper(read("wallpaper","default"));
$("#action").onchange = e => {
  const a=chosen();configure(a);if(!a)return;
  $("#name").value = a.name.replace(/^Pasta • /,"").slice(0,24);
  $("#timerLabel").hidden=a.action!=="timer";
  $("#seconds").disabled=$("#timerLabel").hidden;
  setGlyph(a.glyph,true);
};
function commit(delta) {
  const keys = profile().keys, i = selected + delta;
  const name = $("#name").value.trim();
  if (!name) return notify("Informe um nome.");
  const a=chosen();if(!a)return notify("Escolha a ação.");
  if(a.kind)return createKey(a,name);
  const seconds=+$("#seconds").value;
  const current=keys[selected];
  if ($("#action").value==="timer" && !(Number.isInteger(seconds) && seconds>=1 && seconds<=86400))
    return notify("Use de 1 a 86400 segundos.");
  keys[selected] = keys[i];
  keys[i] = {action:$("#action").value, name, glyph, seconds};
  if(current.until && keys[i].action==="timer" && current.seconds===seconds) keys[i].until=current.until;
  if(!persist())return;
  if (delta) editor(i); else $("#editor").close();
}
$("#keyForm").onsubmit = e => {e.preventDefault(); commit(0);};
$("#up").onclick = () => commit(-1);
$("#down").onclick = () => commit(1);
$("#edit").onclick = () => {editor(0); $("#editor").showModal();};
$("#profile").insertAdjacentHTML("beforeend",icon(20));
$("#settings").innerHTML = icon(19);
$("#profile").onclick = $("#settings").onclick = $("#status").onclick = () => $("#options").showModal();
document.querySelectorAll(".close").forEach(b=>{
  b.innerHTML = icon(21);
  b.onclick = () => b.closest("dialog").close();
});
$("#solid").checked = read("solid",matchMedia("(prefers-reduced-transparency:reduce)").matches);
document.body.classList.toggle("solid",$("#solid").checked);
$("#solid").onchange = e => {
  save("solid",e.target.checked);
  document.body.classList.toggle("solid",e.target.checked);
};
$("#pair").onsubmit = async e => {
  e.preventDefault();
  const [input,button] = e.target.elements;
  button.disabled = true;
  button.textContent = "Aprove no PC…";
  try {
    const res = await fetch("/pair",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({code:input.value.trim()})});
    if (!res.ok) throw Error("Verifique o código e confirme no Windows.");
    token = (await res.json()).token;
    save("token",token);
    input.value = "";
    conn.connect(token);
  } catch (error) { notify(error.message); }
  finally { button.disabled=false; button.textContent="Conectar"; }
};
$("#forget").onclick = () => {
  if (confirm("Remover a conexão deste dispositivo? Para revogar o acesso, use também o menu no PC.")) {
    save("token",token="");
    conn.stop();
  }
};
const pcKey="pcs", currentPc=location.hostname+":"+(location.port||"443");
let pcs=read(pcKey,[]).filter(x=>typeof x==="string");
if(!pcs.includes(currentPc)){pcs.push(currentPc);save(pcKey,pcs)}
function paintPcs(){const box=$("#pcList");box.replaceChildren();for(const host of pcs){const b=document.createElement("button");b.textContent=host===currentPc?host+" • atual":host;b.disabled=host===currentPc;b.onclick=()=>{location.assign("https://"+host)};box.append(b)}}
paintPcs();
$("#addPc").onsubmit=e=>{e.preventDefault();const ip=$("#pcAddress").value.trim();const oct=ip.split(".").map(Number);const privateIp=oct.length===4&&oct.every(n=>Number.isInteger(n)&&n>=0&&n<=255)&&(oct[0]===10||oct[0]===192&&oct[1]===168||oct[0]===172&&oct[1]>=16&&oct[1]<=31);if(!privateIp)return notify("Informe um IPv4 privado do PC.");const host=ip+":8765";if(!pcs.includes(host))pcs.push(host);save(pcKey,pcs);paintPcs();$("#pcAddress").value="";location.assign("https://"+host)};

function time() { $("time").textContent = new Date().toLocaleTimeString("pt-BR",{hour:"2-digit",minute:"2-digit"}); }
time();
setInterval(time,15000);
persist();
tick();
navigate(0);
conn.connect(token);
window.addEventListener("online", () => { if (!conn.ready) conn.connect(token); });
window.addEventListener("offline", () => conn.stop());
document.addEventListener("visibilitychange", () => {
  if (document.hidden) conn.stop();
  else { time(); conn.connect(token); }
});
if (!desktop && location.protocol!=="file:") {
  const reload=$("#refreshPanel");
  reload.hidden=false;
  const worker=navigator.serviceWorker;
  if(worker){
    worker.register("/sw.js?v=0.7.2",{updateViaCache:"none"}).catch(()=>notify("Cache offline indisponível neste navegador."));
    document.addEventListener("visibilitychange",async()=>{
      if(!document.hidden)try{await (await worker.getRegistration())?.update()}catch{}
    });
  }
  reload.onclick=async()=>{
    reload.disabled=true;
    try{
      const res=await fetch("/index.html?check=1",{cache:"no-store"});
      if(!res.ok)throw Error();
      if(worker)try{await (await worker.getRegistration())?.update()}catch{}
      location.reload();
    }catch{
      reload.disabled=false;
      $("#layoutStatus").textContent="Confira a conexão com o PC e tente de novo.";
    }
  };
}
$("#propose").onclick=()=>$("#request").showModal();
$("#submitMacro").onclick=async()=>{
  const lines=id=>$(id).value.split(/\r?\n/).filter(s=>s.trim());
  const proposal={name:$("#macroName").value.trim(),steps:lines("#steps")};
  if(lines("#alternate").length)proposal.alternate=lines("#alternate");
  try{
    const r=await layoutPost({proposal});
    if(!r.ok)return notify(r.status===409?"Já há uma ação aguardando aprovação.":"Confira o nome e os passos da ação.");
    $("#request").close();notify("Abra a página do PC, revise e salve a ação.");
  }catch{notify("Conecte o PC para criar a ação.")}
};
function layoutPost(body){
  return fetch(desktop?"/api":"/layout",{method:"POST",cache:"no-store",headers:{"Content-Type":"application/json",[desktop?"X-Admin":"X-Panel"]:desktop?location.hash.slice(1):token},body:JSON.stringify({op:"layout",...body})});
}
function fits(key,value){
  if(key==="shade" || key==="solid" || key==="theme")return true;
  const data=localData(shared);
  data[key]=value;
  if(new TextEncoder().encode(JSON.stringify(data)).length<=3499500)return true;
  notify("O painel atingiu 3,5 MB. Remova ícones ou escolha um fundo menor.");
  return false;
}
function applyRemote(keys){
  if(keys.has("profiles")){
    Object.assign(prefs,read("profiles",prefs));historyIds.length=0;lastApp="";
    refreshProfiles();tick();
  }
  if(keys.has("links"))showVideo.refreshLinks();
  if(keys.has("onlyflix") && page===3)showVideo(page);
  if(keys.has("theme"))document.body.dataset.theme=theme.value=read("theme","smoke");
  if(keys.has("solid"))document.body.classList.toggle("solid",$("#solid").checked=read("solid",false));
  if(keys.has("wallpaper"))wallpaper(read("wallpaper","default"));
  if(keys.has("shade")){$("#shade").value=read("shade",35);$("#shade").oninput()}
  if(keys.has("library")){collection=read("library",[]);paintCollection()}
}
function localData(keys){
  const values={};
  for(const k of keys){
    if(!shared.includes(k))continue;
    const value=read(k,null);
    if(value!==null)values[k]=value;
  }
  return values;
}
async function exchange(){
  if(busy||document.hidden||(!desktop&&(!token||!conn.ready)))return;
  busy=true;
  const label=$("#layoutStatus");
  try{
    const initial=revision===null;
    const patch=initial?{}:localData(dirty);
    const r=await layoutPost({rev:revision,known:revision,patch});
    if(r.status===409){revision=null;return}
    if(!r.ok)throw Error("Sincronização indisponível. Confira a conexão e o tamanho das imagens.");
    const remote=await r.json();
    if(desktop){state=remote.controls;sync()}
    if(remote.data){
      const changed=new Set();
      if(!desktop && initial)for (const k of Object.keys(localData(shared)))if(!(k in remote.data))dirty.add(k);
      const updates=Object.entries(remote.data).filter(([k,v])=>shared.includes(k)&&JSON.stringify(read(k,null))!==JSON.stringify(v));
      if(updates.length&&($("dialog[open]")||document.querySelector("#frame iframe")||document.activeElement?.matches("input,textarea"))){
        label.textContent="Há mudanças no PC. Feche a janela de edição ou o vídeo para recebê-las.";
        return;
      }
      for(const [k,v] of updates){
        if(dirty.has(k)&&(!(k in patch)||JSON.stringify(patch[k])!==JSON.stringify(v))){
          if(confirm("Há alterações nos dois aparelhos em "+k+". Manter a versão deste aparelho?"))continue;
          dirty.delete(k);
        }
        if(initial && !desktop && read("rev",null)===null && read(k,null)!==null && !dirty.has(k) && k==="profiles" && confirm("Manter os perfis existentes neste dispositivo e enviá-los ao PC?")){dirty.add(k);continue}
        localStorage.setItem("sg-"+k,JSON.stringify(v));changed.add(k);
      }
      for(const k of Object.keys(patch))if(JSON.stringify(read(k,null))===JSON.stringify(patch[k]))dirty.delete(k);
      revision=remote.rev;save("rev",revision);save("dirty",[...dirty]);
      applyRemote(changed);
    }
    label.textContent=dirty.size?"Alterações pendentes":"Sincronizado com o PC";
  }catch(e){label.textContent=e.message}
  finally{busy=false}
}
if(desktop){
  $(".keys").addEventListener("click",e=>{
    const b=e.target.closest("button");if(!b)return;
    e.stopImmediatePropagation();editor(buttons.indexOf(b));$("#editor").showModal();
  },true);
  $(".music").inert=true;$(".volume").inert=true;
}

// Keep one pointer command in flight and combine movement until the host replies.
const pad=$("#touchpad");
let pointer=null, moved=false, pointerX=0, pointerY=0, pointerClick="", pointerBusy=false;
async function flushPointer(){
  if(pointerBusy||!state)return;
  pointerBusy=true;
  try{
    while(state&&(pointerX||pointerY||pointerClick)){
      const dx=Math.max(-240,Math.min(240,pointerX)),dy=Math.max(-240,Math.min(240,pointerY));
      pointerX-=dx;pointerY-=dy;
      const button=pointerX===0&&pointerY===0?pointerClick:"";
      if(button)pointerClick="";
      await send("pointer",{dx,dy,button});
    }
  }catch(e){pointerX=pointerY=0;pointerClick="";notify(e.message)}
  finally{pointerBusy=false;if(state&&(pointerX||pointerY||pointerClick))flushPointer()}
}
function queuePointer(dx,dy,button=""){pointerX=Math.max(-1200,Math.min(1200,pointerX+dx));pointerY=Math.max(-1200,Math.min(1200,pointerY+dy));if(button)pointerClick=button;flushPointer()}
pad.addEventListener("pointerdown",e=>{if(!state)return;pad.setPointerCapture(e.pointerId);pointer={x:e.clientX,y:e.clientY,id:e.pointerId};moved=false;});
pad.addEventListener("pointermove",e=>{
  if(!pointer||e.pointerId!==pointer.id)return;
  const dx=Math.round((e.clientX-pointer.x)*1.45),dy=Math.round((e.clientY-pointer.y)*1.45);
  pointer={...pointer,x:e.clientX,y:e.clientY};
  if(Math.abs(dx)+Math.abs(dy)>0){moved=true;queuePointer(dx,dy)}
});
pad.addEventListener("pointerup",e=>{if(!pointer||e.pointerId!==pointer.id)return;if(!moved)queuePointer(0,0,"left");pointer=null;});
$("#leftClick").onclick=()=>queuePointer(0,0,"left");
$("#rightClick").onclick=()=>queuePointer(0,0,"right");
$("#brightness").onchange=e=>send("brightness",+e.target.value).then(()=>notify("Brilho ajustado.")).catch(err=>notify(err.message));
let clips=read("clipHistory",[]);
function paintClips(){const box=$("#clipHistory");box.replaceChildren();for(const value of clips){const b=document.createElement("button");b.textContent=value.slice(0,48);b.title=value;b.onclick=()=>{$("#clipboardText").value=value};box.append(b)}}
paintClips();
$("#readClipboard").onclick=async()=>{try{const value=await navigator.clipboard.readText();if(!value)return notify("O clipboard do celular está vazio.");$("#clipboardText").value=value}catch{notify("Permita acesso ao clipboard do celular ou cole o texto no campo.")}};
$("#sendText").onsubmit=e=>{e.preventDefault();const value=$("#clipboardText").value;if(!value.trim())return;send("text",value).then(()=>{clips=[value,...clips.filter(x=>x!==value)].slice(0,8);save("clipHistory",clips);paintClips();notify("Texto enviado ao PC.")}).catch(err=>notify(err.message));};
const signature=$("#signature"),signatureCtx=signature.getContext("2d");
function sizeSignature(){const r=signature.getBoundingClientRect(),d=window.devicePixelRatio||1;signature.width=Math.round(r.width*d);signature.height=Math.round(r.height*d);signatureCtx.setTransform(d,0,0,d,0,0);signatureCtx.strokeStyle="#f5f5f5";signatureCtx.lineWidth=3;signatureCtx.lineCap="round";signatureCtx.lineJoin="round"}
let signing=false;signature.addEventListener("pointerdown",e=>{signing=true;signature.setPointerCapture(e.pointerId);const r=signature.getBoundingClientRect();signatureCtx.beginPath();signatureCtx.moveTo(e.clientX-r.left,e.clientY-r.top)});signature.addEventListener("pointermove",e=>{if(!signing)return;const r=signature.getBoundingClientRect();signatureCtx.lineTo(e.clientX-r.left,e.clientY-r.top);signatureCtx.stroke()});signature.addEventListener("pointerup",()=>signing=false);
$("#clearSignature").onclick=()=>{signatureCtx.clearRect(0,0,signature.width,signature.height)};
$("#saveSignature").onclick=()=>{const a=document.createElement("a");a.download="assinatura-smokeglass.png";a.href=signature.toDataURL("image/png");a.click()};
sizeSignature();window.addEventListener("resize",sizeSignature);
document.querySelectorAll("dialog").forEach(dialog=>dialog.addEventListener("close",()=>{
  if(!document.querySelector("dialog[open]"))exchange();
}));
live=true;
if(desktop){exchange();setInterval(exchange,3000)}
