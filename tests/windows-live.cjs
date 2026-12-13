const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const assert = require("node:assert/strict");
const { spawn, execFileSync } = require("node:child_process");
const readline = require("node:readline");
const binary = path.resolve("target/release/dhikr-companion.exe");
const delay = ms=>new Promise(resolve=>setTimeout(resolve,ms));
const input = (id,value,kind="click")=>({type:"event",id,kind,value});
const children = [];
function start(shortcut, language = "ml") {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(),"dhikr-native-"));
    const file = path.join(dir,"state.json");
    fs.writeFileSync(file,JSON.stringify({shortcut,language,shortcutEnabled:true}));
    const child=spawn(binary,[],{stdio:["pipe","pipe","inherit"],env:{...process.env,FENN_DATA_DIR:dir}});
    children.push(child);
    const all=[];
    readline.createInterface({input:child.stdout}).on("line",line=>all.push(JSON.parse(line)));
    const send=message=>child.stdin.write(JSON.stringify(message)+"\n");
    send({type:"hello"});
    send(input("nav:settings"));
    return { child,send,file, all, settings:()=>all.filter(x=>x.type==="page").at(-1) ?? null };
}
async function until(callback, reason) {
    for (let attempt=0; attempt<220; attempt++){
        if(callback()) return;
        await delay(75);
    }
    throw new Error(reason);
}
async function run() {
    const plugin=start("Ctrl+Alt+Shift+F9");
    await until(()=>JSON.stringify(plugin.settings()).includes('"text":"Active"'),"Native hotkey did not register");
    const occupied=start("Ctrl+Alt+Shift+F9");
    await until(()=>JSON.stringify(occupied.settings()).includes("is already in use"),"Conflict not detected");
    occupied.send({type:"shutdown"});
    await until(()=>occupied.child.exitCode===0,"Conflict test process did not exit");
    plugin.send(input("shortcut:key","F10","change"));
    plugin.send(input("shortcut:apply"));
    await until(()=>JSON.stringify(plugin.settings()).includes('"tooltip":"Ctrl+Alt+Shift+F10"'),"New shortcut not applied");
    const cache = () => JSON.parse(fs.readFileSync(plugin.file,"utf8")).cache?.texts;
    await until(()=>cache()?.ar?.text && cache()?.ml?.text,"Could not fetch the original Arabic and Malayalam through WinHTTP");
    assert.equal(JSON.parse(fs.readFileSync(plugin.file,"utf8")).shortcut,"Ctrl+Alt+Shift+F10");
    plugin.send(input("nav:reading"));
    await until(()=>JSON.stringify(plugin.settings()).includes("Original Arabic"),"Translated page not rendered");
    await delay(250);
    const ps = `$p=Get-Process -Id ${plugin.child.pid}; [pscustomobject]@{PID=$p.Id; WorkingSetMiB=[math]::Round($p.WorkingSet64/1MB,1); PrivateCommitMiB=[math]::Round($p.PrivateMemorySize64/1MB,1)} | ConvertTo-Json -Compress`;
    console.log("Isolated Rust process with hotkey and both translations loaded:",execFileSync("powershell.exe",["-NoProfile","-Command",ps],{encoding:"utf8"}).trim());
    plugin.send(input("nav:settings"));
    plugin.send(input("setting:shortcutEnabled",false,"change"));
    await until(()=>JSON.stringify(plugin.settings()).includes('"text":"Off"'),"Shortcut not disabled");
    plugin.send({type:"shutdown"});
    await until(()=>plugin.child.exitCode===0,"Plugin did not shut down");
    console.log("Passed Windows registration, conflict handling, live Arabic and Malayalam fetching, memory snapshot and clean shutdown.");
}
run().catch(error=>{console.error(error);process.exitCode=1;}).finally(()=>{for(const child of children) if(child.exitCode===null) child.kill();});
