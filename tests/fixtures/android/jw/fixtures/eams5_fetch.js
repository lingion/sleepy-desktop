
(function(){
  try {
    if (location.hostname === 'one.hfut.edu.cn') {
      // issue #25: 门户 (统一信息门户) 不是教务 — 且 'one.hfut.edu.cn'.indexOf('hfut.edu.cn')
      // >= 0 会误过下方弱包含守卫。显式拦截并引导用户去 jxglstu 教务入口。
      // issue #46 (2026-09): 门户上线了课表预览卡 (/api/operation/course-timetable/search/<n>/<date>,
      // Bearer token, 只有本周+下周), 全学期课表仍只有 jxglstu 的 datum 有 — 拦截策略不变, 文案改准确。
      window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false,
        err:'检测到您在合工大统一信息门户 (one.hfut.edu.cn)。门户里只有本周/下周的课表预览, 完整学期课表请到"我的学校"选择合肥工业大学, 进入 jxglstu 教务系统后再点导入'}));
      return;
    }
    if (location.hostname.indexOf('hfut.edu.cn') < 0 && location.hostname.indexOf('jxglstu') < 0
        && location.hostname.indexOf('ahu.edu.cn') < 0 && location.hostname.indexOf('cumtb.edu.cn') < 0) {
      window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false, err:'请先登录并进入合工大教务后再点导入'}));
      return;
    }
    var PREFIX = '__EAMS5_PREFIX__';
    // 合工大当前课表页把当前学期放在 #allSemesters 的 selected option 中，
    // 而不是写成 semesterId=...；没有它时 get-data 会返回 500 (issue #46).
    var extractSemesterId = function(source) {
      var options = source.match(/<option\b[^>]*>/gi) || [];
      for (var oi = 0; oi < options.length; oi++) {
        if (!/\bselected(?:\s*=\s*["']?selected["']?)?\b/i.test(options[oi])) continue;
        var selectedValue = options[oi].match(/\bvalue\s*=\s*["']?(\d+)/i);
        if (selectedValue) return selectedValue[1];
      }
      var explicit = source.match(/semesterId\s*[=:]\s*["']?(\d+)/i);
      if (explicit) return explicit[1];
      return null;
    };
    // 1) GET course-table 拿 studentId (Cookie 已带)。
    //    fetch 默认跟随重定向: 已登录 → /for-std/course-table 重定向到
    //    /for-std/course-table/info/<studentId>, 页面 HTML <script> 段里有
    //    `var studentId = '2024210001';` 或对象字面量 `studentId:'2024210001',`。
    //    未登录 → 重定向到 /eams5-student/login, 页面无 studentId。
    fetch(PREFIX + '/for-std/course-table', {credentials:'include'})
    .then(function(r){
      if (!r.ok) throw new Error('course-table 取 studentId 失败 HTTP ' + r.status + '（请确认已在教务主页登录）');
      return r.text().then(function(html){ return {html: html, finalUrl: r.url || ''}; });
    })
    .then(function(ctx){
      var html = ctx.html || '';
      var extractedSemester = extractSemesterId(html);
      // 检测会话失效: 最终 URL 含 /login (302 落到登录页)
      if (ctx.finalUrl.indexOf('/login') >= 0 || ctx.finalUrl.indexOf('login?') >= 0) {
        window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false, err:'登录态已失效,请在教务主页重新登录后再试'}));
        return null;
      }
      // 多形态匹配 — 2026-09 用户反馈 + 跨仓验证 (Chiu-xaH/HFUT-Schedule,
      // BoynChan/HfutOpenApi) 综合, 上游 script 段 studentId 写法不统一:
      //   A. var studentId = '2024210001';
      //   B. var studentId="2024210001";
      //   C. studentId:'2024210001',        ← supwisdom 对象字面量
      //   D. studentId: "2024210001",        ← supwisdom 对象字面量双引号
      //   E. studentId=2024210001;           ← 极少数裸数字
      //   F. studentId=2024210001&...        ← 在查询串里
      // 用一条宽松正则覆盖 A–F: 键名后 [=:] 可有引号, 值允许 \w (数字/字母/下划线)。
      // 命中后取第一个纯数字/字母数字串; 不依赖引号, 不依赖分号终止。
      var m = html.match(/studentId\s*[=:]\s*['"]?([A-Za-z0-9]+)['"]?/);
      var sid = m ? m[1] : null;
      if (!sid) {
        // 参考仓 dev 分支实测口径: course-table 302 Location =
        // /eams5-student/for-std/course-table/info/<studentId>, 其直接截断该路径取学号。
        // fetch 已自动跟随重定向, r.url (ctx.finalUrl) 即 Location 的等价物。
        m = /for-std\/course-table\/info\/(\d+)/.exec(ctx.finalUrl);
        if (m) sid = m[1];
      }
      if (!sid) {
        window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false, err:'未取到 studentId,请在 course-table 页面停留后再试'}));
        return null;
      }
      var sem = extractedSemester;
      return {studentId: sid, semesterId: sem || ''};
    })
    .then(function(ctx){
      if (!ctx) return null;
      var sid = ctx.studentId;
      var sem = ctx.semesterId;
      // 2) info 页拿 bizTypeId (参考仓 parseBizTypeId: /bizTypeId\s*:\s*(\d+)/ 同形)
      return fetch(PREFIX + '/for-std/course-table/info/' + sid, {credentials:'include'})
      .then(function(r){ return r.ok ? r.text() : ''; })
      .catch(function(){ return ''; })
      .then(function(infoHtml){
        var biz = '';
        if (infoHtml) {
          var bm = infoHtml.match(/bizTypeId\s*[=:]\s*['"]?(\d+)/);
          if (bm) biz = bm[1];
          if (!sem) sem = extractSemesterId(infoHtml);
        }
        // 3) get-data 拿 lessonIds[]; 任一环失败 → ids 留空数组 = v1 旧行为兜底
        var q = '/for-std/course-table/get-data?bizTypeId=' + biz + '&dataId=' + sid;
        if (sem) q += '&semesterId=' + sem;
        var chain = biz
          ? fetch(PREFIX + q, {credentials:'include'})
              .then(function(r){ return r.ok ? r.text() : ''; })
              .catch(function(){ return ''; })
          : Promise.resolve('');
        return chain.then(function(txt){
          var ids = [];
          var layoutId = null;
          try {
            var j = JSON.parse(txt);
            var got = j && (j.lessonIds || (j.result && j.result.lessonIds));
            if (got && got.length) ids = got;
            // issue #46: get-data 顶层带 timeTableLayoutId (采集包实锤 122),
            // 供第 3.5 段拉服务端权威节次表
            if (j && typeof j.timeTableLayoutId === 'number') layoutId = j.timeTableLayoutId;
          } catch (e) { /* get-data 异常 → 空数组兜底 */ }
          // 3.5) POST timetable-layout 拿 courseUnitList (各校区节次表, 宣城 12 节 ≠ 合肥 10 节)。
          //      参照 HFUTer/HFNewParserViewModel + 小爱系 provider + kirsh1/ustc-timetable 共识:
          //      节次不能客户端硬编码, 以 {timeTableLayoutId} 换取 courseUnitList。
          //      失败可降级: layoutId 空/接口 500 → units 留空, parser 走旧 heuristic 兜底。
          var layoutChain = layoutId
            ? fetch(PREFIX + '/ws/schedule-table/timetable-layout', {
                method:'POST',
                credentials:'include',
                headers:{'Content-Type':'application/json'},
                body: JSON.stringify({timeTableLayoutId: layoutId})
              }).then(function(r){ return r.ok ? r.json() : null; })
                .catch(function(){ return null; })
            : Promise.resolve(null);
          return layoutChain.then(function(layout){
            var units = (layout && layout.result && layout.result.courseUnitList) || [];
            // 4) POST schedule-table/datum — lessonIds 为真课时数组; 纯数字学号按 int 提交
            return fetch(PREFIX + '/ws/schedule-table/datum', {
              method:'POST',
              credentials:'include',
              headers:{'Content-Type':'application/json'},
              body: JSON.stringify({
                lessonIds: ids,
                studentId: /^\d+$/.test(sid) ? Number(sid) : sid,
                weekIndex: ''
              })
            }).then(function(r){
              if (!r.ok) throw new Error('POST schedule-table/datum 失败 HTTP ' + r.status + ' (lessonIds:' + ids.length + ')');
              return r.text().then(function(datumTxt){
                if (!units.length) return datumTxt;                 // 无布局 → 原样 (parser heuristic)
                var periodUnits = units.map(function(u){            // 布局节次升序, 与 datum 原文合并
                  return {indexNo:u.indexNo, startTime:u.startTime, endTime:u.endTime};
                }).sort(function(a,b){ return a.indexNo - b.indexNo; });
                var merged;
                try {
                  var dj = JSON.parse(datumTxt);
                  dj.courseUnitList = periodUnits;                  // parser 精确查表锚点
                  merged = JSON.stringify(dj);
                } catch (e2) { merged = datumTxt; }
                return JSON.stringify({__layout: periodUnits, __datum: merged});
              });
            });
          });
        });
      });
    })
    .then(function(txt){
      if (!txt) return;
      // issue #46: 有布局时把 courseUnitList 转成 periods[] 供确认页作息表预填
      // (HHmm → 'HH:MM', 与 session-time-pattern 形态一致); 无布局 = 原行为 periods:[]
      var periods = [];
      var dataTxt = txt;
      try {
        var o = JSON.parse(txt);
        if (o && o.__layout && o.__datum) {
          dataTxt = o.__datum;
          for (var i = 0; i < o.__layout.length; i++) {
            var u = o.__layout[i];
            periods.push({
              node: u.indexNo,
              start: Math.floor(u.startTime/100) + ':' + (u.startTime%100 < 10 ? '0' : '') + (u.startTime%100),
              end: Math.floor(u.endTime/100) + ':' + (u.endTime%100 < 10 ? '0' : '') + (u.endTime%100)
            });
          }
        }
      } catch (e) { /* 非 merged 形态 (CUMTB/AHU/无布局) → 原样 */ }
      window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:true, data:dataTxt, periods:periods}));
    })
    .catch(function(e){
      window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false, err:String(e)}));
    });
  } catch(err) {
    window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false, err:String(err)}));
  }
})();
