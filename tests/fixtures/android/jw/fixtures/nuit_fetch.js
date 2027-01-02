(function(){
  fetch('/jwapp/sys/homeapp/api/home/currentUser.do',{credentials:'include'})
    .then(function(r){return r.json();})
    .then(function(u){
      var term=u&&u.datas&&u.datas.welcomeInfo&&u.datas.welcomeInfo.xnxqdm;
      if(!term) throw new Error('无法识别当前学期');
      return fetch('/jwapp/sys/homeapp/api/home/student/courses.do?termCode='+encodeURIComponent(term),{credentials:'include'});
    })
    .then(function(r){return r.text();})
    .then(function(data){window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:true,data:data}));})
    .catch(function(e){window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false,err:String(e)}));});
})();
