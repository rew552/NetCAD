"use strict";
const Model = (() => {
  const width = 40, height = 28;
  const sides = {top: [0, -1], bottom: [0, 1], left: [-1, 0], right: [1, 0]};
  const colors = {switch: "DCF2EE", server: "E7EFFB", storage: "F4EAF9"};
  const labels = {switch: "スイッチ", server: "サーバー", storage: "ストレージ"};
  const ink = "557088", cable = "16756F";
  const id = () => globalThis.crypto.randomUUID();
  const reject = message => { throw new Error(message); };
  const equal = (a, b) => a[0] === b[0] && a[1] === b[1];
  const score = (a, b) => Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]);
  const inside = (point, r) => point[0] >= r.x && point[0] < r.x + r.w &&
    point[1] >= r.y && point[1] < r.y + r.h;
  const enclosed = (outer, inner) => inside([inner.x, inner.y], outer) &&
    inside([inner.x + inner.w - 1, inner.y + inner.h - 1], outer);
  const overlap = (a, b) => a.x < b.x + b.w && a.x + a.w > b.x &&
    a.y < b.y + b.h && a.y + a.h > b.y;
  const pointOK = (p, cell = false) => Array.isArray(p) && p.length === 2 &&
    p.every(Number.isInteger) && p[0] >= 0 && p[1] >= 0 &&
    p[0] <= width - Number(cell) && p[1] <= height - Number(cell);
  const boundsOK = r => Number.isInteger(r.w) && Number.isInteger(r.h) && r.w > 0 && r.h > 0 &&
    pointOK([r.x, r.y], true) && pointOK([r.x + r.w, r.y + r.h]);
  const stringOK = (value, max) => typeof value === "string" && value.length <= max &&
    !/[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]/u.test(value) &&
    (typeof value.isWellFormed !== "function" || value.isWellFormed());
  const blank = () => ({schemaVersion: 1, sheet: {id: id(), name: "構成図",
    cells: [], merges: [], devices: [], links: [], annotations: []}});
  function dimensions(ports, label, previousBands = {}) {
    const bands = {};
    const counts = {};
    for (const side of Object.keys(sides)) {
      const entries = ports.filter(port => port.side === side);
      counts[side] = entries.length;
      bands[side] = entries.length ? Math.max(2, previousBands[side] ?? 0, Math.ceil((Math.max(
        ...entries.map(port => Array.from(port.label).length * 11)) + 10) / 24)) : 0;
    }
    return {bands, w: Math.max(2 * counts.top, 2 * counts.bottom,
      bands.left + bands.right + Math.max(4, Math.ceil((label.length * 14 + 12) / 24))),
    h: bands.top + bands.bottom + Math.max(2, counts.left * 2, counts.right * 2)};
  }
  function device(kind, x, y, spec) {
    const label = labels[kind];
    const ports = spec.map(([side, label]) => ({id: id(), side, label}));
    return {id: id(), kind, x, y, label, ports, ...dimensions(ports, label)};
  }
  function portLayout(d) {
    const counts = {top: 0, bottom: 0, left: 0, right: 0};
    return d.ports.map(port => {
      const {side} = port;
      const i = counts[side]++ * 2, depth = d.bands[side];
      const vertical = side === "top" || side === "bottom";
      const x = d.x + (vertical ? i : side === "right" ? d.w - depth : 0);
      const y = d.y + (vertical ? side === "bottom" ? d.h - depth : 0 : d.bands.top + i);
      const r = {x, y, w: vertical ? 2 : depth, h: vertical ? depth : 2};
      return {...port, ...r, size: 11, kind: "port", rotation: vertical ? -90 : 0,
        point: vertical ? [x + 1, side === "top" ? y : y + depth] : [side === "left" ? x : x + depth, y + 1]};
    });
  }
  function endpoint(sheet, ref) {
    if (Object.hasOwn(ref, "point")) return {point: ref.point, direction: [0, 0]};
    const d = sheet.devices.find(d => d.id === ref.deviceId);
    const port = d && portLayout(d).find(p => p.id === ref.portId);
    if (!port) reject("接続先のポートが見つかりません");
    return {point: port.point, direction: sides[port.side]};
  }

  function validate(doc) {
    const keys = (value, allowed) => {
      if (!value || Object.getPrototypeOf(value) !== Object.prototype ||
          Object.keys(value).some(key => !allowed.split(" ").includes(key))) reject("未知の項目があります");
    };
    keys(doc, "schemaVersion sheet");
    if (doc.schemaVersion !== 1) reject("この文書のバージョンには対応していません");
    const s = doc.sheet;
    keys(s, "id name devices links annotations cells merges");
    const ids = new Set();
    function uid(value) {
      if (typeof value !== "string" || !/^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(value) ||
          ids.has(value.toLowerCase())) reject("ID が不正または重複しています");
      ids.add(value.toLowerCase());
    }
    uid(s.id);
    if (!stringOK(s.name, 31) || !s.name) reject("シート名が不正です");
    for (const [list, max] of [[s.cells,width * height],[s.merges,100],[s.devices,100],[s.links,200],[s.annotations,40]]) {
      if (!Array.isArray(list) || list.length > max) reject("文書の要素数が上限を超えています");
    }
    for (const d of s.devices) {
      keys(d, "id kind x y w h label ports bands");
      keys(d.bands, "top bottom left right");
      uid(d.id);
      if (!Object.hasOwn(colors, d.kind) || !boundsOK(d) || !stringOK(d.label, 40) ||
          !Array.isArray(d.ports) || d.ports.length > 48) reject("機器が不正です");
      for (const p of d.ports) {
        keys(p, "id side label");
        uid(p.id);
        if (!Object.hasOwn(sides, p.side) || !stringOK(p.label, 20) || /[\r\n]/u.test(p.label)) reject("ポートが不正です");
      }
      const min = dimensions(d.ports, d.label, d.bands);
      if (Object.keys(sides).some(side => !Number.isInteger(d.bands[side]) || d.bands[side] !== min.bands[side]) ||
          d.w < min.w || d.h < min.h) {
        reject("ポート帯または機器外形が不正です");
      }
    }
    for (const annotation of s.annotations) {
      keys(annotation, "id kind x y w h label");
      uid(annotation.id);
      if (!["legend", "lag", "vlan"].includes(annotation.kind) ||
          !boundsOK(annotation) || !stringOK(annotation.label, 80)) reject("注記が不正です");
    }
    const usedCells = new Set();
    for (const cell of s.cells) {
      keys(cell, "x y value styled");
      const cellKey = cell.x + "," + cell.y;
      if (!pointOK([cell.x, cell.y], true) || !stringOK(cell.value, 1024) ||
          typeof cell.styled !== "boolean" || usedCells.has(cellKey)) reject("セルが不正です");
      usedCells.add(cellKey);
    }
    for (const [index, merge] of s.merges.entries()) {
      keys(merge, "x y w h");
      if (!boundsOK(merge) || merge.w * merge.h < 2 || s.merges.slice(0,index).some(m => overlap(m, merge)) ||
          s.cells.some(c => inside([c.x,c.y], merge) && (c.x !== merge.x || c.y !== merge.y))) reject("セル結合が不正です");
    }
    for (const link of s.links) {
      keys(link, "id from to mode via points warning color");
      uid(link.id);
      for (const ref of [link.from, link.to]) {
        keys(ref, Object.hasOwn(ref ?? {}, "point") ? "point" : "deviceId portId");
        if (!pointOK(endpoint(s, ref).point)) reject("端点が不正です");
      }
      if (!["straight", "orthogonal"].includes(link.mode) || !Array.isArray(link.via) ||
          link.via.length > 16 || !link.via.every(p => pointOK(p)) || !Array.isArray(link.points) ||
          link.points.length < 2 || link.points.length > 1500 || !link.points.every(p => pointOK(p)) ||
          !equal(link.points[0], endpoint(s, link.from).point) ||
          !equal(link.points.at(-1), endpoint(s, link.to).point) || typeof link.warning !== "boolean" ||
          typeof link.color !== "string" || !/^[A-F0-9]{6}$/u.test(link.color) ||
          (link.mode === "straight" && (link.points.length !== 2 || link.via.length)) ||
          (link.mode === "orthogonal" && link.points.slice(1).some((p, i) =>
            p[0] !== link.points[i][0] && p[1] !== link.points[i][1]))) reject("配線経路が不正です");
    }
    return doc;
  }
  function serialize(doc) {
    validate(doc);
    const ordered = value => {
      if (Array.isArray(value)) return value.map(ordered);
      if (!value || typeof value !== "object") return value;
      return Object.fromEntries(Object.keys(value).sort().map(key => [key, ordered(value[key])]));
    };
    const copy = structuredClone(doc);
    copy.sheet.cells.sort((a, b) => a.y - b.y || a.x - b.x);
    return JSON.stringify(ordered(copy), null, 2) + "\n";
  }
  function parse(source) {
    if (source.length > 2_000_000) reject("ファイルが大きすぎます");
    return validate(JSON.parse(source));
  }

  function simplify(points) {
    const result = [];
    for (const p of points) {
      if (result.length && equal(p, result.at(-1))) continue;
      if (result.length >= 2 && score(result.at(-2), result.at(-1)) + score(result.at(-1), p) === score(result.at(-2), p) &&
          (result.at(-2)[0] === result.at(-1)[0] && result.at(-1)[0] === p[0] ||
           result.at(-2)[1] === result.at(-1)[1] && result.at(-1)[1] === p[1])) result.pop();
      result.push(p);
    }
    return result.length < 2 ? [points[0], points.at(-1)] : result;
  }
  function blocked(sheet, a, b) {
    return sheet.devices.some(d => Math.min(a[1], b[1]) <= d.y + d.h && Math.max(a[1], b[1]) >= d.y &&
      Math.min(a[0], b[0]) <= d.x + d.w && Math.max(a[0], b[0]) >= d.x);
  }
  function search(sheet, start, end) {
    if (equal(start, end)) return [start];
    const queue = [start], previous = new Map([[String(start), null]]);
    for (let i = 0; i < queue.length; i++) {
      const p = queue[i];
      for (const [dx, dy] of Object.values(sides)) {
        const next = [p[0] + dx, p[1] + dy], key = String(next);
        if (!pointOK(next) || previous.has(key) || blocked(sheet, p, next)) continue;
        previous.set(key, p);
        if (equal(end, next)) {
          const path = [next];
          while (previous.get(String(path.at(-1)))) path.push(previous.get(String(path.at(-1))));
          return path.reverse();
        }
        queue.push(next);
      }
    }
    return null;
  }
  function route(sheet, link) {
    const {point: a, direction: da} = endpoint(sheet, link.from);
    const {point: b, direction: db} = endpoint(sheet, link.to);
    if (link.mode === "straight") return {...link, points: [a, b], warning: false};
    const lead = (p, d) => [p[0] + d[0], p[1] + d[1]];
    const aa = lead(a, da), bb = lead(b, db);
    let warning = !pointOK(aa) || !pointOK(bb);
    const targets = [pointOK(aa) ? aa : a, ...link.via, pointOK(bb) ? bb : b];
    const points = [a, targets[0]];
    for (let i = 1; i < targets.length; i++) {
      const p = targets[i - 1], q = targets[i];
      const found = search(sheet, p, q);
      if (found) points.push(...found.slice(1));
      else {
        warning = true;
        points.push([q[0], p[1]], q);
      }
    }
    return {...link, points: simplify([...points, b]), warning};
  }
  function putCell(s, x, y, value, styled) {
    if (!pointOK([x, y], true) || !stringOK(value, 1024)) reject("セルの位置または文字が不正です");
    const merge = s.merges.find(m => inside([x, y], m));
    if (merge) ({x, y} = merge);
    const i = s.cells.findIndex(c => c.x === x && c.y === y);
    const cell = {x, y, value, styled: styled ?? s.cells[i]?.styled ?? false};
    if (i >= 0) s.cells.splice(i, 1);
    if (value || cell.styled) s.cells.push(cell);
  }
  function adjustAxis(s, {axis, at, delta}) {
    if (!["x", "y"].includes(axis) || ![1, -1].includes(delta) ||
        !Number.isInteger(at) || at < 0 || at >= (axis === "x" ? width : height)) reject("行列が不正です");
    const dimension = axis === "x" ? "w" : "h", coord = axis === "x" ? 0 : 1;
    const shift = n => n > at || n === at && delta === 1 ? n + delta : n;
    for (const r of [...s.devices, ...s.annotations]) r[axis] = shift(r[axis]);
    for (const m of s.merges) {
      if (m[axis] < at && at < m[axis] + m[dimension] || delta < 0 && at === m[axis]) m[dimension] += delta;
      m[axis] = shift(m[axis]);
    }
    s.merges = s.merges.filter(m => m.w > 0 && m.h > 0 && m.w * m.h > 1);
    if (delta < 0) s.cells = s.cells.filter(c => c[axis] !== at);
    for (const c of s.cells) c[axis] = shift(c[axis]);
    const map = p => p.map((v, i) => i === coord ? shift(v) : v);
    for (const link of s.links) {
      for (const ref of [link.from, link.to]) if (ref.point) ref.point = map(ref.point);
      link.via = link.via.map(map);
      link.points = link.points.map(map);
    }
    s.links = s.links.map(link => route(s, link));
  }
  function selectCopy(s, range) {
    const devices = s.devices.filter(d => enclosed(range, d));
    const included = new Set(devices.map(d => d.id));
    const links = s.links.filter(l => [l.from, l.to].every(r => r.point ? inside(r.point, range) : included.has(r.deviceId)) &&
      l.points.every(p => inside(p, range)));
    return structuredClone({range, devices, links, cells: s.cells.filter(c => inside([c.x,c.y], range)),
      merges: s.merges.filter(m => enclosed(range, m)),
      annotations: s.annotations.filter(a => enclosed(range,a))});
  }

  function execute(doc, cmd) {
    const next = structuredClone(doc), s = next.sheet;
    const object = [...s.devices, ...s.annotations].find(d => d.id === cmd.id);
    const link = s.links.find(l => l.id === cmd.id);
    const reroute = predicate => { s.links = s.links.map(l => predicate(l) ? route(s, l) : l); };
    switch (cmd.type) {
      case "cell":
        putCell(s, cmd.x, cmd.y, cmd.value, cmd.styled);
        break;
      case "merge": {
        const r = cmd.range;
        if (s.cells.some(c => inside([c.x,c.y], r) && (c.x !== r.x || c.y !== r.y) && c.value) &&
            !cmd.confirmed) reject("結合で失われる文字があります");
        s.cells = s.cells.filter(c => !inside([c.x,c.y], r) || c.x === r.x && c.y === r.y);
        s.merges.push(r);
        break;
      }
      case "axis":
        adjustAxis(s, cmd);
        break;
      case "add": {
        if (!Object.hasOwn(labels, cmd.kind)) reject("機器の種類が不正です");
        const ports = cmd.kind === "switch" ? [["bottom","GE1"],["bottom","GE2"],["bottom","TE3"],["right","管理"]] : [["top","GE1"]];
        const d = device(cmd.kind, cmd.x, cmd.y, ports);
        s.devices.push(d);
        reroute(l => l.mode === "orthogonal" && l.points.slice(1).some((p, i) => blocked({devices:[d]}, p, l.points[i])));
        break;
      }
      case "label": {
        if (!object) reject("図形を選択してください");
        const port = object.ports?.find(p => p.id === cmd.portId);
        if (cmd.portId && !port) reject("ポートが見つかりません");
        if (!stringOK(cmd.value, port ? 20 : object.ports ? 40 : 80)) reject("文字数の上限を超えています");
        if (port) port.label = cmd.value;
        else object.label = cmd.value;
        if (object.ports) {
          const min = dimensions(object.ports, object.label, object.bands);
          object.bands = min.bands;
          object.w = Math.max(object.w, min.w);
          object.h = Math.max(object.h, min.h);
          reroute(l => [l.from, l.to].some(r => r.deviceId === object.id &&
            !equal(endpoint(s,r).point, endpoint(doc.sheet,r).point)));
        }
        break;
      }
      case "move":
        if (!object) reject("図形を選択してください");
        object.x = cmd.x;
        object.y = cmd.y;
        reroute(l => [l.from,l.to].some(r => r.deviceId === object.id) ||
          (object.ports && l.mode === "orthogonal" && l.points.slice(1).some((p,i) =>
            blocked({devices:[object]}, p, l.points[i]))));
        break;
      case "wire":
        s.links.push(route(s, {id: id(), from: cmd.from, to: cmd.to,
          mode: cmd.mode ?? "orthogonal", via: [], color: cable}));
        break;
      case "waypoint":
        if (!link || link.mode !== "orthogonal") reject("直交配線を選択してください");
        link.via = cmd.point ? [cmd.point] : [];
        Object.assign(link, route(s, link));
        break;
      case "paste": {
        const {range, cells, merges, devices, links, annotations} = cmd.copy;
        const dx = cmd.x - range.x, dy = cmd.y - range.y;
        const shift = r => ({...r, x: r.x + dx, y: r.y + dy});
        const point = p => [p[0] + dx, p[1] + dy];
        const ids = new Map();
        const assign = old => { const fresh = id(); ids.set(old, fresh); return fresh; };
        for (const c of cells) {
          const {x,y} = shift(c);
          putCell(s, x, y, c.value, c.styled);
        }
        s.merges.push(...merges.map(shift));
        s.devices.push(...devices.map(d => ({...shift(d), id: assign(d.id),
          ports: d.ports.map(p => ({...p, id: assign(p.id)}))})));
        s.annotations.push(...annotations.map(a => ({...shift(a), id: assign(a.id)})));
        const ref = r => r.point ? {point: point(r.point)} : {deviceId: ids.get(r.deviceId), portId: ids.get(r.portId)};
        s.links.push(...links.map(l => ({...l, id: id(), from: ref(l.from), to: ref(l.to),
          points: l.points.map(point), via: l.via.map(point)})));
        break;
      }
      default:
        reject("未対応の操作です");
    }
    return validate(next);
  }

  function render(doc) {
    const s = doc.sheet;
    const devices = s.devices.map(d => {
      const ports = portLayout(d);
      const segments = new Map();
      function edge(x1,y1,x2,y2) {
        const outer = x1 === x2 && (x1 === d.x || x1 === d.x+d.w) ||
          y1 === y2 && (y1 === d.y || y1 === d.y+d.h);
        if (!outer) segments.set([x1,y1,x2,y2].join(","), [[x1,y1],[x2,y2]]);
      }
      for (const {x,y,w,h} of ports) {
        edge(x,y,x+w,y); edge(x,y+h,x+w,y+h); edge(x,y,x,y+h); edge(x+w,y,x+w,y+h);
      }
      const {top,bottom,left,right} = d.bands;
      return {...d, body:{x:d.x,y:d.y,w:d.w,h:d.h,fill:colors[d.kind],stroke:ink},
        parts:[{kind:"label", x:d.x+left,y:d.y+top,w:d.w-left-right,h:d.h-top-bottom,label:d.label,size:14}, ...ports],
        boundaries:[...segments.values()]};
    });
    const annotations = s.annotations.map(a => ({...a, stroke:ink, size: 12,
      ...(a.kind === "lag" ? {dash:"dash"} : {fill:a.kind === "vlan" ? "FFF0CE" : "EDF6F5"})}));
    const max = Math.max(1, ...s.cells.map(c=>c.x+1), ...[...s.merges,...devices,...annotations].map(r=>r.x+r.w),
      ...s.links.map(l=>Math.max(...l.points.map(p=>p[0]))));
    return {name:s.name,width:max,cells:s.cells,merges:s.merges,devices,annotations,links:s.links};
  }
  function example() {
    const doc = blank(), s = doc.sheet;
    s.cells.push({x:2,y:1,value:"検証ラボ　構成図",styled:true});
    s.merges.push({x:2,y:1,w:14,h:2});
    const sw = device("switch",15,5,[["top","管理"],["bottom","GE1"],["bottom","GE2"],
      ["bottom","TE3"],["left","監視"],["right","上位"]]);
    sw.w = 12;
    const server = device("server",4,18,[["top","GE1"]]);
    const app = device("server",16,18,[["top","GE1"]]);
    app.label = "アプリ";
    const storage = device("storage",27,18,[["top","TE1"]]);
    s.devices.push(sw, server, app, storage);
    for (const [i, target] of [server, app, storage].entries()) {
      const ref = (d, p) => ({deviceId:d.id,portId:p.id});
      s.links.push(route(s, {id:id(),from:ref(sw,sw.ports[i+1]),to:ref(target,target.ports[0]),
        mode:"orthogonal",via:[],color:cable}));
    }
    s.annotations.push({id:id(),kind:"legend",x:2,y:24,w:12,h:2,label:"凡例　実線：機器間接続"});
    return validate(doc);
  }
  function editor(initial) {
    let current = validate(initial);
    const undo = [], redo = [];
    return { get doc() { return current; },
      get canUndo() { return undo.length > 0; }, get canRedo() { return redo.length > 0; },
      apply(cmd) {
        const changed = execute(current, cmd);
        undo.push(current);
        if (undo.length > 50) undo.shift();
        current = changed;
        redo.length = 0;
      },
      undo() { if (undo.length) { redo.push(current); current = undo.pop(); } },
      redo() { if (redo.length) { undo.push(current); current = redo.pop(); } }};
  }
  return {width,height,blank,example,editor,render,serialize,parse,selectCopy,inside,labels};
})();
if (typeof module !== "undefined") module.exports = Model;
