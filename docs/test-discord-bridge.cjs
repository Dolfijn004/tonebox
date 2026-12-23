// Isolate the actual bundled JS from both Spotify and Discord. Run: node --test docs/test-discord-bridge.cjs
const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const helper = fs.readFileSync(path.join(__dirname, '../src/bridge.js'),'utf8');
function page() {
  let subscribed=0, cancelled=0, photoReads=0;
  let observers=[];
  const image="https://i.scdn.co/image/0123456789abcdef";
  const p={PrivateSessionAPI:{subscribeToPrivateSession(fn){subscribed++;observers.push(fn);return ()=>cancelled++;}},
    initialUser:{get images(){photoReads++; return [{url:image,width:300}];}}};
  const ctx={window:{},Spicetify:{Platform:p,Player:{data:{item:{uri:'spotify:track:0123456789abcdefghijAB'}},isPlaying:()=>true}}};
  vm.runInNewContext(helper,ctx); const state=(...args)=>ctx.window.__tonebox.state(...args);
  return {state,observers,image,p,counts:()=>[subscribed,cancelled,photoReads]};
}
test('off never subscribes or reads the listener portrait',()=>{const x=page();assert.equal(x.state().private_session,undefined);assert.deepEqual(x.counts(),[0,0,0])});
test('unknown is closed; privacy changes immediately; consent controls the portrait',()=>{
  const x=page();assert.equal(x.state(true,true).private_session,null);
  x.observers[0](false);assert.equal(x.state(true,false).private_session,false);assert.deepEqual(x.counts(),[1,0,0]);
  assert.equal(x.state(true,true).profile_image,x.image);x.observers[0](true);
  assert.equal(x.state(true,true).profile_image,'');assert.equal(x.state(true,true).private_session,true);assert.deepEqual(x.counts(),[1,0,1]);
});
test('disable unsubscribes; delayed callback cannot activate a new subscription',()=>{
  const x=page();x.state(true,true);const old=x.observers[0];old(false);x.state(false,false);
  old(false);assert.equal(x.state(true,true).private_session,null);old(false);assert.equal(x.state(true,true).private_session,null);
  x.observers[1](true);assert.equal(x.state(true,true).private_session,true);assert.deepEqual(x.counts(),[2,1,0]);
});
test('missing API, unexpected payload and exceptions fail closed',()=>{
  const x=page();delete x.p.PrivateSessionAPI;assert.equal(x.state(true,true).private_session,null);
  x.p.PrivateSessionAPI={subscribeToPrivateSession(){throw Error('offline')}};assert.equal(x.state(true,true).private_session,null);
  const y=page();y.state(true,true);y.observers[0]({active:false});assert.equal(y.state(true,true).private_session,null);
});
