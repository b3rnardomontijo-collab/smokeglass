import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {safeURL, videoSource} from "../web/sites.js";
import {Connection} from "../web/connection.js";

test("endereços locais aceitam somente URLs HTTPS explícitas sem credenciais", () => {
  for (const value of ["http://example.org","javascript:alert(1)","data:text/html,oi","//example.org","https://abc@evil.test","https:example.org",""]) {
    assert.throws(() => safeURL(value));
  }
  assert.equal(safeURL(" https://example.org/teste?q=a "), "https://example.org/teste?q=a");
});

test("vídeos aceitam o YouTube conhecido e a origem HTTPS escolhida para o OnlyFlix", () => {
  const embed = "https://www.youtube-nocookie.com/embed/123456789Ab";
  assert.equal(videoSource("https://youtu.be/123456789Ab"), embed);
  assert.equal(videoSource("https://www.youtube.com/watch?v=123456789Ab&t=3"), embed);
  assert.throws(() => videoSource("https://www.youtube.com.evil.test/watch?v=123456789Ab"));
  assert.throws(() => videoSource("https://evil.test/", "https://example.org"));
  assert.equal(videoSource("https://example.org/video", "https://example.org"), "https://example.org/video");
});

test("link externo fica fora do player e acessível antes do carregamento", async () => {
  const html = await readFile(new URL("../web/index.html", import.meta.url), "utf8");
  const direct = html.indexOf('id="direct"');
  assert.ok(direct !== -1 && direct < html.indexOf('id="frame"'));
  assert.match(html, /rel="noopener noreferrer"/);
});

test("a queda durante a captura não deixa uma ação para o próximo socket", async () => {
  const sent = [];
  const connection = new Connection({
    open: () => ({send: raw => sent.push(JSON.parse(raw)),close() {}}),
    update() {}, revoked() {}
  });
  connection.connect("token");
  const original = connection.socket;
  original.onopen();
  await assert.rejects(connection.send("capture"));
  original.onmessage({data:'{"state":{"volume":50}}'});
  const reply = connection.send("capture");
  await assert.rejects(connection.send("mic"), /confirmação/);
  original.onclose({code:1006});
  await assert.rejects(reply);
  await assert.rejects(connection.send("capture"));
  connection.connect("token");
  connection.socket.onopen();
  original.onmessage({data:'{"state":{"volume":30}}'});
  await assert.rejects(connection.send("capture"));
  connection.socket.onmessage({data:'{"state":{"volume":70}}'});
  assert.deepEqual(sent.map(msg => msg.action || msg.token), ["token","capture","token"]);
  connection.socket.onclose({code:4001});
  await assert.rejects(connection.send("capture"));
});

test("capas compactadas são reutilizadas apenas na mesma conexão", () => {
  const media=[];
  const c = new Connection({open:()=>({close(){}}),update:s=>{if(s)media.push(s.media.cover)},revoked(){}});
  const receive=cover=>c.socket.onmessage({data:JSON.stringify({state:{media:{cover}}})});
  c.connect("a"); receive("capa"); receive(null); receive("");
  receive("outra"); c.connect("b"); receive(null); c.stop();
  assert.deepEqual(media,["capa","capa","","outra",""]);
});

test("cache offline contém somente os arquivos da interface e não intercepta comandos nem sites", async () => {
  const {runInNewContext} = await import("node:vm");
  const listeners = {}, assets = new Map();
  const origin = "https://painel.local";
  const context = {
    URL,
    self:{skipWaiting:async()=>{context.waitSkipped=true},location:{origin}, addEventListener(name, handler){ listeners[name] = handler; }},
    caches:{open:async () => ({
      async addAll(paths) {
        for (const path of paths) {
          assets.set(path,await readFile(new URL("../web" + (path==="/" ? "/index.html" : path),import.meta.url)));
        }
      },
      async match(req) { return assets.get(new URL(req.url).pathname); }
    })},
    fetch() { throw Error("PC offline"); }
  };
  runInNewContext(await readFile(new URL("../web/sw.js", import.meta.url),"utf8"),context);
  let pending;
  listeners.install({waitUntil:job => pending = job});
  await pending;
  assert.equal(context.waitSkipped,true);
  function request(url,method="GET") {
    let response;
    listeners.fetch({request:{url,method}, respondWith:job => response = job});
    return response;
  }
  assert.match(String(await request(origin+"/")), /<title>Smoke Glass/);
  assert.match(String(await request(origin+"/panel.js")), /new Connection/);
  context.fetch=async(req,options)=>{
    assert.equal(options.cache,"no-store");
    return "nova versão do PC";
  };
  for(const path of ["/","/panel.js","/icons.js","/style.css"])assert.equal(await request(origin+path),"nova versão do PC");
  for (const path of ["/pair","/ws","/index.html?secret=123"]) assert.equal(request(origin+path), undefined);
  assert.equal(request(origin+"/","POST"),undefined);
  assert.equal(request("https://example.org/"),undefined);
});
