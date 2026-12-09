"use strict";

const Workbook = (() => {
  const main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
  const drawing = "http://schemas.openxmlformats.org/drawingml/2006";
  const rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
  const pack = "http://schemas.openxmlformats.org/package/2006";
  const declaration = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>';
  const pitch = 24;
  const emu = units => Math.round(units * pitch * 9525);
  const xml = value => String(value)
    .replace(/_x[0-9a-f]{4}_/gi, match => "_x005F_" + match.slice(1))
    .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]/g,
      ch => "_x" + ch.charCodeAt(0).toString(16).padStart(4, "0") + "_")
    .replace(/[&<>"'\r]/g, ch => ({
      "&":"&amp;", "<":"&lt;", ">":"&gt;", '"':"&quot;", "'":"&apos;", "\r":"&#13;"
    })[ch]);
  const tag = (name, attributes, inside = "") => {
    const attrs = Object.entries(attributes).map(([key, val]) => ' ' + key + '="' + xml(val) + '"').join("");
    return inside ? '<'+name+attrs+'>'+inside+'</'+name+'>' : '<'+name+attrs+'/>';
  };
  const solid = color => tag("a:solidFill", {}, tag("a:srgbClr", {val: color}));
  const line = (color, width = 1, dash = "solid") => tag("a:ln", {w: width * 9525},
    color ? solid(color) + tag("a:prstDash", {val: dash}) : tag("a:noFill", {}));
  const geometry = kind => tag("a:prstGeom", {prst: kind}, tag("a:avLst", {}));
  const offset = (kind, x, y) => tag("a:" + kind, {x: emu(x), y: emu(y)});
  const extent = (kind, w, h) => tag("a:" + kind, {cx: emu(w), cy: emu(h)});
  const transform = (r, flags = {}, child = false) => tag("a:xfrm", flags,
    offset("off", r.x, r.y) + extent("ext", r.w, r.h) +
    (child ? offset("chOff", 0, 0) + extent("chExt", r.w, r.h) : ""));
  const textBody = (value, rotation, size, color) => tag("xdr:txBody", {},
    tag("a:bodyPr", {rot: rotation * 60000, anchor: "ctr", wrap: "none",
      lIns: 0, rIns: 0, tIns: 0, bIns: 0}) +
    tag("a:lstStyle", {}) + tag("a:p", {},
      tag("a:pPr", {algn: "ctr"}) + tag("a:r", {},
        tag("a:rPr", {lang: "ja-JP", sz: size * 75}, solid(color) +
          tag("a:latin", {typeface: "Yu Gothic"}) + tag("a:ea", {typeface: "Yu Gothic"})) +
        tag("a:t", {}, xml(value) || " "))));
  function shapes(sheet) {
    let next = 1;
    const named = (id, name) => tag("xdr:cNvPr", {id, name});
    function shape(r, id = next++, x = r.x, y = r.y) {
      return tag("xdr:sp", {}, tag("xdr:nvSpPr", {},
        named(id, r.label || r.kind || "境界") + tag("xdr:cNvSpPr", {})) +
        tag("xdr:spPr", {}, transform({...r, x, y}) + geometry("rect") +
          (r.fill ? solid(r.fill) : tag("a:noFill", {})) + line(r.stroke, 1, r.dash)) +
        (r.label ? textBody(r.label, r.rotation ?? 0, r.size ?? 13, r.ink ?? "203044") : ""));
    }
    function segment(p, q, color, attachments = {}) {
      const [x, y] = p;
      const [endX, endY] = q;
      const bounds = {x: Math.min(x, endX), y: Math.min(y, endY), w: Math.abs(x - endX), h: Math.abs(y - endY)};
      const refs = Object.entries(attachments).map(([end, id]) => tag("a:" + end + "Cxn", {id, idx: end === "st" ? 2 : 0})).join("");
      const markup = tag("xdr:cxnSp", {}, tag("xdr:nvCxnSpPr", {},
        named(next++, "配線") + tag("xdr:cNvCxnSpPr", {}, refs)) +
        tag("xdr:spPr", {}, transform(bounds, {flipH: Number(x > endX), flipV: Number(y > endY)}) +
          geometry("line") + line(color, 2)));
      return {bounds, markup};
    }
    function marker(name, x, y) {
      return tag("xdr:" + name, {}, tag("xdr:col", {}, String(Math.floor(x))) +
        tag("xdr:colOff", {}, String(emu(x % 1))) + tag("xdr:row", {}, String(Math.floor(y))) +
        tag("xdr:rowOff", {}, String(emu(y % 1))));
    }
    function anchor(r, markup) {
      return tag("xdr:twoCellAnchor", {editAs: "oneCell"}, marker("from", r.x, r.y) +
        marker("to", r.x + r.w, r.y + r.h) + markup + tag("xdr:clientData", {}));
    }
    const bodyIds = new Map();
    const groups = sheet.devices.map(device => {
      const groupId = next++;
      const bodyId = next++;
      bodyIds.set(device.id, bodyId);
      const children = shape(device.body, bodyId, 0, 0) +
        device.parts.map(part => shape(part, next++, part.x - device.x, part.y - device.y)).join("") +
        device.boundaries.map(([p, q]) => segment(
          [p[0] - device.x, p[1] - device.y], [q[0] - device.x, q[1] - device.y], "557088").markup).join("");
      return anchor(device, tag("xdr:grpSp", {},
        tag("xdr:nvGrpSpPr", {}, named(groupId, device.label) + tag("xdr:cNvGrpSpPr", {})) +
        tag("xdr:grpSpPr", {}, transform(device, {}, true)) + children));
    });
    const links = sheet.links.flatMap(link => link.points.slice(1).map((end, index) => {
      const ids = {};
      if (link.attach && index === 0 && bodyIds.has(link.attach[0])) ids.st = bodyIds.get(link.attach[0]);
      if (link.attach && index === link.points.length - 2 && bodyIds.has(link.attach[1])) ids.end = bodyIds.get(link.attach[1]);
      const {bounds, markup} = segment(link.points[index], end, link.color, ids);
      return anchor(bounds, markup);
    }));
    return tag("xdr:wsDr", {"xmlns:xdr": drawing + "/spreadsheetDrawing", "xmlns:a": drawing},
      [...links, ...groups, ...sheet.annotations.map(r => anchor(r, shape(r)))].join(""));
  }

  function col(index) {
    let result = "";
    for (let n = index + 1; n > 0; n = Math.floor((n - 1) / 26)) {
      result = String.fromCharCode(65 + (n - 1) % 26) + result;
    }
    return result;
  }
  const address = (x, y) => col(x) + (y + 1);
  const relationships = items => tag("Relationships", {xmlns: pack + "/relationships"},
    items.map(([id, type, target]) => tag("Relationship", {Id: id, Type: rel + "/" + type, Target: target})).join(""));
  const styles = declaration + '<styleSheet xmlns="' + main + '">' +
    '<fonts count="1"><font><sz val="10"/><name val="Yu Gothic"/></font></fonts>' +
    '<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>' +
    '<fill><patternFill patternType="solid"><fgColor rgb="FFE7F3F2"/><bgColor indexed="64"/></patternFill></fill></fills>' +
    '<borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border>' +
    '<border><left style="thin"/><right style="thin"/><top style="thin"/><bottom style="thin"/><diagonal/></border></borders>' +
    '<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>' +
    '<cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>' +
    '<xf numFmtId="0" fontId="0" fillId="2" borderId="1" xfId="0" applyFill="1" applyBorder="1" applyAlignment="1">' +
    '<alignment vertical="center" wrapText="1"/></xf></cellXfs>' +
    '<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>';

  function parts(sheets, cellsOnly = false) {
    const files = {"_rels/.rels": declaration + relationships([["rId1", "officeDocument", "xl/workbook.xml"]]),
      "xl/styles.xml": styles};
    const types = [];
    const names = new Set();
    const bookRels = [["rIdStyles", "styles", "styles.xml"]];
    function part(path, category, content) {
      types.push(tag("Override", {PartName: "/" + path, ContentType: "application/vnd.openxmlformats-officedocument." + category + "+xml"}));
      files[path] = declaration + content;
    }
    types.push(tag("Override", {PartName: "/xl/styles.xml", ContentType: "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"}));
    const worksheets = sheets.map((sheet, index) => {
      const normalized = sheet.name.toUpperCase();
      if (!sheet.name || sheet.name.length > 31 || /[\\/?*[\]:\u0000-\u001f]/u.test(sheet.name) ||
          sheet.name.startsWith("'") || sheet.name.endsWith("'") || normalized === "HISTORY" || names.has(normalized)) {
        throw new Error("Excelで使用できないシート名: " + sheet.name);
      }
      names.add(normalized);
      const n = index + 1;
      const id = "rId" + n;
      const path = "worksheets/sheet" + n + ".xml";
      const hasDrawing = !cellsOnly && (sheet.devices.length || sheet.links.length || sheet.annotations.length);
      const rows = new Map();
      const cells = [...sheet.cells];
      for (const m of sheet.merges) {
        for (let y = m.y; y < m.y + m.h; y++) for (let x = m.x; x < m.x + m.w; x++) {
          if (!sheet.cells.some(cell => cell.x === x && cell.y === y)) cells.push({x, y, value: "", styled: true});
        }
      }
      for (const cell of cells.sort((a, b) => a.y - b.y || a.x - b.x)) {
        if (!rows.has(cell.y)) rows.set(cell.y, []);
        rows.get(cell.y).push(tag("c", {r: address(cell.x, cell.y), t: "inlineStr", s: cell.styled ? 1 : 0},
          tag("is", {}, tag("t", {"xml:space": "preserve"}, xml(cell.value)))));
      }
      const merges = sheet.merges.map(m => tag("mergeCell", {ref: address(m.x, m.y) + ":" + address(m.x + m.w - 1, m.y + m.h - 1)}));
      const width = Math.max(1, sheet.width);
      part("xl/" + path, "spreadsheetml.worksheet", tag("worksheet", {xmlns: main, "xmlns:r": rel},
        tag("sheetFormatPr", {defaultRowHeight: 18}) +
        tag("cols", {}, tag("col", {min: 1, max: width, width: 3.43, customWidth: 1})) +
        tag("sheetData", {}, [...rows].map(([y, row]) => tag("row", {r: y + 1}, row.join(""))).join("")) +
        (merges.length ? tag("mergeCells", {count: merges.length}, merges.join("")) : "") +
        (hasDrawing ? tag("drawing", {"r:id": "rIdDraw"}) : "")));
      if (hasDrawing) {
        part("xl/drawings/drawing" + n + ".xml", "drawing", shapes(sheet));
        files["xl/worksheets/_rels/sheet" + n + ".xml.rels"] =
          declaration + relationships([["rIdDraw", "drawing", "../drawings/drawing" + n + ".xml"]]);
      }
      bookRels.push([id, "worksheet", path]);
      return tag("sheet", {name: sheet.name, sheetId: n, "r:id": id});
    });
    part("xl/workbook.xml", "spreadsheetml.sheet.main",
      tag("workbook", {xmlns: main, "xmlns:r": rel}, tag("sheets", {}, worksheets.join(""))));
    files["xl/_rels/workbook.xml.rels"] = declaration + relationships(bookRels);
    files["[Content_Types].xml"] = declaration + tag("Types", {xmlns: pack + "/content-types"},
      tag("Default", {Extension: "rels", ContentType: "application/vnd.openxmlformats-package.relationships+xml"}) +
      tag("Default", {Extension: "xml", ContentType: "application/xml"}) + types.join(""));
    return files;
  }

  // ZIP with stored UTF-8 entries. Both entry headers carry CRC-32 and exact byte sizes.
  const crcTable = Uint32Array.from({length: 256}, (_, n) => {
    for (let bit = 0; bit < 8; bit++) n = (n >>> 1) ^ (n & 1 ? 0xedb88320 : 0);
    return n >>> 0;
  });
  function zip(files) {
    const encode = new TextEncoder();
    const data = [], directory = [];
    let offset = 0, size = 0;
    for (const [path, value] of Object.entries(files)) {
      const name = encode.encode(path), bytes = encode.encode(value);
      let crc = 0xffffffff;
      for (const byte of bytes) crc = (crc >>> 8) ^ crcTable[(crc ^ byte) & 255];
      crc = (crc ^ 0xffffffff) >>> 0;
      const header = new Uint8Array(30 + name.length);
      const h = new DataView(header.buffer);
      const u16 = (i, n) => h.setUint16(i, n, true);
      const u32 = (i, n) => h.setUint32(i, n, true);
      u32(0, 0x04034b50); u16(4, 20); u16(6, 0x800); u16(12, 33);
      u32(14, crc); u32(18, bytes.length); u32(22, bytes.length); u16(26, name.length);
      header.set(name, 30);
      const central = new Uint8Array(46 + name.length);
      const c = new DataView(central.buffer);
      c.setUint32(0, 0x02014b50, true);
      c.setUint16(4, 20, true);
      central.set(header.subarray(4, 30), 6);
      c.setUint32(42, offset, true);
      central.set(name, 46);
      data.push(header, bytes);
      directory.push(central);
      offset += header.length + bytes.length;
      size += central.length;
    }
    const end = new Uint8Array(22), view = new DataView(end.buffer);
    view.setUint32(0, 0x06054b50, true);
    view.setUint16(8, directory.length, true);
    view.setUint16(10, directory.length, true);
    view.setUint32(12, size, true);
    view.setUint32(16, offset, true);
    const result = new Uint8Array(offset + size + end.length);
    let pos = 0;
    for (const block of [...data, ...directory, end]) { result.set(block, pos); pos += block.length; }
    return result;
  }
  return {pitch, parts, zip, build: (sheets, cellsOnly) => zip(parts(sheets, cellsOnly))};
})();
if (typeof module !== "undefined") module.exports = Workbook;
