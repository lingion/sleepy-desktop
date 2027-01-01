(function(){
  fetch('/api/uppcard/kbsz/queryAllTerm',{credentials:'include'})
    .then(function(r){return r.json();})
    .then(function(terms){
      var list=terms&&terms.data||[]; var term=list[0]&&list[0].XNXQ;
      if(!term) throw new Error('无法识别昆明理工学期');
      return fetch('/api/uppcard/kbsz/queryAWeekSchedule?XNXQ='+encodeURIComponent(term),{credentials:'include'});
    })
    .then(function(r){return r.text();})
    .then(function(data){window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:true,data:data}));})
    .catch(function(e){window.__sleepyBridge.onWiseduResult(JSON.stringify({ok:false,err:String(e)}));});
})();
