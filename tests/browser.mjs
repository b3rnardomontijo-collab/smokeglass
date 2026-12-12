import {readFileSync,writeFileSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {mkdtempSync,rmSync} from 'node:fs';
import assert from 'node:assert/strict';
const check=`
try{
 const check=(pass,name)=>{if(!pass)throw Error(name)};
 installed={apps:["Minecraft Launcher","Forza Horizon 6","Fortnite","Roblox Player"].map((name,i)=>({name,target:"app:"+i})),windows:["obs64.exe","notepad.exe"]};
 editor(0);
 check(recipes.length>90,"catalog size");
 for(const n of glyphSets.flat()){
   setGlyph(n,true);
   check(!$("#sample").innerHTML.includes("undefined"),"glyph "+n);
   check(chosen()?.glyph===n||!$("#useGlyph").hidden,"suggest "+n);
 }
 for(let i=0;i<4;i++){
   setGlyph(39+i,true);
   $("#useGlyph").click();
   check(chosen()?.glyph===39+i,"game suggestion "+i);
   check(makeItem(chosen(),"game").steps[0]==="app:"+i,"game target "+i);
 }
 $("#findAction").value="copiar";$("#findAction").oninput({target:$("#findAction")});
 $("#action").value=recipes.find(a=>a.name==="Copiar").action;$("#action").onchange();
 $("#appList").value="obs64.exe";
 check(makeItem(chosen(),"Copiar").steps.join(",")==="focus:obs64.exe,ctrl+c","target app");
 const originalKey=profile().keys[0];
 const nextKey={name:"Roblox",action:"custom:mock",glyph:42};
 save("pendingKey",{owner:profile().id,slot:0,old:originalKey,key:nextKey});
 state={custom:[]};finishKey();
 check(profile().keys[0]===originalKey,"aguardar aprovação");
 state.custom=[{id:"mock"}];finishKey();
 check(profile().keys[0].action==="custom:mock","vínculo após aprovação");
 profile().keys[0]=originalKey;state=null;
 editor(1);
 check($("#binding").hidden,"reset editor");
 const initialProfile=profile().name;
 const remote=structuredClone(prefs);
 remote.profiles[0].name="Trabalho";
 remote.active=0;
 conn.ready=true;token="test";revision="";
 let rev="1";
 layoutPost=async()=>({ok:true,json:async()=>({rev,data:{profiles:remote,wallpaper:"sky",shade:60,theme:"t7",links:[{url:"https://example.org/",name:"Teste"}]}})});
 await exchange();
 check(profile().name==="Trabalho" && document.body.dataset.theme==="t7","perfil e tema");
 check(document.body.classList.contains("paper")&&$("#shade").value==="60","fundo");
 check($("#links").textContent.includes("Teste"),"links");
 check(!fits("library",Array(32).fill("a".repeat(110000))),"limite");
 check(fits("library",["data:image/png;base64,QQ=="]),"imagem pequena");
 for(let i=0;i<10;i++){
   theme.value="t"+i;theme.onchange();
   check(getComputedStyle(document.body).getPropertyValue("--ink"),"paleta "+i);
 }
 $("#options").showModal();
 await exchange();
 check(document.body.dataset.theme==="t9","edição aberta");
 $("#options").close();
 await exchange();
 check(document.body.dataset.theme==="t7","retomar");
 const playlist="spotify:playlist:demo";
 let played;
 conn.send=async(a,v)=>{
   if(a==="spotify.status")return {confirmed:true,device:"Echo",deviceId:"echo",available:true};
   if(a==="spotify.devices")return [{id:"echo",name:"Echo",active:true},{name:"Celular",id:"phone"}];
   if(a==="spotify.playlists")return {rows:[{title:"Mix",uri:playlist}]};
   if(a==="spotify.tracks"&&v.playlist===playlist)return {rows:[{title:"Faixa",position:7,uri:"spotify:track:test"}]};
   if(a==="spotify.play")played=v;
 };
 state={spotify:true};navigate(1);
 await $("#devices").onclick();
 check($("#deviceList").children.length===2,"saídas");
 $("#outputs").close();
 await $("#playlists").onclick();
 $("#results button").click();await Promise.resolve();await Promise.resolve();
 check($("#results").textContent.includes("Faixa"),"faixas");
 $("#results button").click();await Promise.resolve();await Promise.resolve();
 check(played?.position===7&&played.playlist===playlist,"contexto");
 check(document.body.classList.contains("nowPlaying"),"player ampliado");
 $("#collapseMusic").click();$("#returnLists").click();
 check($("#results").textContent.includes("Mix"),"voltar");
 document.title="SmokeGlass-PASS";
}catch(e){document.title="FAIL "+e.message}
`;
const scratch=mkdtempSync(join(tmpdir(),"smoke-test-"));
try{
 execFileSync(process.execPath,['scripts/standalone.mjs']);
 const file=join(scratch,"test.html");
 writeFileSync(file,readFileSync("Painel-local.html","utf8").replace("</script></body>",()=>check+"</script></body>"));
 const html=execFileSync(process.env.BROWSER_EXE||"C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",["--headless=new","--no-first-run","--disable-background-networking","--disable-gpu","--user-data-dir="+join(scratch,"edge"),"--virtual-time-budget=1500","--dump-dom",pathToFileURL(file).href],{encoding:"utf8",windowsHide:true,maxBuffer:5000000,timeout:25000});
 const title=html.match(/<title>(.*?)<\/title>/)?.[1];
 assert.equal(title,"SmokeGlass-PASS");
 console.log(title);
}finally{rmSync(scratch,{recursive:true,force:true,maxRetries:3})}
