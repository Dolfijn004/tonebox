const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'../themes');
const json=f=>JSON.parse(fs.readFileSync(path.join(root,f),'utf8'));
const entries=json('marketplace/native-sources.json').entries;
const snapshot=json('marketplace/marketplace-cards.json').cards;
const id=x=>x.repository+'#'+x.title;
assert.equal(snapshot.length,276);assert.equal(entries.length,23);assert.equal(new Set(entries.map(id)).size,23);
const bundled=new Set();
for(const e of entries){
 const c=snapshot.find(x=>x.repo===e.repository&&x.name===e.title&&x.rev===e.revision);
 assert.ok(c,id(e));assert.match(e.revision,/^[0-9a-f]{40}$/);assert.equal(e.license,'MIT');
 assert.ok(e.source.startsWith('https://github.com/'+e.repository+'/tree/'+e.revision));
 for(const f of [e.scope,e.notice,...e.redistributedInputs]){
  const abs=path.resolve(root,f);assert.ok(abs.startsWith(root+path.sep));assert.ok(fs.statSync(abs).isFile(),f);
  assert.doesNotMatch(f,/\.(?:css|js|html?|svg|exe|dll)$/i);bundled.add(f);
 }
 assert.match(fs.readFileSync(path.join(root,e.notice),'utf8'),/ermission is hereby granted/);
}
const terminal=entries.find(x=>x.title==='Terminal');
assert.equal(terminal.repository,'jesuisban22-code/spicetify-terminal');assert.equal(terminal.revision,'da7cfec1e9f598e096549fea5ef7f772476ebf8c');
assert.notEqual(entries.find(x=>x.title==='Dribbblish Dynamic').notice,entries.find(x=>x.title==='Dribbblish').notice);
assert.ok(entries.find(x=>x.title==='Ziro').extraAttribution.join(' ').includes('harbassan'));
function guardFiles(dir){for(const e of fs.readdirSync(dir,{withFileTypes:true})){const f=path.join(dir,e.name);if(e.isDirectory())guardFiles(f);else {assert.doesNotMatch(e.name,/\.(?:css|m?js|html?|svg|exe|dll)$/i);if(/\.(ttf|woff2?)$/.test(e.name))assert.ok(bundled.has(path.relative(root,f).split(path.sep).join('/')));}}}
guardFiles(root);
console.log('PASS 23 pinned local matches, independent credits, licence notices and all attributed inputs; 253 source-only; no bundled CSS, scripts or web graphics.');
