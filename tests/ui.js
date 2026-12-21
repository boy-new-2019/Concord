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
   const demoProjects=[
    {name:'项目 1 · 研究计划',id:'planning',root:'D:\\研究计划'},
    {name:'项目 2 · 论文写作',id:'writing',root:'D:\\论文写作'},
    {name:'项目 2 · 论文写作',id:'writing',root:'E:\\实验记录'},
    {name:'项目 3 · 资料整理',id:'notes',root:'D:\\资料整理'}
   ];
   const sendList=(seat,items,ticket=pickerTicket)=>receiveProjects({seat,items,ticket,error:''});
   pinPanel(0);click('newSession');
   sendList(0,demoProjects,pickerTicket-1);ok(!projectReady,'ignore old project response');
   sendList(0,demoProjects);ok($$('.projectChoice').length===4&&$('[data-do=setPin]').disabled,'project list');
   $$('.projectChoice')[1].click();
   ok(projectPick.root===demoProjects[1].root,'project root');
   await shot('project-picker');
   $('#projectSearch').value='实验';$('#projectSearch').oninput();
   ok(!projectPick&&$('[data-do=setPin]').disabled&&$$('.projectChoice').length===1,'filter clears selection');
   click('pickProject');click('setPin');
   ok(!pins[0]&&pins[1]===g.pins[1]&&projects[0].root===demoProjects[2].root&&groupChanged()&&tune.modelC==='alpha','mixed pair');
   pinPanel(0);sendList(0,demoProjects);ok(choosingProject()&&projectPick===demoProjects[2],'reopen');
   click('existingSession');close();ok(projects[0].id==='writing','cancel');
   pinPanel(1);click('newSession');sendList(1,[]);
   ok($('#projectList').textContent.includes('没有可用')&&$('[data-do=setPin]').disabled,'no projects');
   sendList(1,[{id:'ag-example',name:'资料库',root:''}]);click('pickProject');click('setPin');
   ok(projects[0].desktop,'Codex defaults to desktop');
   ok(scan&&nativeProject&&$('[data-do=setPin]').disabled&&$('[data-do=copyStarter]').disabled,'AG waits for fresh desktop session');
   const detected=(data)=>receiveScan({ticket:pickerTicket,serial:scan.serial,projectId:'ag-example',...data});
   detected({projectId:'different',previous:[]});ok(!scan.previous,'ignore other projects');
   detected({previous:['old']});
   ok(!scan.starter.includes(brief.value)&&scan.starter.includes(scan.marker)&&!$('[data-do=copyStarter]').disabled,'starter isolation');
   bridge={online:true};bridgeUI();
   const hit={id:'00000000-0000-4000-8000-000000000002',title:'合议 · 开场确认',stamp:'09-22 10:45',matched:true};
   detected({items:[{...hit,id:'old'},{...hit,matched:false}]});
   ok(scan.items.length===1&&!scan.selected&&$('[data-do=setPin]').disabled,'exclude old and never guess latest');
   detected({items:[hit,{...hit,id:'another'}]});
   ok(!scan.selected,'ambiguous marker cannot autoselect');
   click('pickDesktop');ok(scan.selected===hit.id,'manual desktop pick');
   detected({items:[]});ok(!scan.selected&&$('[data-do=setPin]').disabled,'drop vanished session');
   detected({items:[hit]});ok(scan.selected===hit.id,'single marker needs confirmation');
   bridge={online:false,installed:true};bridgeUI();ok($('[data-do=setPin]').disabled,'requires sidecar');
   bridge.online=true;bridgeUI();await shot('desktop-binding');
   click('setPin');ok(!scan&&projects[1].desktop&&routes[1]==='app'&&pins[1]===hit.id,'desktop identity');
   begin();ok(m.textContent.includes(hit.id)&&m.textContent.includes('桌面新会话'),'desktop confirmation');close();
   pinPanel(1);click('newSession');sendList(1,[{id:'ag-example',name:'资料库',root:''}]);click('pickProject');click('setPin');
   click('backProjects');ok(!scan&&pins[1]===hit.id,'back does not commit');
   $('.projectMode [data-target=cli]').click();click('setPin');
   ok(!projects[1].desktop,'CLI opt-in');
   ok(!pins.some(Boolean)&&projects[1].id==='ag-example'&&routes.every(x=>x==='cli'),'both new');
   begin();ok(m.textContent.includes('实验记录')&&m.textContent.includes('ag-example'),'confirm projects');close();
   pinPanel(1);click('existingSession');
   options=[{id:'00000000-0000-4000-8000-000000000001',title:'既有会话',route:'app',project:'资料库'}];
   loaded=true;drawOptions();click('usePin');click('setPin');
   ok(!projects[1]&&routes[1]==='app'&&!!projects[0],'existing replaces project');
   setPair(g);ok(!projects.some(Boolean)&&!groupChanged(),'group clears project');
   setPair(null);groups=[];drawGroups();
   await size(940,670);pinPanel(0);click('newSession');sendList(0,demoProjects);
   ok(m.scrollWidth<=m.clientWidth+1&&$('#projectList').scrollWidth<=$('#projectList').clientWidth+1,'narrow projects');
   click('clearPin');ok(!projects.some(Boolean)&&!pins.some(Boolean),'clear projects');
   await size(940,720);ok(fit(),'compact');await shot('compact');
   await size(1640,1050);click('discuss');ok(!writing,'discussion');run(true);
   const firstDraft=brief.value;
   await ready(()=>job?.demo&&job.status==='running'&&historyList.some(liveJob));
   const firstId=job.id;
   click('new');
   ok(!job&&brief.value===firstDraft&&$('#start').textContent.includes('开始研讨'),'new draft while busy');
   click('write');run(true);
   await ready(()=>job?.demo&&job.id!==firstId&&historyList.filter(liveJob).length===2);
   const secondId=job.id;
   ok($$('.hist.running').length===2&&job.writing,'two simultaneous tasks');
   click('new');await shot('parallel');
   ok(!job&&brief.value===firstDraft&&$('#start').textContent.includes('开始写作'),'background keeps draft');
   $('[data-id="'+firstId+'"]').click();await ready(()=>job?.id===firstId);
   click('pause');
   await ready(()=>historyList.find(x=>x.id===firstId)?.status==='paused');
   ok(job?.id===firstId&&historyList.find(x=>x.id===secondId)?.status==='running','isolated pause');
   click('resume');
   await ready(()=>job?.status==='running');
   await ready(()=>historyList.filter(x=>x.status==='approved').length===2);
   ok(job.id===firstId&&job.status==='approved','all finish in place');
   const fake={...job,id:'waiting',status:'queued',pins:['x','y']};
   historyList.push(fake);drawHistory();
   ok(hasSharedSession(['x','']).length===1&&hasSharedSession(['','y']).length===1&&hasSharedSession(['x','y'],'waiting').length===0,'show queue conflict');
   ok($$('.hist.queued').length===1,'queue label');
   historyList=historyList.filter(x=>x.id===job.id);drawHistory();
   ok(job.steps.length===5,'complete');ok(tab==='final','final');
  }
  $('[data-target=steps]').click();$('#stage').value='0';$('#stage').dispatchEvent(new Event('change'));click('next');ok(pick===1,'navigation');
  await ready(()=>$('.katex'));ok($$('.compare .result').length===2,'comparison');
  ok($('.mdBody table')&&$('.mdBody blockquote'),'markdown');
  await ready(()=>!$('#toast').getClientRects().length);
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
