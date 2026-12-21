let projects=[null,null];
const manualSeat=i=>baseTask?routes[i]==='manual':!pins[i]&&!projects[i]&&desk(i);
let pins=['',''],pinSeat=0,options=[],bridge={},selection=null,loaded=false;
let routes=['',''],captions=['',''],groups=[],groupId='',groupDraft=null,takeGroup=false;
let catalog={codex:[],agy:[],live:false},modelsLoaded=false,modelsReady=false;
const defaults=()=>({modelC:'',effortC:'',modelA:'',effortA:''});
const modelCopy=o=>Object.fromEntries(Object.keys(defaults()).map(k=>[k,o?.[k]||'']));
let tune=defaults();
const shortId=id=>id.slice(0,8)+'…'+id.slice(-6);
const byRoute={cli:'自动调用',app:'桌面原会话',manual:'手动接入'};
const opt=(v,t,active=false)=>'<option value="'+esc(v)+'" '+(active?'selected':'')+'>'+esc(t)+'</option>';
const labelFor=x=>(x.project||'未归类')+' / '+(x.title||'未命名会话');
const originFor=x=>pinSeat?(x.route==='app'?'桌面':'CLI'):x.source==='exec'?'Codex CLI · exec':x.source==='vscode'?'Codex 桌面':'Codex';
const currentPair=()=>groups.find(x=>x.id===groupId);
const levels=['none','minimal','low','medium','high','xhigh','max','ultra','persistent'];
const levelLabels={none:'关闭',minimal:'极低',low:'低',medium:'中',high:'高',xhigh:'极高',max:'最高',ultra:'超高',persistent:'持续'};
const levelLabel=l=>l?(levelLabels[l]||l)+' · '+l:'默认强度';
const listFor=i=>i?catalog.agy:catalog.codex;
const modelKey=i=>i?'modelA':'modelC', levelKey=i=>i?'effortA':'effortC';
function chosen(i,t=tune){
 const val=t[modelKey(i)];return listFor(i).find(x=>x.id===val||Object.values(x.levels).includes(val));
}
function labelModel(i,o){
 const val=o?.[modelKey(i)],eff=o?.[levelKey(i)];
 return (val?(chosen(i,o)?.label||val):'跟随客户端')+' · '+levelLabel(eff);
}
function groupChanged(){
 const g=currentPair();
 return !!g && (pins.some((p,i)=>p!==g.pins[i]||routes[i]!==g.routes[i])||Object.keys(tune).some(k=>tune[k]!==g.settings[k]));
}
function drawGroups(){
 if(!currentPair())groupId='';
 $('#groups').innerHTML=opt('','自定义',!groupId)+groups.map(g=>opt(g.id,g.name,g.id===groupId)).join('');
 $('#groups').title=currentPair()?.name||'选择已保存的会话组合';
}
function drawPins(){
 syncWorkRoot();
 const dirty=groupChanged();$('#dirty').hidden=!dirty;
 $('[data-do=saveGroup]').textContent=groupId?'另存 / 更新':'保存组合';
 $$('.pin').forEach((el,i)=>{
  el.disabled=!!baseTask;
  const label=baseTask?captions[i]:projects[i]?captions[i]:pins[i]?(captions[i]||shortId(pins[i])):desk(i)?'手动接入':'选择会话或新建';
  el.title=baseTask?label+'\n'+(pins[i]||'在原对话中重新接入'):projects[i]?label+'\n'+projectInfo(projects[i]):pins[i]?label+'\n'+pins[i]:'选择已有会话，或在已有项目中新建会话';
  el.innerHTML=who(i)+'<span class="'+(pins[i]||projects[i]?'hasPin':'')+'">'+esc(label)+'</span>'+(baseTask?'':icon('next'));
 });
}
function drawModels(){
 for(let i=0;i<2;i++){
  if(manualSeat(i)){tune[modelKey(i)]='';tune[levelKey(i)]=''}
  const node=$('#choices'+i),saved=tune[modelKey(i)],eff=tune[levelKey(i)],selected=chosen(i);
  const manual=manualSeat(i),unlisted=!!(saved&&!selected);
  const choices=selected?levels.filter(x=>Object.hasOwn(selected.levels,x)):(i?[]:levels.filter(x=>!['minimal','none'].includes(x)));
  const code=selected?.id||saved;
  const models=opt('',modelsLoaded?'跟随客户端':'加载模型中…',!saved)+listFor(i).map(x=>opt(x.id,x.label,code===x.id)).join('')+(unlisted?opt(saved,saved+'（未列出）',true):'');
  let efforts=(i&&choices.length?'':opt('',choices.length?'默认强度':i&&!saved?'请先选模型':'默认强度',!eff))+choices.map(x=>opt(x,levelLabel(x),eff===x)).join('');
  if(eff&&!choices.includes(eff))efforts+=opt(eff,levelLabel(eff)+'（未列出）',true);
  if(i&&selected&&choices.length&&!eff){
   const found=Object.keys(selected.levels).find(l=>selected.levels[l]===saved);
   if(found){tune.effortA=found;efforts=choices.map(x=>opt(x,levelLabel(x),found===x)).join('')}
  }
  node.innerHTML='<label>模型<select id="m'+i+'" title="'+esc(saved||'不指定模型')+'" aria-label="'+names[i]+' 模型" '+(manual?'disabled':'')+'>'+models+'</select></label><label>推理强度<select id="e'+i+'" aria-label="'+names[i]+' 推理强度" '+(manual||!choices.length?'disabled':'')+'>'+efforts+'</select></label>';
  $('#m'+i).onchange=e=>{
   const choice=listFor(i).find(a=>a.id===e.target.value);
   const level=choice?.normal||'';
   tune[modelKey(i)]=choice?(i?(choice.levels[level]||choice.id):choice.id):e.target.value;
   tune[levelKey(i)]=choice?level:'';drawModels();
  };
  $('#e'+i).onchange=e=>{
   tune[levelKey(i)]=e.target.value;
   if(i&&selected)tune.modelA=selected.levels[e.target.value]||selected.id;
   drawModels();
  };
 }
 const notes=[];
 if([0,1].some(manualSeat))notes.push('手动接入端由桌面窗口控制模型，绑定会话 ID 后可在此设置。');
 if(modelsLoaded&&!catalog.live&&!catalog.refreshing)notes.push(catalog.cached?'Antigravity 刷新超时，正在使用本地模型目录。':'未获取到 Antigravity 模型，请重新检测连接。');
 if(modelsLoaded&&!catalog.codex.length)notes.push('未读取到 Codex 模型目录，请检查登录。');
 if(modelsLoaded&&[0,1].some(i=>tune[modelKey(i)]&&!chosen(i)))notes.push('有模型已不在当前目录中，请重新选择。');
 $('#modelsNote').textContent=notes.join(' ');$('#modelsNote').hidden=!notes.length;
 drawPins();
}
function setPair(g){
 groupId=g?.id||'';projects=[null,null];
 pins=g?[...g.pins]:['',''];routes=g?[...g.routes]:['',''];captions=g?[...(g.captions||['',''])]:['',''];
 tune=modelCopy(g?.settings||settings);drawGroups();drawModels();
}
$('#groups').onchange=e=>setPair(groups.find(g=>g.id===e.target.value));
function bridgeUI(){
 const el=$('#bridgeState');if(!el)return;
 el.innerHTML=bridge.online?'<span class="dot green"></span> 桌面组件已连接':(bridge.installed?'使用桌面原会话，请在 Antigravity → 自动化 中启用「合议 Concord」（旧版登记名为「合议 Duet」）。':'使用桌面原会话需先登记 Sidecar，CLI 会话无需此组件。')+(!bridge.installed?btn('install','登记组件','outline tiny'):'')+btn('bridge','重新检测','tiny accent');
 if(scan){$('#sidecarHint').innerHTML=bridge.online?'<span class="dot green"></span> 桌面组件已连接':el.innerHTML;drawNewMode()}
}
function updateProjects(){
 const filter=$('#projectFilter'),prior=filter.value;
 let values=[...new Set(options.filter(x=>$('#otherIds').checked||!(x.child||x.unknown)).map(x=>x.project))].sort((a,b)=>a.localeCompare(b,'zh-Hans-CN',{numeric:true}));
 filter.innerHTML=opt('','全部项目')+values.map(v=>opt(v,v,v===prior)).join('');
}
function drawOptions(){
 const val=$('#pinValue').value.trim().toLowerCase(),project=$('#projectFilter').value,others=$('#otherIds').checked;
 const filtered=options.filter(x=>(others||val||!(x.child||x.unknown))&&(!project||x.project===project)&&(!val||[x.title,x.project,x.id,x.stamp,labelFor(x)].join(' ').toLowerCase().includes(val)));
 $('#total').textContent=filtered.length+' 条';
 $('#localIds').innerHTML=filtered.map(x=>btn('usePin',
   '<div class="sessionLine"><em>'+esc(x.project)+'</em><b>'+esc(x.title)+'</b>'+(x.child?'<small>子会话</small>':x.preview?'<small>摘要</small>':'')+'</div>'+
   '<div class="sessionMeta"><small>'+esc(x.stamp)+' · '+originFor(x)+'</small><code>'+esc(x.id)+'</code></div>',
   'choice '+(selection?.id===x.id&&selection.route===x.route?'chosen':''),
   'title="'+esc(labelFor(x))+'" data-id="'+x.id+'" data-target="'+x.route+'"')).join('')||'<p>'+(loaded?'无匹配会话。可清空项目筛选，或检查会话是否在本机。':'正在读取本机会话…')+'</p>';
 $('#picked').textContent=selection?labelFor(selection):'选择会话，或粘贴完整 ID';
 $('#picked').title=selection?selection.id:'';
}
// The two panels keep separate drafts. Only the visible panel can commit a selection.
let pickerTicket=0, projectRows=[], projectPick=null, projectError='', projectReady=false;
const sameProject=(a,b)=>!!a&&!!b&&a.id===b.id&&a.root===b.root;
const choosingProject=()=>!$('#newSession').hidden;
const projectInfo=p=>p.root||'项目 ID  ·  '+p.id;
function showPicker(fresh){
 $('#newSession').hidden=!fresh;$('#existingSession').hidden=fresh;
 $('[data-do=existingSession]').setAttribute('aria-pressed',String(!fresh));
 $('[data-do=newSession]').setAttribute('aria-pressed',String(fresh));
 if(!fresh)stopScan();
 drawNewMode();
 $(fresh?'#projectSearch':'#pinValue').focus();
}
function drawProjectList(){
 const q=$('#projectSearch').value.trim().toLowerCase();
 const rows=projectRows.filter(p=>[p.name,p.root,p.id].join(' ').toLowerCase().includes(q));
 if(!rows.includes(projectPick))projectPick=null;
 const empty=!projectReady?'正在读取本机项目…':projectError||(!projectRows.length?'没有可用的项目。请先在客户端打开项目，再重新选择。':'没有匹配的项目，请换个关键词。');
 $('#projectList').innerHTML=rows.map(p=>{
  const selected=projectPick===p;
  return btn('pickProject',icon('folder')+'<div><b>'+esc(p.name)+'</b><small>'+esc(projectInfo(p))+'</small></div>',
   'projectChoice','aria-pressed="'+selected+'" data-i="'+projectRows.indexOf(p)+'" title="'+esc(projectInfo(p))+'"');
 }).join('')||'<p>'+esc(empty)+'</p>';
 $('#projectCount').textContent=projectReady?rows.length+' 项':'';
 if(choosingProject())drawNewMode();
}
function receiveProjects(data){
 if(modalType!=='pin'||data.seat!==pinSeat||data.ticket!==pickerTicket)return;
 projectReady=true;projectError=data.error;
 projectRows=data.items.sort((a,b)=>a.name.localeCompare(b.name,'zh-Hans-CN',{numeric:true})||a.root.localeCompare(b.root));
 projectPick=projectRows.find(p=>sameProject(p,projects[pinSeat]))||null;
 drawProjectList();
}

