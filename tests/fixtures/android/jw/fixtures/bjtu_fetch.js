(function(){
  function finish(payload) {
    window.__sleepyBridge.onWiseduResult(JSON.stringify(payload));
  }
  function err(msg) {
    finish({ok:false, err:msg});
  }
  try {
    if (location.hostname.indexOf('bjtu.edu.cn') < 0) {
      err('请先在北京交通大学教务页面 (aa.bjtu.edu.cn) 登录后再点导入');
      return;
    }
    var LABEL_RE = new RegExp('第\\s*(\\d+)\\s*节');
    var TIME_RE = new RegExp('(\\d{1,2}:\\d{2})\\s*[-–—~至]\\s*(\\d{1,2}:\\d{2})');
    function get(path) {
      return fetch(path, {credentials:'include'}).then(function(r){
        return r.text().then(function(body){ return {status: r.status, body: body}; });
      });
    }
    function isLoginExpired(ctx) {
      return (ctx.body || '').indexOf('/client/login/') >= 0 &&
             (ctx.body || '').indexOf('星期一') < 0;
    }
    function periodsFrom(html) {
      var periods = [];
      try {
        var doc = new DOMParser().parseFromString(html, 'text/html');
        var rows = doc.querySelectorAll('tr');
        var seen = {};
        for (var i = 0; i < rows.length; i++) {
          var cell = rows[i].querySelector('th,td');
          if (!cell) continue;
          var text = cell.textContent || '';
          var lm = text.match(LABEL_RE);
          if (!lm) continue;
          var node = parseInt(lm[1], 10);
          if (seen[node]) continue;
          seen[node] = true;
          var tm = text.match(TIME_RE);
          periods.push({node: node, start: tm ? tm[1] : '', end: tm ? tm[2] : ''});
        }
        periods.sort(function(a,b){ return a.node - b.node; });
      } catch(e) { periods = []; }
      return periods;
    }
    Promise.all([
      get('/course_selection/courseselect/stuschedule/'),
      get('/course_selection/courseselecttask/schedule/')
    ])
    .then(function(rs){
      var a = rs[0], b = rs[1];
      if (isLoginExpired(a) && isLoginExpired(b)) {
        err('登录已失效，请重新登录后再点导入');
        return;
      }
      if ((a.body || '').length < 200 && (b.body || '').length < 200) {
        err('课表页返回内容为空，请先在教务里打开课表页后再点导入');
        return;
      }
      var combined = '<!--sleepy-bjtu-doc:stuschedule-->' + (a.body || '') +
                     '<!--sleepy-bjtu-doc:schedule-->' + (b.body || '');
      var periods = periodsFrom(a.body || '');
      if (periods.length === 0) periods = periodsFrom(b.body || '');
      finish({ok:true, data:combined, periods:periods});
    })
    .catch(function(e){
      err('抓取失败: ' + String(e && e.message ? e.message : e) + '（登录会话可能已失效，请重新登录）');
    });
  } catch(e) {
    err(String(e && e.message ? e.message : e));
  }
})();
