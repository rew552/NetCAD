"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const Model = require("./model");
const Workbook = require("./xlsx");

test("move updates connected endpoints and restores every field on undo", () => {
  const draft = Model.editor(Model.example());
  const original = Model.serialize(draft.doc);
  const [sw] = draft.doc.sheet.devices;
  const before = draft.doc.sheet.links.map(link => link.points[0]);
  draft.apply({type:"move",id:sw.id,x:sw.x+2,y:sw.y+1});
  assert.deepEqual(draft.doc.sheet.links.map(link => link.points[0]),before.map(([x,y])=>[x+2,y+1]));
  const moved = Model.serialize(draft.doc);
  assert.equal(Model.serialize(Model.parse(moved)),moved);
  draft.undo();
  assert.equal(Model.serialize(draft.doc),original);
  draft.redo();
  assert.equal(Model.serialize(draft.doc),moved);
});

test("range copy retains fully enclosed objects and remaps internal references", () => {
  const draft = Model.editor(Model.blank());
  draft.apply({type:"add",kind:"server",x:1,y:5});
  draft.apply({type:"add",kind:"storage",x:8,y:5});
  draft.apply({type:"add",kind:"server",x:16,y:5});
  const [a,b,c]=draft.doc.sheet.devices;
  const ref = d => ({deviceId:d.id,portId:d.ports[0].id});
  draft.apply({type:"wire",from:ref(a),to:ref(b),mode:"straight"});
  draft.apply({type:"wire",from:ref(b),to:ref(c),mode:"straight"});
  const copy = Model.selectCopy(draft.doc.sheet,{x:0,y:3,w:18,h:6});
  assert.equal(copy.devices.length,2);
  assert.equal(copy.links.length,1);
  draft.apply({type:"paste",x:1,y:14,copy});
  const {devices,links} = draft.doc.sheet;
  assert.equal(devices.length,5);
  assert.equal(links.length,3);
  assert.deepEqual(links.at(-1).from,ref(devices[3]));
  assert.deepEqual(links.at(-1).to,ref(devices[4]));
  assert.notEqual(devices[3].id,a.id);
  assert.notEqual(devices[3].ports[0].id,a.ports[0].id);
});

test("invalid input or an overflowing operation leaves the active document intact", () => {
  const draft = Model.editor(Model.example());
  const original = Model.serialize(draft.doc);
  assert.throws(()=>draft.apply({type:"add",kind:"server",x:39,y:27}),/機器/u);
  assert.throws(()=>draft.apply({type:"merge",range:{x:0,y:0,w:5,h:4}}),/失われる/u);
  assert.equal(Model.serialize(draft.doc),original);
  const changed=JSON.parse(original);
  changed.sheet.links[0].from.portId = changed.sheet.devices[1].ports[0].id;
  assert.throws(()=>Model.parse(JSON.stringify(changed)),/接続先/u);
  assert.throws(()=>Model.parse(original.replace('"schemaVersion": 1','"schemaVersion": 2')),/バージョン/u);
});

test("grid insertion and saved manual route round trip", () => {
  const draft=Model.editor(Model.example());
  const original=Model.serialize(draft.doc);
  draft.apply({type:"axis",axis:"y",at:3,delta:1});
  assert.equal(draft.doc.sheet.devices[0].y,6);
  assert.equal(draft.doc.sheet.devices[0].w,12);
  draft.undo();
  assert.equal(Model.serialize(draft.doc),original);
  const [link]=draft.doc.sheet.links;
  draft.apply({type:"waypoint",id:link.id,point:[10,14]});
  const data=Model.parse(Model.serialize(draft.doc));
  assert.deepEqual(data.sheet.links[0].via,[[10,14]]);
  assert.deepEqual(data.sheet.links[0].points,draft.doc.sheet.links[0].points);
});

test("rendered port pitch, shared edges and anchors are preserved in DrawingML", () => {
  const sheet=Model.render(Model.example());
  const sw=sheet.devices[0];
  const ports=sw.parts.filter(p=>p.side==="bottom");
  assert.deepEqual(ports.map(p=>[p.w,p.rotation]),[[2,-90],[2,-90],[2,-90]]);
  assert.equal(ports[1].point[0]-ports[0].point[0],2);
  const boundary=sw.boundaries.filter(([p,q])=>p[0]===ports[1].x && q[0]===p[0] && p[1]===ports[1].y);
  assert.equal(boundary.length,1);
  const parts=Workbook.parts([sheet]);
  assert.match(parts["xl/drawings/drawing1.xml"],/rot="-5400000"/u);
  assert.equal(Object.keys(parts).some(p=>p.startsWith("xl/media/")),false);
});

test("shortening a port name keeps its ID, expanded band, and outer dimensions", () => {
  const draft = Model.editor(Model.example());
  const sw = draft.doc.sheet.devices[0], port = sw.ports[0];
  draft.apply({type:"label",id:sw.id,portId:port.id,value:"日本語の長いポート名称"});
  const expanded = draft.doc.sheet.devices[0];
  assert.ok(expanded.bands.top > sw.bands.top);
  draft.apply({type:"label",id:sw.id,portId:port.id,value:"上位"});
  const shortened = draft.doc.sheet.devices[0];
  assert.equal(shortened.ports[0].id,port.id);
  assert.deepEqual(shortened.bands,expanded.bands);
  assert.equal(shortened.h,expanded.h);
});
