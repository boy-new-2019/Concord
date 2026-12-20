; (async()=>{
 const sleep=ms=>new Promise(r=>setTimeout(r,ms)),results=[];
 const ok=(v,k)=>{if(!v)throw Error(k);results.push(k)};
 const ready=async f=>{for(let i=0;i<160;i++){if(f())return;await sleep(65)}throw Error('timeout '+String(f)+' '+job?.status+' '+$('#toast')?.textContent)};
 const click=a=>$('[data-do="'+a+'"]').click();
 const shot=async name=>{await document.fonts.ready;await sleep(280);post('shot',{name});await sleep(320)};
 const size=async(w,h)=>{post('testSize',{w,h});await sleep(240)};
 const fit=()=>main.scrollWidth<=main.clientWidth+2;
 try{
  if(viewer){
   await ready(()=>job?.demo);
   ok(getComputedStyle($('.new')).display==='none','viewer');
  }else{
   await ready(()=>modelsLoaded);
   await size(1460,998);
   $('#health').textContent='离线演示';
   historyList=[];drawHistory();
   catalog={codex:[{id:'alpha',label:'模型 A',levels:{high:'high'}}],agy:[{id:'beta',label:'模型 B',levels:{medium:'beta'}}],live:true};
   drawModels();ok(fit(),'home');await shot('home');
   click('write');ok(writing&&$('#fieldLabel').textContent==='写作要求','writing');
   click('example');ok(brief.value.length>30,'example');
   $('#m0').value='alpha';$('#m0').onchange({target:$('#m0')});
   $('#m1').value='beta';$('#m1').onchange({target:$('#m1')});
   ok(tune.modelC==='alpha'&&tune.modelA==='beta','models');
   const g={id:'example',name:'示例组合',pins:['one','two'],routes:['cli','app'],captions:['示例项目 / 分析','示例项目 / 写作'],settings:{...tune,effortC:'high'}};
   groups=[g];setPair(g);
   ok($('.pin').textContent.includes('示例项目 / 分析')&&$('#groups').value===g.id&&!groupChanged(),'group');
   ok($('#e0').value==='high'&&$('#e1').value==='medium','efforts');
   setPair(null);groups=[];drawGroups();
   await size(940,720);ok(fit(),'compact');await shot('compact');
   await size(1640,1050);click('discuss');ok(!writing,'discussion');run(true);
   await ready(()=>job?.status==='approved'&&!busy);
   historyList=historyList.filter(x=>x.id===job.id);drawHistory();
   ok(job.steps.length===5,'complete');ok(tab==='final','final');
  }
  $('[data-target=steps]').click();$('#stage').value='0';$('#stage').dispatchEvent(new Event('change'));click('next');ok(pick===1,'navigation');
  await ready(()=>$('.katex'));ok($$('.compare .result').length===2,'comparison');
  ok($('.mdBody table')&&$('.mdBody blockquote'),'markdown');
  await shot(viewer?'viewer':'reader');
  const html=md.render('<img src=x onerror=alert(1)> ![示例](https://example.invalid/file) [示例](https://example.invalid)');
  ok(!/<(img|script|a)\b/i.test(html),'inert Markdown');
  ok(md.render('用**“证据”**说明').includes('<strong>'),'Chinese emphasis');
  const key=(el,k)=>el.dispatchEvent(new KeyboardEvent('keydown',{key:k,bubbles:true}));
  const reset=el=>el.dispatchEvent(new MouseEvent('dblclick',{bubbles:true}));
  for(const [s,k,d] of [['.splitGrip','split',50],['#sideGrip','sidebar',228],['#pageGrip','pageWidth',100]]){
   const el=$(s);reset(el);key(el,'ArrowLeft');ok(view[k]<d,k);reset(el);ok(view[k]===d,k+' reset');
  }
  click('fontUp');ok(view.font>16,'font');click('fontReset');
  click('rawView');ok($('.verbatim'),'source');click('rawView');
  click('expandDoc');ok($('.expanded'),'expand');click('expandDoc');
  click('focusRead');ok(focused&&fit(),'focus');
  await size(2110,1020);ok($('#task').clientWidth>innerWidth*.94,'full width');
  await shot('wide');click('focusRead');
  await size(935,667);ok(fit(),'compact reader');
  post('testDone',{result:'OK '+results.length+' '+results.join(', ')});
 }catch(e){post('testDone',{result:'FAILED '+e.message+' '+e.stack+' after '+results.join(', ')})}
})();
