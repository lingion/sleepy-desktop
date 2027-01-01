(function(){
  try {
    function legacyFrame(w, depth) {
      if (!w || depth > 8) return null;
      try {
        if (w.document.querySelector('#xqkb .table-class-even')) return w;
        for (var i=0; i<w.frames.length; i++) {
          var found = legacyFrame(w.frames[i], depth+1);
          if (found) return found;
        }
      } catch(e) {}
      return null;
    }
    var legacy = legacyFrame(window, 0);
    if (legacy) {
      window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:true, data:legacy.document.documentElement.outerHTML, periods:[]}));
      return;
    }
    if (location.hostname.indexOf('whut.edu.cn') < 0) {
      window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false, err:'请先登录并进入武汉理工教务后再点导入'}));
      return;
    }
    var post = function(url, body){
      return fetch(url, {
        method:'POST',
        headers:{'Content-Type':'application/x-www-form-urlencoded; charset=UTF-8','X-Requested-With':'XMLHttpRequest'},
        body: body || '',
        credentials:'include'
      }).then(function(r){ return r.json(); });
    };
    // 0) 切到本科生角色 (EMAP homeapp 角色机制; 值为 WHUT 全站固定的本科生 appRole GUID,
    //    与 iwut 掌上吾理 bachelor-import 一致)。失败不阻断 — 有些账号可能只有单角色。
    fetch('/jwapp/sys/homeapp/api/home/changeAppRole.do?appRole=ef212c48c8f84be79acbd9d81b090f51',
      {method:'POST', credentials:'include', headers:{'Content-Type':'application/x-www-form-urlencoded; charset=UTF-8','X-Requested-With':'XMLHttpRequest'}})
    .catch(function(){})
    .then(function(){
    // 1) 当前学期 (学号在 wdkbby 通道不需要 — 服务端按会话返回本人数据)
    return fetch('/jwapp/sys/homeapp/api/home/currentUser.do', {credentials:'include'})
    .then(function(r){ return r.json(); })
    .then(function(u){
      var d = u.datas || {};
      var xh = d.userId || '';
      var xnxq = (d.welcomeInfo && d.welcomeInfo.xnxqdm) || '';
      if (!xnxq) throw new Error('未取到当前学期, 请确认已登录本科教务');
      // 2) 节次 DM→物理节映射: jcjcx.do 按名称含"节"计数 (中课1/晚课等不带"节"的跳过)。
      //    2026-09 采集包实锤: DM 表 = 1..5,8..12,14..16, 与 fallback 一致。
      var fallbackMap = {"1":1,"2":2,"3":3,"4":4,"5":5,"8":6,"9":7,"10":8,"11":9,"12":10,"14":11,"15":12,"16":13};
      var sectionMap = {};
      var mapReady = post('/jwapp/sys/wdkbby/modules/dzkz/jcjcx.do', '').then(function(j){
        try {
          var rows = (j.datas && j.datas.jcjcx && j.datas.jcjcx.rows) || [];
          var n = 0;
          for (var i = 0; i < rows.length; i++) {
            var mc = String(rows[i].MC || '');
            if (mc.indexOf('节') >= 0) { n += 1; sectionMap[String(rows[i].DM)] = n; }
          }
          if (n < 10) sectionMap = fallbackMap;
        } catch(e) { sectionMap = fallbackMap; }
      }).catch(function(){ sectionMap = fallbackMap; });
      return mapReady.then(function(){
        // 3) 主通道: wdkbby/学生课程表 cxxszhxqkb.do (2026-09 用户采集包实锤 —
        //    学生"我的课表"页面走这条: POST XNXQDM → datas.cxxszhxqkb.rows[],
        //    字段 KCM/SKXQ/KSJC/JSJC/SKZC 与解析内核同构, KSJC 为 DM 值)。
        //    旧 kcbcxby/cxxskcb.do 是"教室课表"(教师端)微应用, 学生账号常 403/空。
        return post('/jwapp/sys/wdkbby/modules/xskcb/cxxszhxqkb.do', 'XNXQDM=' + encodeURIComponent(xnxq))
        .then(function(k){
          var rows = (k.datas && k.datas.cxxszhxqkb && k.datas.cxxszhxqkb.rows) || [];
          if (rows.length > 0) {
            // Preserve raw DM values. Kotlin owns the only DM-to-period conversion.
            k.sleepyWhutSectionMap = sectionMap;
            window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:true, data:JSON.stringify(k), periods:[]}));
            return null;
          }
          // 4) 兜底: 老 kcbcxby/cxxskcb.do 通道 (部分老版本部署仍用它)
          return post('/jwapp/sys/kcbcxby/modules/xskcb/cxxskcb.do', 'XH=' + encodeURIComponent(xh) + '&XNXQDM=' + encodeURIComponent(xnxq))
          .then(function(k2){
            var rows2 = (k2.datas && k2.datas.cxxskcb && k2.datas.cxxskcb.rows) || [];
            if (rows2.length === 0) throw new Error('课表为空: 请确认已在教务"我的课表"页可见本学期课程');
            k2.sleepyWhutSectionMap = sectionMap;
            window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:true, data:JSON.stringify(k2), periods:[]}));
          });
        });
      });
    });
    })
    .catch(function(e){
      window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false, err:String(e)}));
    });
  } catch(err) {
    window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false, err:String(err)}));
  }
})();
