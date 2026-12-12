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
