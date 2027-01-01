(function(){return JSON.stringify({dom:JSON.parse(((function(){
  function safe(t){return t==null?'':String(t);}
  function cls(el){return el && el.className ? String(el.className) : '';}
  function attrs(el){
    var o = {};
    try {
      var attrs = el.attributes || [];
      for (var i=0;i<attrs.length;i++){
        var a = attrs[i];
        if (a && a.specified !== false) o[a.name] = safe(a.value).slice(0,200);
      }
    } catch(e){}
    return o;
  }
  var CLICKABLE = ['a','button','input','select','textarea','label'];
  var items = [];
  var byTag = {};
  for (var i=0;i<CLICKABLE.length;i++){
    var tag = CLICKABLE[i];
    var nodes;
    try { nodes = document.getElementsByTagName(tag); } catch(e){ nodes = []; }
    for (var j=0;j<nodes.length;j++){
      var el = nodes[j];
      var rect = null;
      try { rect = el.getBoundingClientRect(); } catch(e){}
      if (rect && (rect.width===0 && rect.height===0)) continue;  // 跳过零尺寸隐藏控件
      var text = '';
      try { text = (el.innerText || el.textContent || el.value || '').replace(/\s+/g,' ').trim().slice(0,120); } catch(e){}
      items.push({
        tag: tag,
        id: safe(el.id),
        name: safe(el.name),
        type: safe(el.type),
        text: text,
        cls: cls(el),
        href: el.getAttribute ? safe(el.getAttribute('href')) : '',
        onclick: el.getAttribute ? safe(el.getAttribute('onclick')) : '',
        disabled: !!el.disabled,
        hidden: !!el.hidden || safe(el.style && el.style.display)==='none',
        rect: rect ? {x:Math.round(rect.x),y:Math.round(rect.y),w:Math.round(rect.width),h:Math.round(rect.height)} : null,
        attrs: attrs(el)
      });
    }
    byTag[tag] = nodes.length;
  }
  return JSON.stringify({url:location.href, total:items.length, byTag:byTag, items:items});
}))()),storage:JSON.parse(((function(){
  var out = {sessionStorage:{}, localStorage:{}, url:location.href};
  ['sessionStorage','localStorage'].forEach(function(sn){
    try {
      var st = window[sn]; var m = {};
      if (st) { for (var i=0;i<st.length;i++){ var k=st.key(i); try{ m[k]=String(st.getItem(k)); }catch(e){} } }
      out[sn] = m;
    } catch(e) {}
  });
  return JSON.stringify(out);
}))()),links:JSON.parse(((function(){
  function abs(h){ try { return new URL(h, location.href).href; } catch(e){ return h; } }
  var seen={}, links=[];
  var els=document.querySelectorAll('a[href],iframe[src],form[action]');
  for (var i=0;i<els.length;i++){
    var h=els[i].getAttribute('href')||els[i].getAttribute('src')||els[i].getAttribute('action')||'';
    if ((h.indexOf('http')===0||h.charAt(0)==='/') && !seen[h]) { seen[h]=1; links.push(abs(h)); }
  }
  var selects=[];
  var ss=document.querySelectorAll('select');
  for (var s=0;s<ss.length;s++){
    var opts=[];
    var os=ss[s].querySelectorAll('option');
    for (var o=0;o<os.length;o++){
      opts.push({v: os[o].getAttribute('value')||'', t: (os[o].textContent||'').trim().slice(0,60)});
    }
    if (opts.length) selects.push({sel:s, name:ss[s].getAttribute('name')||'', id:ss[s].id||'', opts:opts});
  }
  return JSON.stringify({url:location.href, links:links, selects:selects});
}))()),network:{live:window.__sleepyDiagNetworkRecords||[]}});})()
