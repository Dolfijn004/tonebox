"use strict";
// Browser regression: a pristine local Chromium profile, no account, OS protocol
// launches prevented, every Spotify request answered locally. Node 22+.
const assert = require("node:assert/strict");
const fs = require("node:fs"), os = require("node:os"), path = require("node:path");
const http = require("node:http"), cp = require("node:child_process");
const crypto = require("node:crypto");
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
const A = "A".repeat(22), B = "B".repeat(22);
const app = id => "tonebox://play/track/" + id, sp = id => "https://open.spotify.com/track/" + id;
async function main() {
  const ref = process.argv.find(s => s.startsWith("--ref="))?.slice(6);
  if (ref && !/^[\w.\/-]+$/.test(ref)) throw Error("Invalid git ref");
  const old = process.argv.includes("--expect-old");
  const html = ref ? cp.execFileSync("git", ["show", ref + ":web/play-link/index.html"], {cwd:__dirname}) :
    fs.readFileSync(path.join(__dirname, "index.html"));
  const chrome = [process.env.CHROME_BIN, process.env.ProgramFiles && path.join(process.env.ProgramFiles,
    "Google","Chrome","Application","chrome.exe"), process.env["ProgramFiles(x86)"] && path.join(process.env["ProgramFiles(x86)"],
    "Microsoft","Edge","Application","msedge.exe"), "/usr/bin/chromium", "/usr/bin/google-chrome"].find(p=>p&&fs.existsSync(p));
  if (!chrome) throw Error("Set CHROME_BIN to a Chromium executable");
  const requests = [], external = [], errors = [], profile = fs.mkdtempSync(path.join(os.tmpdir(),"tonebox-fragment-qa-"));
  const server = http.createServer((req,res) => {
    requests.push(req.url); if(req.url !== "/tonebox/play/"){res.writeHead(204);res.end();return}
    res.writeHead(200, {"Content-Type":"text/html; charset=utf-8", "Cache-Control":"no-store"});res.end(html);
  });
  let child, socket;const events = new Map(), pending = new Map();let seq=0, sid;
  function send(method,params={},session=sid) {return new Promise((resolve,reject)=>{
    const id=++seq; const timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout: "+method))},12000);
    pending.set(id, {resolve:x=>{clearTimeout(timer);resolve(x)}, reject:e=>{clearTimeout(timer);reject(e)}});
    socket.send(JSON.stringify({id,method,params,...(session?{sessionId:session}:{})}));
  })}
  try {
    await new Promise(resolve=>server.listen(0,"127.0.0.1",resolve)); const origin="http://127.0.0.1:"+server.address().port;
    child=cp.spawn(chrome,["--headless=new","--disable-gpu","--disable-software-rasterizer","--disable-background-networking",
      "--disable-component-update","--disable-sync","--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1","--no-first-run","--no-default-browser-check","--remote-debugging-address=127.0.0.1",
      "--remote-debugging-port=0","--user-data-dir="+profile,"about:blank"],{stdio:"ignore",windowsHide:true});
    const info=path.join(profile,"DevToolsActivePort"); let port,ep;
    for(let i=0;i<200;i++){if(fs.existsSync(info)){[port,ep]=fs.readFileSync(info,"utf8").trim().split(/\r?\n/);if(ep)break}await delay(60)}
    assert.ok(ep,"Chromium DevTools started"); socket=new WebSocket("ws://127.0.0.1:"+port+ep);
    await new Promise((res,rej)=>{socket.onopen=res;socket.onerror=rej});
    socket.onmessage=({data})=>{const m=JSON.parse(data);
      if(m.id){const p=pending.get(m.id);if(!p)return;pending.delete(m.id);m.error?p.reject(Error(m.error.message)):p.resolve(m.result)}
      else if(m.method)events.get(m.method)?.(m.params);
    };
    const meta=await send("Browser.getVersion",{},null);
    const {targetInfos}=await send("Target.getTargets",{},null);
    const page=targetInfos.find(t=>t.type==="page");
    sid=(await send("Target.attachToTarget",{targetId:page.targetId,flatten:true},null)).sessionId;
    await send("Page.enable"); await send("Runtime.enable");
    events.set("Runtime.exceptionThrown",p=>errors.push(p.exceptionDetails.text));
    events.set("Fetch.requestPaused",p=>{
      if (new URL(p.request.url).origin===origin) {send("Fetch.continueRequest",{requestId:p.requestId}).catch(e=>errors.push(e.message));return}
      external.push(p.request.url);
      send("Fetch.fulfillRequest",{requestId:p.requestId,responseCode:204,responseHeaders:[]}).catch(e=>errors.push(e.message));
    });
    await send("Fetch.enable",{patterns:[{urlPattern:"http://*/*",requestStage:"Request"},{urlPattern:"https://*/*",requestStage:"Request"}]});
    // Initial tab is backgrounded to avoid launching the installed native client.
    // Only the native link's default OS action is suppressed. The production
    // click handler, real timers, hashchange/popstate, and Spotify request run.
    await send("Page.addScriptToEvaluateOnNewDocument",{source:
      "window.__qaFocus=false;window.__qaNative=[];Object.defineProperty(document,'hasFocus',{value:()=>window.__qaFocus});"+
      "document.addEventListener('click',e=>{const a=e.target.closest('a');if(a?.id==='tone'){e.preventDefault();window.__qaNative.push(a.getAttribute('href'))}},true);"
    });
    const run=async(expression)=>{const r=await send("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true});
      if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);return r.result.value};
    const until=async(expression)=>{for(let i=0;i<150;i++){if(await run(expression))return;await delay(20)}throw Error("Timed out: "+expression)};
    const hrefs=()=>run("[document.querySelector('#tone').getAttribute('href'),document.querySelector('#spotify').getAttribute('href'),document.querySelector('#actions').hidden]");
    await send("Page.navigate",{url:origin+"/tonebox/play/#track="+A});
    await until("document.getElementById('actions')?.hidden===false");
    assert.deepEqual(await hrefs(),[app(A),sp(A),false]);
    await run("window.__qaFocus=true;document.getElementById('tone').click();");
    await run("location.hash='track="+B+"';");
    await delay(120);
    const afterSwitch=await hrefs();await delay(4400);const staleExternal=[...external];
    const nativeA=await run("window.__qaNative");
    assert.deepEqual(nativeA,[app(A)]);assert.ok(requests.every(p=>!p.includes(A)&&!p.includes(B)));
    if(old) {
      assert.deepEqual(afterSwitch,[app(A),sp(A),false]);assert.deepEqual(staleExternal,[sp(A)]);
      console.log(JSON.stringify({mode:"reproduced before",browser:meta.product,htmlSha256:crypto.createHash("sha256").update(html).digest("hex"),afterSwitch,interceptedStaleFallback:staleExternal,documentRequests:requests,errors},null,2));
    } else {
      assert.deepEqual(afterSwitch,[app(B),sp(B),false]);assert.deepEqual(staleExternal,[]);
      await run("document.getElementById('tone').click()");await delay(4400);
      assert.deepEqual(external,[sp(B)]);assert.deepEqual(await run("window.__qaNative"),[app(A),app(B)]);
      await run("location.hash='track=invalid'");await until("document.getElementById('actions').hidden");
      assert.deepEqual(await hrefs(),[null,null,true]);
      await run("history.back()");await until("location.hash==='#track="+B+"' && !document.getElementById('actions').hidden");assert.deepEqual(await hrefs(),[app(B),sp(B),false]);
      await run("history.back()");await until("location.hash==='#track="+A+"' && document.getElementById('spotify').href.endsWith('"+A+"')");
      await run("history.forward()");await until("location.hash==='#track="+B+"' && document.getElementById('spotify').href.endsWith('"+B+"')");
      await delay(4400);assert.deepEqual(external,[sp(B)]);assert.deepEqual(await run("window.__qaNative"),[app(A),app(B)]);
      await run("document.getElementById('spotify').click()");await delay(180);assert.deepEqual(external,[sp(B),sp(B)]);
      assert.equal(requests.filter(p=>p==="/tonebox/play/").length,1);assert.deepEqual(errors,[]);
      console.log(JSON.stringify({mode:"passed after",browser:meta.product,htmlSha256:crypto.createHash("sha256").update(html).digest("hex"),afterSwitch,staleExternal,nativeChoices:await run("window.__qaNative"),spotifyIntercepts:external,validInvalidBackForward:"pass",documentRequests:requests,errors},null,2));
    }
  } finally {
    if(socket?.readyState===WebSocket.OPEN){try{await send("Browser.close",{},null)}catch{}socket.close()}
    server.close();
    if(child && child.exitCode==null && child.signalCode==null){
      const ended=new Promise(res=>child.once("exit",res));
      await Promise.race([ended,delay(5000)]);
      if(child.exitCode==null && child.signalCode==null){child.kill();await Promise.race([ended,delay(1000)])}
    }
    // Remove this invocation's private test profile only; Windows may still
    // hold child process handles briefly after the headless parent exits.
    const realProfile=fs.realpathSync(profile), realTemp=fs.realpathSync(os.tmpdir());
    if(path.dirname(realProfile)===realTemp&&path.basename(realProfile)===path.basename(profile)&&
       /^tonebox-fragment-qa-[a-zA-Z0-9]+$/.test(path.basename(realProfile))){
      let err;
      for(let i=0;i<30;i++) {
        try{fs.rmSync(realProfile,{recursive:true,force:true});err=null;break}
        catch(e){err=e;await delay(400)}
      }
      if(err)throw Error("Could not remove private test profile "+realProfile+": "+err.code);
    }
  }
}
main().catch(e=>{console.error(e);process.exitCode=1});
