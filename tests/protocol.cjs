const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {spawnSync} = require("node:child_process");
const exe = path.resolve("target/release/dhikr-companion.exe");
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "dhikr-rust-test-"));
const statePath = path.join(scratch, "state.json");
fs.writeFileSync(statePath, JSON.stringify({phrase:2,goal:99,counts:[3,4,6,7,8],shortcutEnabled:false,quickCount:true,taskbar:true}));
const click = id => ({type:"event",kind:"click",id});
const change = (id,value) => ({type:"event",kind:"change",id,value});
function run(events) {
    const result = spawnSync(exe, [], {env:{...process.env,FENN_DATA_DIR:scratch},encoding:"utf8",
        input:[{type:"hello"},...events,{type:"shutdown"}].map(x=>JSON.stringify(x)).join("\n")+"\n",timeout:5000});
    assert.equal(result.status,0,result.error?.message || result.stderr);
    return result.stdout.trim().split("\n").map(JSON.parse);
}
const frames = run([
    click("plus"), click("minus"), click("phrase:toggle"),click("phrase:3"),
    click("mode:guided"),...Array.from({length:100},()=>click("plus")),click("minus"),click("plus"),
    {type:"layout",target:"tile",width:104,height:104},
    click("nav:reading"),click("language:toggle"),click("language:ml"),click("source"),
    click("nav:settings"),change("setting:quickCount",false),change("setting:taskbar",false)
]);
assert.deepEqual(frames.slice(0,5).map(f=>f.type),["tile","page","bar","preview","popup"]);
const bars = frames.filter(f=>f.type==="bar").map(f=>f.segments[0]?.text);
assert.deepEqual(bars.slice(0,6),["6/99","7/99","6/99","6/99","7/99","0/33"]);
assert.equal(bars[38],"0/33");
assert.equal(bars[71],"0/34");
assert.equal(bars[105],"34/34");
assert.equal(bars.at(-1),undefined);
assert.ok(frames.some(f=>f.type==="open" && /\/ml\/browse\/hadith\//.test(f.target)));
assert.ok(frames.some(f=>f.type==="tile" && f.view.children?.some(x=>x.id==="tile:plus")));
assert.ok(frames.some(f=>f.type==="page" && /until Ramadan|Ramadan Day/.test(JSON.stringify(f))));
const {readings} = JSON.parse(fs.readFileSync("src/content.json"));
assert.ok(readings.length >= 90);
for (const field of [0,1,2,3]) assert.equal(new Set(readings.map(r=>r[field])).size,readings.length);
assert.ok(readings.flat().every(text=>text.trim()));
const now = new Date(), today = Date.UTC(now.getFullYear(),now.getMonth(),now.getDate())/864e5;
assert.ok(frames.find(f=>f.type==="open").target.endsWith(`/${readings[today % readings.length][0]}`));
const final = JSON.parse(fs.readFileSync(statePath));
assert.equal(final.steps,100);
assert.equal(final.language,"ml");
assert.equal(final.phrase,3);
assert.equal(final.taskbar,false);
assert.equal(final.quickCount,false);
assert.equal(run([]).find(f=>f.type==="bar").segments.length,0);
console.log("Passed protocol smoke test: unique daily hadith, state migration, 100-count guided round, undo, all tile/page/popup frames, language navigation, and saved settings.");
