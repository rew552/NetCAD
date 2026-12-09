"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const {spawn} = require("node:child_process");
const {pathToFileURL} = require("node:url");
const {setTimeout: pause} = require("node:timers/promises");
const Model = require("./model");

async function until(get, description) {
  for (let i = 0; i < 150; i++) {
    try {
      const result = await get();
      if (result) return result;
    } catch (error) {
      if (error.code !== "ENOENT" && !(error instanceof TypeError)) throw error;
    }
    await pause(100);
  }
  throw new Error("Timed out: " + description);
}
async function run(chrome, directory) {
  const started = performance.now();
  const profile = await fs.mkdtemp(path.join(os.tmpdir(),"netcad-browser-"));
  await fs.mkdir(directory,{recursive:true});
  const browser = spawn(chrome, ["--headless", "--remote-debugging-port=0", "--no-first-run",
    "--disable-background-networking", "--user-data-dir=" + profile, "--window-size=1280,900", "about:blank"],
    {stdio:"ignore", windowsHide:true});
  let socket;
  try {
    const portFile = path.join(profile,"DevToolsActivePort");
    const port = (await until(()=>fs.readFile(portFile,"utf8"),"Chrome debugging port")).split(/\r?\n/u)[0];
    const targets = await until(async ()=> {
      const response = await fetch("http://127.0.0.1:"+port+"/json/list");
      return response.ok ? response.json() : null;
    },"page list");
    socket = new WebSocket(targets.find(tab=>tab.type==="page").webSocketDebuggerUrl);
    await new Promise((resolve,reject)=> {
      socket.addEventListener("open",resolve,{once:true});
      socket.addEventListener("error",reject,{once:true});
    });
    let seq=0;
    const requests = new Map(), errors = [];
    socket.addEventListener("message",({data})=>{
      const message = JSON.parse(data);
      const request = requests.get(message.id);
      if (request) {
        requests.delete(message.id);
        if (message.error) request.reject(new Error(JSON.stringify(message.error)));
        else request.resolve(message.result);
      }
      if (message.method==="Runtime.exceptionThrown") errors.push(message.params.exceptionDetails);
    });
    const send = (method,params={})=>new Promise((resolve,reject)=>{
      const id=++seq;
      requests.set(id,{resolve,reject});
      socket.send(JSON.stringify({id,method,params}));
    });
    const evaluate = async expression => {
      const {result,exceptionDetails} = await send("Runtime.evaluate",{expression,returnByValue:true});
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    };
    await send("Runtime.enable");
    await send("Page.enable");
    await send("Browser.setDownloadBehavior",{behavior:"allow",downloadPath:directory});
    await send("Page.navigate",{url:pathToFileURL(path.join(__dirname,"index.html")).href});
    await until(async ()=> {
      if (errors.length) throw new Error(errors[0].exception?.description ?? errors[0].text);
      return evaluate("document.querySelector('canvas')?.style.width === '997px'");
    },"rendered canvas");
    const readyMs = Math.round(performance.now()-started);
    const rect = selector=>evaluate("(() => {const r = document.querySelector(" + JSON.stringify(selector) +
      ").getBoundingClientRect(); return {x:r.x,y:r.y,width:r.width,height:r.height};})()");
    const button = async id => {
      const r = await rect("#"+id);
      await click(r.x+r.width/2,r.y+r.height/2);
    };
    const mouse = (type,x,y,pressed=false)=>send("Input.dispatchMouseEvent",
      {type,x,y,button:type==="mouseMoved"?"none":"left",buttons:pressed?1:0,clickCount:1});
    const click = async (x,y) => {
      await mouse("mousePressed",x,y,true); await mouse("mouseReleased",x,y);
    };
    const key = async value => {
      const windowsVirtualKeyCode = {F2:113,Enter:13}[value];
      await send("Input.dispatchKeyEvent",{type:"rawKeyDown",key:value,windowsVirtualKeyCode});
      await send("Input.dispatchKeyEvent",{type:"keyUp",key:value,windowsVirtualKeyCode});
    };
    const grid = await rect("#canvas");
    const point = (x,y)=>[grid.x+36+24*x,grid.y+26+24*y];
    const message = ()=>evaluate("document.querySelector('#status').textContent");
    await button("sample");
    await click(...point(2.5,8.5));
    await button("add");
    assert.match(await message(),/機器を追加/u);
    const start = point(4.5,9), end = point(7.5,10);
    await mouse("mousePressed",...start,true);
    await mouse("mouseMoved",...end,true);
    await mouse("mouseReleased",...end);
    assert.match(await message(),/移動/u);
    await button("undo");
    assert.match(await message(),/元に戻しました/u);
    await button("redo");
    await button("wire");
    await click(...point(5.5,11.5));
    await click(...point(4.5,18.5));
    assert.match(await message(),/配線を追加/u);
    await click(...point(2.5,1.5));
    await key("F2");
    assert.equal(await evaluate("document.activeElement.id"),"label");
    await send("Input.insertText",{text:"保存・再読込 <確認>"});
    await key("Enter");
    assert.match(await message(),/文字を更新/u);
    const firstPath=path.join(directory,"netcad-poc.ncad");
    const secondPath=path.join(directory,"netcad-poc.reopened.ncad");
    const outputPath=path.join(directory,"netcad-poc.xlsx");
    const darkPixels = await evaluate(`(() => {
      const canvas = document.querySelector("#canvas"), scale = devicePixelRatio;
      const region = canvas.getContext("2d").getImageData(88*scale,54*scale,250*scale,36*scale).data;
      let count=0;
      for (let i=0;i<region.length;i+=4) if (region[i]<80 && region[i+1]<100 && region[i+2]<120) count++;
      return count;
    })()`);
    assert.ok(darkPixels > 50, "dark cell text rendered over the light merge");
    await button("save");
    const original=await until(()=>fs.readFile(firstPath,"utf8"),"NCAD download");
    const doc = Model.parse(original);
    assert.equal(doc.sheet.devices.length,5);
    assert.deepEqual(doc.sheet.devices.at(-1).x,5);
    assert.deepEqual(doc.sheet.devices.at(-1).y,9);
    assert.equal(doc.sheet.cells[0].value,"保存・再読込 <確認>");
    assert.equal(doc.sheet.links.length,4);
    await fs.rename(firstPath,secondPath);
    await button("new");
    const {root}=await send("DOM.getDocument");
    const {nodeId}=await send("DOM.querySelector",{nodeId:root.nodeId,selector:"#file"});
    await send("DOM.setFileInputFiles",{files:[secondPath],nodeId});
    await until(async ()=>/reopened\.ncad を開きました/u.test(await message()),"reopen from browser file input");
    await button("save");
    const reopened=await until(()=>fs.readFile(firstPath,"utf8"),"second NCAD download");
    assert.equal(reopened,original);
    await button("export");
    const output=await until(()=>fs.readFile(outputPath),"XLSX download");
    assert.equal(output.readUInt32LE(0),0x04034b50);
    assert.deepEqual(errors,[]);
    const {data}=await send("Page.captureScreenshot",{format:"png"});
    await fs.writeFile(path.join(directory,"p05-screen.png"),Buffer.from(data,"base64"));
    console.log(JSON.stringify({readyMs, devices:doc.sheet.devices.length, links:doc.sheet.links.length,
      nCADBytes:Buffer.byteLength(original), xlsxBytes:output.length, roundTrip:"byte-identical"}));
  } finally {
    socket?.close();
    if (browser.exitCode === null) {
      browser.kill();
      await Promise.race([new Promise(resolve=>browser.once("exit",resolve)),pause(3000)]);
    }
    await fs.rm(profile,{recursive:true,force:true,maxRetries:4,retryDelay:250}).catch(error=>console.warn(error.message));
  }
}
const [chrome, output] = process.argv.slice(2);
if (!chrome || !output) throw new Error("node browser-test.js <Chrome executable> <empty output directory>");
run(chrome,path.resolve(output)).catch(error=>{console.error(error);process.exitCode=1;});