// Antigravity's new-conversation command targets the sidecar's own project.
// Capture the desktop baseline before showing the starter, then require a
// positive confirmation of the exact new ID in the requested project.
let nativeProject=true,scan=null,scanSerial=0;
function stopScan(){
 clearTimeout(scan?.timer);scan=null;
}
function drawNewMode(){
 const fresh=choosingProject(),confirm=$('[data-do=setPin]');
 if(!fresh){confirm.textContent='确定';confirm.disabled=false;return}
 $('#projectSelection').hidden=!!scan;$('#agSetup').hidden=!scan;
 for(const el of $$('.projectMode button'))el.setAttribute('aria-pressed',String((el.dataset.target==='desktop')===nativeProject));
 $('#createHint').textContent=nativeProject?(pinSeat?'下一步在所选项目里发送一次开场白，合议识别新会话后即可接入。需启用桌面组件。':'确认开始后，自动在所选项目内创建并命名 Codex 桌面会话。首轮后可在桌面端按标题查找。'):
 '由命令行自动创建，会话可能不显示在桌面版。'+(pinSeat?'通过项目 ID 关联。':'在选定的工作目录中启动。');
 confirm.textContent=scan?'绑定桌面会话':nativeProject&&pinSeat?'下一步':nativeProject?'使用新会话':'使用 CLI 新会话';
 confirm.disabled=scan?(!scan.selected||!bridge.online||!!scan.error):!projectPick;
}
function prepareDesktop(){
 const bytes=crypto.getRandomValues(new Uint8Array(6));
 const marker=Array.from(bytes,x=>x.toString(16).padStart(2,'0')).join('');
 scan={marker,previous:null,items:[],selected:'',serial:++scanSerial,waiting:false,
  starter:'合议 '+marker+'。请只回复「就绪」，不要执行操作或访问文件。'};
 $('#agSetup').innerHTML='<div class="line">'+btn('backProjects','‹ 返回项目','tiny accent')+'<div id="sidecarHint"></div></div>'+
  '<h3>在 Antigravity 桌面版打开「'+esc(projectPick.name)+'」</h3><small class="setupId">'+esc(projectInfo(projectPick))+'</small>'+
  '<p>新建对话，粘贴并发送下方开场白。仅含随机标识，会使用一次模型额度。等回复结束后，回到这里确认会话。</p>'+
  '<div class="starter"><span id="starterText">正在核对已有会话…</span>'+btn('copyStarter',icon('copy')+'复制开场白','outline tiny','disabled')+'</div>'+
  '<div class="line candidateHead"><b id="candidateState" role="status"></b>'+btn('scanNow','刷新','tiny accent')+'</div><div id="candidates"></div>';
 drawNewMode();bridgeUI();requestScan();
}
function requestScan(){
 if(!scan||scan.waiting)return;
 clearTimeout(scan.timer);scan.waiting=true;
 post('desktopScan',{ticket:pickerTicket,serial:scan.serial,project:projectPick,baseline:!scan.previous,marker:scan.marker});
}
function receiveScan(x){
 if(!scan||modalType!=='pin'||pinSeat!==1||x.ticket!==pickerTicket||x.serial!==scan.serial||x.projectId!==projectPick.id)return;
 scan.waiting=false;scan.error=x.error||'';
 if(x.previous){
  scan.previous=new Set(x.previous);
  $('#starterText').textContent=scan.starter;
  $('[data-do=copyStarter]').disabled=false;
 }
 const old=scan.items;
 if(x.items&&scan.previous){
  scan.items=x.items.filter(item=>!scan.previous.has(item.id));
  if(!scan.items.some(item=>item.id===scan.selected))scan.selected='';
  const matches=scan.items.filter(item=>item.matched);
  if(!scan.selected&&matches.length===1)scan.selected=matches[0].id;
 }
 if(scan.error){scan.items=[];scan.selected=''}
 if(JSON.stringify(old)!==JSON.stringify(scan.items))drawCandidates();
 $('#candidateState').textContent=scan.error||(scan.items.length?'请核对标题和时间，点选新会话后绑定':'等待该项目内的新会话结束首轮…');
 drawNewMode();
 if(!scan.error)scan.timer=setTimeout(requestScan,2500);
}
function drawCandidates(){
 $('#candidates').innerHTML=scan.items.map((x,i)=>btn('pickDesktop',icon('history')+
   '<div><b>'+esc(x.title||'未命名会话')+'</b><small>'+(x.matched?'标识匹配 · ':'')+esc(x.stamp)+' · '+esc(x.id)+'</small></div>',
   'projectChoice','data-i="'+i+'" aria-pressed="'+(scan.selected===x.id)+'"')).join('');
}
function commitProject(){
 if(!projectPick||!projectReady)return;
 if(nativeProject&&pinSeat&&!scan){prepareDesktop();return}
 const item=scan?.items.find(x=>x.id===scan.selected);
 if(scan&&(!bridge.online||!item||scan.error))return;
 projects[pinSeat]={...projectPick,desktop:nativeProject};
 pins[pinSeat]=item?.id||'';routes[pinSeat]=item?'app':'cli';
 captions[pinSeat]=projectPick.name+' / '+(item?(item.title||'桌面新会话'):nativeProject?'桌面新会话':'CLI 新会话');
 close();drawModels();
}
function pinPanel(i){
 pinSeat=i;options=[];loaded=false;selection=null;
 nativeProject=!projects[i]||!!projects[i].desktop;
 projectRows=[];projectReady=false;projectPick=null;projectError='';
 const ticket=++pickerTicket;
 modal(names[i]+' 会话',
 '<div class="pinSwitch">'+btn('existingSession',icon('history')+'已有会话')+btn('newSession',icon('plus')+'在项目中新建')+'</div>'+
 '<div id="existingSession"><div class="findbar"><select id="projectFilter" aria-label="按项目筛选"><option value="">全部项目</option></select><input id="pinValue" autocomplete="off" spellcheck="false" placeholder="搜索项目、会话名称、ID 或日期"></div>'+
 (i?'<div id="bridgeState" class="notes">检测桌面组件中…</div>':'')+
 '<div class="line pickTools"><label><input type="checkbox" id="otherIds">显示子会话及未命名记录</label><small id="total"></small></div><div id="localIds">正在读取会话…</div><div class="selectedLine" id="picked"></div></div>'+
 '<div id="newSession" hidden><div id="projectSelection"><div class="projectMode">'+btn('modeProject','桌面新会话','','data-target="desktop"')+btn('modeProject','CLI 新会话','','data-target="cli"')+'</div><div class="projectSearch"><input id="projectSearch" autocomplete="off" spellcheck="false" aria-label="搜索已有项目" placeholder="搜索项目名称、'+(i?'项目 ID':'工作目录')+'"><small id="projectCount"></small></div>'+
 '<div id="projectList">正在读取本机项目…</div><div class="projectHint">'+icon('info')+'<span id="createHint"></span></div></div><div id="agSetup" hidden></div></div>',
 btn('clearPin','清除选择')+btn('close','取消','outline')+btn('setPin','确定','primary'),'pin');
 $('#pinValue').oninput=()=>{const q=$('#pinValue').value.trim().toLowerCase();selection=options.find(x=>x.id===q)||null;drawOptions()};
 $('#projectFilter').onchange=()=>{selection=null;drawOptions()};
 $('#otherIds').onchange=()=>{selection=null;updateProjects();drawOptions()};
 $('#projectSearch').oninput=drawProjectList;
 showPicker(!!projects[i]&&!pins[i]);
 post('projects',{seat:i,ticket});post('sessions',{seat:i,ticket});if(i)post('bridge');
}
function acceptPin(clear){
 if(!clear&&choosingProject()){commitProject();return}
 const v=clear?'':selection?.id||$('#pinValue').value.trim().toLowerCase();
 if(!clear&&!v){say('请选择一条会话');return}
 if(v&&!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(v)){say('请点击一条会话，或粘贴完整 UUID');return}
 if(v&&!loaded){say('正在读取会话索引，请稍候');return}
 const row=clear?null:selection||options.find(x=>x.id===v);
 if(v&&!row){say('未找到对应的本机会话。请确认 ID 和客户端。');return}
 projects[pinSeat]=null;
 pins[pinSeat]=v;routes[pinSeat]=row?.route||'';captions[pinSeat]=row?labelFor(row):'';
 if(!v&&desk(pinSeat)){tune[modelKey(pinSeat)]='';tune[levelKey(pinSeat)]=''}
 close();drawModels();
}
function pairSummary(ids,labels,o,r,targets){
 return names.map((name,i)=>'<div class="setting pairSummary"><div class="line">'+who(i)+'<small>'+esc(labelModel(i,o))+'</small></div><b>'+esc(labels?.[i]||(r?.[i]==='manual'?'手动接入':ids[i]?'已指定会话':desk(i)?'手动接入':'新建并沿用'))+'</b>'+
 (targets?.[i]&&!ids[i]?'<small class="projectSummary">'+esc(projectInfo(targets[i]))+'</small>':'')+
 (ids[i]?'<small>'+esc(byRoute[r?.[i]]||'本机')+' · '+esc(ids[i])+'</small>':'')+'</div>').join('');
}
function pinJob(){
 if(job.demo)return '';
 return (job.groupName?'<div class="groupTitle">'+icon('link')+esc(job.groupName)+'</div>':'')+
 '<div class="jobpins">'+[0,1].map(i=>btn('copyId','<b>'+names[i]+'</b> '+esc(job.captions?.[i]||byRoute[job.routes[i]]||'接入中')+' · '+(job.pins[i]?esc(shortId(job.pins[i]))+' '+icon('copy'):'等待绑定'),'tiny','data-i="'+i+'" '+(job.pins[i]?'title="'+esc(job.pins[i])+'，点击复制"':'disabled'))).join('')+(job.pins[0]&&!liveJob(job)&&!viewer?btn('openCodex','打开 Codex 原会话','tiny accent'):'')+(job.pins.every(Boolean)&&!liveJob(job)?btn('reuse','沿用会话','tiny accent')+btn('saveTaskPair','保存为组合','tiny accent'):'')+'</div>'+
 '<div class="requested">'+names.map((n,i)=>'<span title="'+esc(job.captions?.[i])+'">'+n+' · '+esc(labelModel(i,job.options))+'</span>').join('')+'</div>';
}
function savePair(fromTask){
 const g=fromTask?null:currentPair();
 groupDraft=fromTask?{pins:job.pins,routes:job.routes,captions:job.captions||['',''],settings:modelCopy(job.options)}:{pins:[...pins],routes:[...routes],captions:[...captions],settings:modelCopy(tune)};
 if(groupDraft.pins.some(x=>!x)){say('请先选好两个已有会话。自动新建的会话也能在任务完成后保存为组合。');return}
 takeGroup=!fromTask;
 modal('保存会话组合','<label>组合名称<input id="groupName" maxlength="48" placeholder="例如 论文互审、方案讨论" value="'+esc(g?.name||'')+'"></label><p>保存两个会话及各自的模型和强度。不会保存任务正文或附件。</p>'+pairSummary(groupDraft.pins,groupDraft.captions,groupDraft.settings,groupDraft.routes),
  btn('close','取消')+(g?btn('createGroup','另存为','outline')+btn('updateGroup','更新当前组合','primary'):btn('createGroup','保存组合','primary')),'saveGroup');
 $('#groupName').focus();$('#groupName').select();
}
function groupManager(){
 modal('管理会话组合',groups.map(g=>'<div class="stored"><div class="line"><h3>'+esc(g.name)+'</h3><div class="row">'+btn('loadGroup','使用','tiny accent','data-id="'+g.id+'"')+btn('renameGroup','改名','tiny','data-id="'+g.id+'"')+btn('removeGroup','删除','tiny bad','data-id="'+g.id+'"')+'</div></div>'+names.map((n,i)=>'<p>'+n+' · '+esc(g.captions?.[i]||shortId(g.pins[i]))+'<br><small>'+esc(labelModel(i,g.settings))+'</small></p>').join('')+'</div>').join('')||'<p>还没有保存的组合。先在首页选择两个会话，再点击「保存组合」。</p>',btn('close','关闭','outline'),'manage');
}
function manageOne(id,del){
 const g=groups.find(x=>x.id===id);if(!g)return;
 modal(del?'删除组合':'修改组合名',del?'<p>仅移除组合「'+esc(g.name)+'」。两端会话及任务记录均保留。</p>':'<label>组合名称<input id="groupName" maxlength="48" value="'+esc(g.name)+'"></label>',
 btn('manage','取消')+btn(del?'delOk':'renameOk',del?'确认删除':'保存','primary','data-id="'+id+'"'),'manage');
}
function onGroups(x){
 const isSave=x.action==='save';groups=x.all;
 if(isSave&&takeGroup)groupId=x.item.id;
 if(x.action==='delete'&&!currentPair())groupId='';
 drawGroups();drawPins();
 if(isSave){close();say('已保存组合「'+x.item.name+'」')}else groupManager();
}
