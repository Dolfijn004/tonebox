const fs=require("node:fs"), vm=require("node:vm"), assert=require("node:assert/strict");
const html=fs.readFileSync(__dirname+"/index.html","utf8");
const script=html.match(/<script>([\s\S]*?)<\/script>/)[1];
const id="0123456789ABCDEFGHIJKL", uri="tonebox://play/track/"+id,
  sp="https://open.spotify.com/track/"+id;
let checks=0;
function test(name, fn) { fn(); checks++; console.log("PASS",name); }
function harness({hash="#track="+id,search="",visibility="visible",focus=true,nav="navigate",throws=false}={}) {
  const elements=Object.fromEntries(["status","actions","tone","spotify"].map(i=>[i,{hidden:i==="actions",events:{},removeAttribute(k){delete this[k]},addEventListener(e,h){this.events[e]=h}}]));
  const calls=[], timeouts=new Map; let next=0;
  const doc={visibilityState:visibility,hasFocus:()=>focus,events:{},getElementById:i=>elements[i],
    addEventListener(e,h){(this.events[e]??=[]).push(h)}};
  const win={events:{},addEventListener(e,h){(this.events[e]??=[]).push(h)}};
  const loc={hash,search,assign(url){calls.push(["assign",url]);if(throws)throw Error("blocked");},replace(url){calls.push(["replace",url]);}};
  vm.runInNewContext(script,{document:doc,window:win,performance:{getEntriesByType:()=>[{type:nav}]},URLSearchParams,
    location:loc,
    setTimeout(fn,ms){assert.equal(ms,4200);timeouts.set(++next,fn); return next},
    clearTimeout(n){timeouts.delete(n)}});
  return {calls,elements,loc,timers:timeouts,timeout(){for(const [n,fn] of [...timeouts]){timeouts.delete(n);fn()}},
    win(e,event={}){(win.events[e]??[]).forEach(h=>h(event))}, doc(e){(doc.events[e]??[]).forEach(h=>h())},
    hide(){doc.visibilityState="hidden";this.doc("visibilitychange")}, focus(){focus=true;this.win("focus")}};
}
test("fragment opens only the exact validated native URI",()=>{const h=harness();assert.deepEqual(h.calls,[["assign",uri]]);assert.equal(h.elements.tone.href,uri);assert.equal(h.elements.spotify.href,sp);assert.equal(h.elements.actions.hidden,false)});
test("legacy query works",()=>assert.deepEqual(harness({hash:"",search:"?track="+id}).calls,[["assign",uri]]));
test("no handoff means exact Spotify timeout fallback",()=>{const h=harness();h.timeout();assert.deepEqual(h.calls,[["assign",uri],["replace",sp]])});
test("focus loss cancels fallback (native launch or prompt)",()=>{const h=harness();h.win("blur");h.timeout();assert.deepEqual(h.calls,[["assign",uri]])});
test("hidden tab cancels fallback",()=>{const h=harness();h.hide();h.timeout();assert.deepEqual(h.calls,[["assign",uri]])});
test("pagehide cancels",()=>{const h=harness();h.win("pagehide");h.timeout();assert.deepEqual(h.calls,[["assign",uri]])});
test("explicit Spotify cancels automatic timer",()=>{const h=harness();h.elements.spotify.events.click();h.timeout();assert.deepEqual(h.calls,[["assign",uri]])});
test("retry starts new timer",()=>{const h=harness();h.win("blur");h.elements.tone.events.click();h.timeout();assert.deepEqual(h.calls,[["assign",uri],["replace",sp]])});
test("definite protocol exception falls back",()=>assert.deepEqual(harness({throws:true}).calls,[["assign",uri],["replace",sp]]));
test("reload and browser back never auto-launch",()=>{for(const nav of ["reload","back_forward"])assert.deepEqual(harness({nav}).calls,[])});
test("background tab waits for focus then launches once",()=>{let h=harness({focus:false});assert.deepEqual(h.calls,[]);h.focus();h.focus();assert.deepEqual(h.calls,[["assign",uri]])});
for (const [hash,search] of [["",""],["#track=evil",""],["#track=https%3A%2F%2Fevil.invalid",""],["#track="+id+"&track="+id,""],["#track="+id,"?track="+id],["#track="+id+"%2F..",""],["#track="+id+"%0A",""],["#track="+id+"A",""]]){
test("invalid or duplicate input "+(hash||"(empty)"),()=>{const h=harness({hash,search});assert.deepEqual(h.calls,[]);assert.equal(h.elements.actions.hidden,true);assert.match(h.elements.status.textContent,/invalid/)})}
const id2="B".repeat(22), n2="tonebox://play/track/"+id2, s2="https://open.spotify.com/track/"+id2;
function change(h,hash,event="hashchange"){h.loc.hash=hash;h.win(event)}
test("changing tracks updates both buttons and cancels A fallback",()=>{const h=harness();change(h,"#track="+id2);h.timeout();assert.deepEqual(h.calls,[["assign",uri]]);assert.equal(h.elements.tone.href,n2);assert.equal(h.elements.spotify.href,s2);assert.equal(h.elements.actions.hidden,false);assert.equal(h.timers.size,0)});
test("retired callbacks cannot interrupt a new B attempt",()=>{const h=harness();const stale=[...h.timers.values()][0];change(h,"#track="+id2);h.elements.tone.events.click();stale();h.timeout();assert.deepEqual(h.calls,[["assign",uri],["replace",s2]])});
test("invalid route clears hrefs, subsequent valid route stays manual",()=>{const h=harness();change(h,"#track=bad");assert.equal(h.elements.actions.hidden,true);assert.equal(h.elements.tone.href,undefined);assert.equal(h.elements.spotify.href,undefined);change(h,"#track="+id2);h.focus();h.timeout();assert.deepEqual(h.calls,[["assign",uri]]);assert.equal(h.elements.tone.href,n2)});
test("initially invalid to valid never silently auto-launches",()=>{const h=harness({hash:""});change(h,"#track="+id2);h.focus();h.timeout();assert.deepEqual(h.calls,[]);assert.equal(h.elements.spotify.href,s2)});
test("background route change remains manual on focus",()=>{const h=harness({focus:false});change(h,"#track="+id2);h.focus();h.timeout();assert.deepEqual(h.calls,[])});
test("Back/Forward navigation and bfcache restoration never auto-open",()=>{const h=harness();change(h,"#track="+id2,"popstate");change(h,"#track="+id,"popstate");h.win("pageshow",{persisted:true});h.focus();h.timeout();assert.deepEqual(h.calls,[["assign",uri]]);assert.equal(h.elements.spotify.href,sp)});
test("timer arriving before hashchange cannot redirect to retired track",()=>{const h=harness();h.loc.hash="#track="+id2;h.timeout();assert.deepEqual(h.calls,[["assign",uri]]);assert.equal(h.elements.spotify.href,s2)});
test("click before hashchange cancels stale navigation and refreshes controls",()=>{for(const element of ["tone","spotify"]){const h=harness();let prevented=false;h.loc.hash="#track="+id2;h.elements[element].events.click({preventDefault(){prevented=true}});assert.ok(prevented);h.timeout();assert.deepEqual(h.calls,[["assign",uri]]);assert.equal(h.elements.tone.href,n2)}});
test("duplicate route after fragment edit disables both actions",()=>{const h=harness({hash:"",search:"?track="+id});change(h,"#track="+id2);assert.equal(h.elements.actions.hidden,true);assert.equal(h.elements.tone.href,undefined);h.timeout();assert.deepEqual(h.calls,[["assign",uri]])});
console.log("TOTAL",checks);
