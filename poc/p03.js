"use strict";
const fs = require("node:fs");
const path = require("node:path");
const Workbook = require("./xlsx");

const rect = (x, y, w, h, props = {}) => ({x, y, w, h, ...props});
function group(id, label, x, y) {
  return {
    id, label, x, y, w: 6, h: 6,
    body: rect(x, y, 6, 6, {fill: "E8F5F4", stroke: "557088"}),
    parts: [
      rect(x, y + 2, 4, 2, {label}),
      rect(x, y, 2, 2, {label: "上位", rotation: -90, size: 11}),
      rect(x + 2, y, 2, 2, {label: "管理", rotation: -90, size: 11}),
      rect(x, y + 4, 2, 2, {label: "下位", rotation: -90, size: 11}),
      rect(x + 4, y + 2, 2, 2, {label: "右側", size: 11})
    ],
    boundaries: [
      [[x, y + 2], [x + 4, y + 2]], [[x + 2, y], [x + 2, y + 2]],
      [[x + 4, y], [x + 4, y + 2]], [[x, y + 4], [x + 2, y + 4]],
      [[x + 2, y + 4], [x + 2, y + 6]], [[x + 4, y + 2], [x + 6, y + 2]],
      [[x + 4, y + 2], [x + 4, y + 4]], [[x + 4, y + 4], [x + 6, y + 4]]
    ]
  };
}
function fixture() {
  return [{
    name: "接続図", width: 25,
    cells: [{x: 1, y: 0, value: "編集できる構成図", styled: true}, {x: 1, y: 2, value: "=1+1"}],
    merges: [rect(1, 0, 8, 2)],
    devices: [group("a", "スイッチ", 2, 4), group("b", "サーバー", 16, 12)],
    links: [
      {points: [[5,10],[19,12]], color: "16756F", attach: ["a", "b"]},
      {points: [[8,7],[12,7],[12,11],[17,11],[17,12]], color: "41689C"}
    ],
    annotations: [
      rect(10, 6, 4, 2, {label: "LAG", stroke: "41689C", dash: "dash"}),
      rect(9, 3, 5, 1, {label: "VLAN 120", fill: "FFF0CE", stroke: "BC8634"}),
      rect(1, 15, 8, 2, {label: "凡例  接続", fill: "E8F5F4", stroke: "557088"})
    ]
  }, {
    name: "凡例", width: 8,
    cells: [{x: 0, y: 0, value: "編集可否を記録", styled: true}],
    merges: [rect(0, 0, 8, 1)], devices: [], links: [], annotations: []
  }];
}
if (require.main === module) {
  const target = process.argv[2];
  if (!target) throw new Error("node p03.js <出力先フォルダー>");
  fs.mkdirSync(target, {recursive: true});
  fs.writeFileSync(path.join(target, "p03-native.xlsx"), Workbook.build(fixture()));
  fs.writeFileSync(path.join(target, "p03-cells.xlsx"), Workbook.build(fixture(), true));
  const parts = Workbook.parts(fixture());
  for (const [name, source] of Object.entries(parts)) {
    const file = path.join(target, "parts", name);
    fs.mkdirSync(path.dirname(file), {recursive: true});
    fs.writeFileSync(file, source);
  }
}
module.exports = fixture;
