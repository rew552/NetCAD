(() => {
  "use strict";
  const $ = id => document.getElementById(id);
  const canvas = $("canvas"), input = $("label"), status = $("status");
  const ctx = canvas.getContext("2d");
  const pitch = Workbook.pitch, left = 36, top = 26;
  const canvasWidth = left + Model.width * pitch + 1, canvasHeight = top + Model.height * pitch + 1;
  let editor = Model.editor(Model.blank()), selected = null, gesture = null, edit = null, wireStart = null;
  let tool = null, copied = null, copyText = null, saved = Model.serialize(editor.doc);
  let composition = false, view;
  function tell(message, error = false) { status.textContent = message; status.classList.toggle("error", error); }
  function guarded(action) {
    try { return action(); } catch (err) { tell(err.message, true); return undefined; }
  }
  const px = x => left + x * pitch, py = y => top + y * pitch;
  const coord = (event, snap) => {
    const r = canvas.getBoundingClientRect();
    return [snap((event.clientX - r.left - left)/pitch), snap((event.clientY - r.top - top)/pitch)];
  };
  const validCell = ([x,y]) => x >= 0 && x < Model.width && y >= 0 && y < Model.height;
  const range = (a,b) => ({x:Math.min(a[0],b[0]), y:Math.min(a[1],b[1]),
    w:Math.abs(a[0]-b[0])+1, h:Math.abs(a[1]-b[1])+1});
  const onset = r => [r.x,r.y];
  function col(n) { return n < 26 ? String.fromCharCode(65+n) : "A"+String.fromCharCode(65+n-26); }
  function text(value, x, y, {size = 13, rotation = 0, color = "#203044", align = "center"} = {}) {
    ctx.save();
    ctx.translate(x,y);
    ctx.rotate(rotation * Math.PI / 180);
    ctx.font = size + 'px "Yu Gothic UI", sans-serif';
    ctx.fillStyle = color;
    ctx.textAlign = align;
    ctx.textBaseline = "middle";
    const lines = value.split(/\r?\n/u);
    lines.forEach((line, i) => ctx.fillText(line, 0, (i - (lines.length-1)/2) * (size+2)));
    ctx.restore();
  }
  function box(r, {fill, stroke, dash} = {}) {
    const x = px(r.x), y = py(r.y), w = r.w * pitch, h = r.h * pitch;
    if (fill) { ctx.fillStyle = "#" + fill; ctx.fillRect(x,y,w,h); }
    if (stroke) {
      ctx.strokeStyle = "#" + stroke; ctx.lineWidth = 1; ctx.setLineDash(dash ? [5,4] : []);
      ctx.strokeRect(x+.5,y+.5,w,h); ctx.setLineDash([]);
    }
  }
  function poly(points,color,width = 1) {
    ctx.beginPath();
    points.forEach(([x,y],i) => i ? ctx.lineTo(px(x)+.5,py(y)+.5) : ctx.moveTo(px(x)+.5,py(y)+.5));
    ctx.strokeStyle = "#" + color; ctx.lineWidth = width; ctx.stroke();
  }
  function refresh() {
    const dpi = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(canvasWidth*dpi) || canvas.height !== Math.round(canvasHeight*dpi)) {
      canvas.width = Math.round(canvasWidth*dpi);
      canvas.height = Math.round(canvasHeight*dpi);
      canvas.style.width = canvasWidth + "px"; canvas.style.height = canvasHeight + "px";
    }
    ctx.setTransform(dpi,0,0,dpi,0,0);
    ctx.fillStyle = "#fff"; ctx.fillRect(0,0,canvasWidth,canvasHeight);
    ctx.fillStyle = "#f0f5f9"; ctx.fillRect(0,0,canvasWidth,top); ctx.fillRect(0,0,left,canvasHeight);
    view = Model.render(editor.doc);
    for (let x=0; x<=Model.width; x++) {
      poly([[x,0],[x,Model.height]],"DCE5EC");
      if (x<Model.width) text(col(x),px(x+.5),top/2,{size:11,color:"#4b6177"});
    }
    for (let y=0; y<=Model.height; y++) {
      poly([[0,y],[Model.width,y]],"DCE5EC");
      if (y<Model.height) text(String(y+1),left/2,py(y+.5),{size:11,color:"#4b6177"});
    }
    for (const m of view.merges) box(m,{fill:"F4FAF9",stroke:"B7CCD6"});
    for (const cell of view.cells) {
      const m = view.merges.find(m => m.x === cell.x && m.y === cell.y) ?? {x:cell.x,y:cell.y,w:1,h:1};
      if (cell.styled) box(m,{fill:"E7F3F2",stroke:"9CB3C1"});
      ctx.save();
      ctx.beginPath(); ctx.rect(px(m.x),py(m.y),m.w*pitch,m.h*pitch); ctx.clip();
      text(cell.value,px(m.x)+5,py(m.y+m.h/2),{align:"left"});
      ctx.restore();
    }
    for (const l of view.links) poly(l.points,l.id === selected?.id ? "2475CE" : l.warning ? "B34F2D" : l.color,2);
    for (const d of view.devices) {
      box(d.body,d.body);
      for (const points of d.boundaries) poly(points,"557088");
      for (const p of d.parts) text(p.label,px(p.x+p.w/2),py(p.y+p.h/2),p);
      if (selected?.id === d.id) box(d,{stroke:"2676C5"});
    }
    for (const r of view.annotations) {
      box(r,r); text(r.label,px(r.x+r.w/2),py(r.y+r.h/2),r);
      if (selected?.id === r.id) box(r,{stroke:"2676C5"});
    }
    if (selected?.range) box(selected.range,{stroke:"2676C5"});
    if (gesture?.target && gesture.preview) box({...gesture.target,...gesture.preview},{stroke:"2676C5",dash:true});
    if (wireStart) box({x:wireStart.at[0]-.15,y:wireStart.at[1]-.15,w:.3,h:.3},{stroke:"2676C5"});
    $("undo").disabled = !editor.canUndo; $("redo").disabled = !editor.canRedo;
    $("merge").disabled = !selected?.range || selected.range.w*selected.range.h<2;
    $("add").disabled = !selected?.range;
    $("waypoint").disabled = !view.links.some(l=>l.id===selected?.id && l.mode==="orthogonal");
    $("wire").setAttribute("aria-pressed",tool==="wire");
    $("waypoint").setAttribute("aria-pressed",tool==="waypoint");
  }
  function apply(command, message) {
    editor.apply(command);
    const count = editor.doc.sheet.links.filter(l=>l.warning).length;
    tell(message + (count ? "　暫定経路 " + count + " 本" : ""));
    refresh();
  }
  function portAt(cell) {
    for (const device of view.devices.toReversed()) {
      const port = device.parts.find(p=>p.kind==="port" && Model.inside(cell,p));
      if (port) return {ref:{deviceId:device.id,portId:port.id},at:port.point};
    }
    return null;
  }
  function linkAt(p) {
    const close = (a,b) => {
      const dx = b[0]-a[0], dy = b[1]-a[1], len = dx*dx+dy*dy;
      const t = len ? Math.max(0,Math.min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/len)) : 0;
      return Math.hypot(p[0]-a[0]-t*dx,p[1]-a[1]-t*dy) < .2;
    };
    return view.links.toReversed().find(l=>l.points.slice(1).some((b,i)=>close(l.points[i],b)));
  }
  function hit(point) {
    const object = [...view.annotations.toReversed(),...view.devices.toReversed()].find(d=>Model.inside(point,d));
    return object ? {object} : {link:linkAt(point)};
  }
  function editAt(selection) {
    if (!selection) return;
    let r, value;
    if (selection.range) {
      const p = onset(selection.range);
      r = view.merges.find(m=>Model.inside(p,m)) ?? {x:p[0],y:p[1],w:1,h:1};
      value = view.cells.find(c=>c.x===r.x&&c.y===r.y)?.value ?? "";
      edit = {type:"cell",x:r.x,y:r.y};
    } else {
      const d = [...view.devices,...view.annotations].find(d=>d.id===selection.id);
      if (!d) return;
      r = d.parts?.find(p=>p.id===selection.portId) ?? d;
      value = r.label;
      edit = {type:"label",id:d.id,portId:selection.portId};
    }
    input.style.left = px(r.x) + "px";
    input.style.top = py(r.y) + "px";
    input.style.width = Math.min(300, Math.max(r.w*pitch,144)) + "px";
    input.value = value;
    input.hidden = false;
    input.focus(); input.select();
  }
  function finishEdit(save) {
    if (!edit) return;
    if (save) {
      try { apply({...edit,value:input.value},"文字を更新しました"); }
      catch (err) { tell(err.message,true); input.focus(); return; }
    }
    edit = null; input.hidden = true; composition = false;
  }
  input.addEventListener("compositionstart", () => { composition = true; });
  input.addEventListener("compositionend", () => { composition = false; });
  input.addEventListener("keydown", event => {
    if (event.isComposing || composition || event.keyCode === 229) return;
    if (event.key === "Enter" || event.key === "Escape") {
      event.preventDefault();
      finishEdit(event.key === "Enter");
      if (!edit) canvas.focus({preventScroll:true});
    }
  });
  input.addEventListener("blur", () => { if (!composition) finishEdit(true); });

  canvas.addEventListener("pointerdown", event => guarded(() => {
    if (event.button !== 0) return;
    const pos = coord(event,Math.floor), precise = coord(event,x=>x);
    if (!validCell(pos)) return;
    canvas.focus({preventScroll:true});
    if (edit) return;
    if (tool === "waypoint") {
      apply({type:"waypoint",id:selected.id,point:coord(event,Math.round)},"経由点を設定しました");
      tool = null; refresh(); return;
    }
    if (tool === "wire") {
      const target = portAt(pos) ?? {ref:{point:coord(event,Math.round)},at:coord(event,Math.round)};
      if (!wireStart) { wireStart = target; tell("配線の終点を選択してください"); }
      else {
        apply({type:"wire",from:wireStart.ref,to:target.ref,mode:$("mode").value},"配線を追加しました");
        wireStart = null; tool = null;
      }
      refresh(); return;
    }
    const {object,link} = hit(precise);
    if (object) {
      const port = object.parts?.find(p=>p.kind==="port" && Model.inside(precise,p));
      selected = {id:object.id,portId:port?.id};
      gesture = {start:precise, target:object, port:port && {ref:{deviceId:object.id,portId:port.id},at:port.point}};
    } else if (link) selected = {id:link.id};
    else {
      const merge = view.merges.find(m=>Model.inside(pos,m));
      const anchor = event.shiftKey && selected?.range ? onset(selected.range) : pos;
      selected = {range:merge ?? range(anchor,pos)};
      gesture = {anchor};
    }
    if (gesture) canvas.setPointerCapture(event.pointerId);
    refresh();
  }));
  canvas.addEventListener("pointermove", event => {
    if (!gesture) return;
    const pos = coord(event,Math.floor);
    if (gesture.anchor && validCell(pos)) selected = {range:range(gesture.anchor,pos)};
    if (gesture.target && !gesture.port) {
      const now = coord(event,x=>x), d = gesture.target;
      const x = Math.max(0,Math.min(Model.width-d.w,d.x+Math.round(now[0]-gesture.start[0])));
      const y = Math.max(0,Math.min(Model.height-d.h,d.y+Math.round(now[1]-gesture.start[1])));
      gesture.preview = {x,y};
    }
    refresh();
  });
  canvas.addEventListener("pointerup", event => guarded(() => {
    const g = gesture; gesture = null;
    if (g?.preview && (g.preview.x !== g.target.x || g.preview.y !== g.target.y)) {
      apply({type:"move",id:g.target.id,...g.preview},"機器・図形を移動しました");
    } else if (g?.port) {
      const p = coord(event,x=>x);
      if (Math.hypot(p[0]-g.start[0],p[1]-g.start[1]) >= 1) {
        const end = portAt(coord(event,Math.floor))?.ref ?? {point:coord(event,Math.round)};
        apply({type:"wire",from:g.port.ref,to:end,mode:$("mode").value},"配線を追加しました");
      }
    }
    refresh();
  }));
  canvas.addEventListener("pointercancel", () => { gesture = null; refresh(); });
  canvas.addEventListener("dblclick", () => editAt(selected));
  window.addEventListener("resize", refresh);

  function clipboardRange(r) {
    const cells = new Map(editor.doc.sheet.cells.map(c=>[c.x+","+c.y,c.value]));
    const field = value => /["\t\r\n]/u.test(value) ? '"' + value.replaceAll('"','""') + '"' : value;
    return Array.from({length:r.h}, (_,dy)=>Array.from({length:r.w},(_,dx)=>
      field(cells.get((r.x+dx)+","+(r.y+dy))??"")).join("\t")).join("\r\n");
  }
  function parseTSV(source) {
    const rows = [[]]; let field = "", quoted = false;
    for (let i=0;i<source.length;i++) {
      const ch = source[i];
      if (ch === '"' && (quoted || !field)) {
        if (quoted && source[i+1] === '"') { field += '"'; i++; }
        else quoted = !quoted;
      } else if (!quoted && (ch === "\t" || ch === "\n" || ch === "\r")) {
        rows.at(-1).push(field); field = "";
        if (ch !== "\t") { if (ch === "\r" && source[i+1] === "\n") i++; rows.push([]); }
      } else field += ch;
    }
    if (quoted) throw new Error("TSV の引用符が閉じていません");
    rows.at(-1).push(field);
    return rows;
  }
  canvas.addEventListener("copy", event => {
    if (!selected?.range || !event.clipboardData) return;
    copied = Model.selectCopy(editor.doc.sheet,selected.range);
    copyText = clipboardRange(selected.range);
    event.clipboardData.setData("text/plain",copyText);
    event.preventDefault(); tell("範囲をコピーしました");
  });
  canvas.addEventListener("paste", event => {
    if (!selected?.range || !event.clipboardData) return;
    event.preventDefault();
    guarded(() => {
      const source = event.clipboardData.getData("text/plain");
      if (source.length > 100_000) throw new Error("貼り付ける範囲が大きすぎます");
      const copy = copied && source === copyText ? copied : {
        range:{x:0,y:0},devices:[],annotations:[],links:[],merges:[],
        cells:parseTSV(source).flatMap((row,y)=>row.map((value,x)=>({x,y,value,styled:false})))
      };
      apply({type:"paste",...selected.range,copy},"範囲を貼り付けました");
    });
  });

  function download(bytes,name,type) {
    const url = URL.createObjectURL(new Blob([bytes],{type}));
    const link = document.createElement("a"); link.href=url; link.download=name;
    link.click(); setTimeout(()=>URL.revokeObjectURL(url), 30000);
  }
  function replaceDocument(doc) {
    editor = Model.editor(doc); selected = null; gesture = null; tool = null; wireStart = null;
    saved = Model.serialize(doc); refresh();
  }
  const dirty = () => Model.serialize(editor.doc) !== saved;
  const canReplace = () => !dirty() || confirm("未保存の編集を破棄しますか？");
  window.addEventListener("beforeunload",event=>{ if (dirty()) {event.preventDefault(); event.returnValue="";} });
  $("new").onclick = () => { if (canReplace()) { replaceDocument(Model.blank()); tell("新規文書"); } };
  $("sample").onclick = () => guarded(() => { if (canReplace()) { replaceDocument(Model.example()); tell("サンプルを開きました"); } });
  $("open").onclick = () => $("file").click();
  $("file").onchange = async () => {
    const file = $("file").files[0]; $("file").value = "";
    if (!file) return;
    try {
      if (file.size > 6_000_000) throw new Error("ファイルが大きすぎます");
      const source = new TextDecoder("utf-8",{fatal:true}).decode(await file.arrayBuffer());
      const document = Model.parse(source);
      if (canReplace()) {replaceDocument(document); tell(file.name+" を開きました");}
    } catch (err) {tell("開けませんでした　"+err.message,true);}
  };
  $("save").onclick = () => guarded(() => {
    const snapshot = Model.serialize(editor.doc);
    download(snapshot,"netcad-poc.ncad","application/json");
    saved = snapshot;
    tell("保存ファイルをダウンロードしました");
  });
  $("export").onclick = () => guarded(() => {
    download(Workbook.build([Model.render(editor.doc)]),"netcad-poc.xlsx",
      "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet");
    tell("XLSX をダウンロードしました");
  });
  $("undo").onclick = () => {editor.undo(); selected=null; tool=null; wireStart=null; refresh(); tell("元に戻しました");};
  $("redo").onclick = () => {editor.redo(); selected=null; tool=null; wireStart=null; refresh(); tell("やり直しました");};
  $("add").onclick = () => guarded(() => apply({type:"add",kind:$("kind").value,...selected.range},"機器を追加しました"));
  $("merge").onclick = () => guarded(() => {
    const r = selected.range;
    const loss = editor.doc.sheet.cells.some(c=>c.value && Model.inside([c.x,c.y],r) && (c.x!==r.x||c.y!==r.y));
    if (!loss || confirm("選択範囲の左上以外の文字を消去して結合しますか？")) {
      apply({type:"merge",range:r,confirmed:true},"セルを結合しました");
    }
  });
  $("axis").onchange = () => guarded(() => {
    const value = $("axis").value; $("axis").value = "";
    if (!value || !selected?.range) return;
    const axis = value[0], delta = Number(value.slice(1)), at = selected.range[axis];
    if (delta === -1 && editor.doc.sheet.cells.some(c=>c[axis]===at && c.value) &&
        !confirm("削除する行・列に文字があります。削除しますか？")) return;
    apply({type:"axis",axis,at,delta},"行・列を変更しました");
  });
  $("wire").onclick = () => {
    tool = tool==="wire" ? null : "wire"; wireStart=null; refresh();
    tell(tool ? "配線の始点を選択してください" : "配線を取り消しました");
  };
  $("waypoint").onclick = () => {
    tool = tool==="waypoint" ? null : "waypoint"; wireStart=null; refresh();
    tell(tool ? "経由点を選択してください" : "経由点の指定を取り消しました");
  };
  document.addEventListener("keydown", event => {
    if (event.target === input || event.isComposing) return;
    const key = event.key.toLowerCase();
    const cmd = event.ctrlKey || event.metaKey;
    const binding = cmd ? ({s:"save",o:"open",z:"undo",y:"redo",n:"new"})[key] : null;
    if (binding) {event.preventDefault(); $(binding).click();}
    else if (key==="escape") {tool=null; wireStart=null; gesture=null; selected=null; refresh();}
    else if (event.target===canvas && selected && key==="f2") {event.preventDefault(); editAt(selected);}
    else if (event.target===canvas && selected?.range && !cmd && !event.altKey && event.key.length===1) {
      event.preventDefault(); editAt(selected);
      if (edit) {input.value=event.key; input.setSelectionRange(1,1);}
    }
  });
  refresh();
})();
