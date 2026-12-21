'use strict';
const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)];
const shape={
sidebar:'M3 4h18v16H3zM9 4v16',source:'m8 6-6 6 6 6m8-12 6 6-6 6M14 4l-4 16',
expand:'M3 9V3h6m6 0h6v6M3 15v6h6m6 0h6v-6',restore:'M9 3v6H3m12-6v6h6M9 21v-6H3m12 6v-6h6',list:'M8 6h13M8 12h13M8 18h13M3 6h1M3 12h1M3 18h1',
link:'M9 15l6-6m-3-2 2-2a4.2 4.2 0 0 1 6 6l-3 3m-5 3-2 2a4.2 4.2 0 0 1-6-6l3-3',
plus:'M12 5v14M5 12h14',minus:'M5 12h14',arrow:'M4 12h16m-6-6 6 6-6 6',next:'m9 6 6 6-6 6',back:'m15 6-6 6 6 6',close:'M6 6l12 12M6 18 18 6',
chat:'M13 16H8l-5 4V7a3 3 0 0 1 3-3h9a3 3 0 0 1 3 3v3M7 8h6M7 12h3 M15 11h5a2 2 0 0 1 2 2v8l-3-2h-4a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2Z',
pen:'M12 4H6a3 3 0 0 0-3 3v11a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3v-6M8 16l1-4L19 2l3 3-10 10-4 1Zm8-11 3 3',
clip:'m20 11-8.7 8.7a5.6 5.6 0 0 1-8-8L13 2a4 4 0 0 1 5.6 5.6L9 17.2a2.3 2.3 0 0 1-3.2-3.3L15 4.7',
help:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM9.1 9a3 3 0 1 1 4.3 2.7q-1.4.7-1.4 2.3M12 17v.1',
info:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM12 8v.1M12 11v5',
shield:'M12 2Q7 5 4 5v6q0 7 8 11 8-4 8-11V5q-4 0-8-3Zm-4 9 3 3 5-5',
folder:'M3 6q0-2 2-2h5l3 3h7q1 0 1 2v9q0 2-2 2H5q-2 0-2-2ZM3 10h18',
play:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM10 8l6 4-6 4Z',
settings:'M10 2h4l.7 2.6 2 .9 2.4-1.2 2.2 3-1.7 2 .4 2 2 1.7-1.2 3.6-2.8-.1-1.4 1.6.2 2.6-3.8 1.2-1.4-2.2-2-.2-2 1.5-3-2.5 1.2-2.4-.8-2.2-2.7-.6v-3.5L5 9l.9-2.3-1-2.1L8 3l2 1.5ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0Z',
sliders:'M3 6h5m4 0h9M3 18h9m4 0h5M3 12h10m4 0h4M8 4v4m9 2v4m-5 2v4',
history:'M3 12a9 9 0 1 0 2-6L3 9m0-5v5h5m4-2v6l3 2',
spark:'M10 3q1 8 8 9-7 1-8 9-1-8-8-9 7-1 8-9ZM19 2v6m-3-3h6',
swap:'M3 8h17l-4-4m5 12H4l4 4',
copy:'M10 8h9q2 0 2 2v9q0 2-2 2h-9q-2 0-2-2v-9q0-2 2-2ZM4 16q-1 0-1-2V5q0-2 2-2h9q2 0 2 1',
save:'M12 3v12m-5-5 5 5 5-5M4 16v3q0 2 2 2h12q2 0 2-2v-3',pause:'M8 5v14m8-14v14'};
const icon=n=>'<i><svg viewBox="0 0 24 24"><path d="'+shape[n]+'"/></svg></i>';
$$('[data-icon]').forEach(n=>n.outerHTML=icon(n.dataset.icon));
const names=['Codex','Antigravity'],labels={approved:'双方同意',disputed:'待复核',running:'进行中',queued:'排队中',paused:'已暂停',failed:'需要处理'};
const logos=['<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2 21 7v10l-9 5-9-5V7Z M8 9l3 3-3 3m5 0h3"/></svg>','<svg viewBox="0 0 26 24"><path d="M2 20C8 18 8 4 13 4s5 14 11 16" fill="none" stroke-width="4" stroke-linecap="round" stroke="url(#ag)"/><defs><linearGradient id="ag" x2="100%"><stop stop-color="#4285f4"/><stop offset=".3" stop-color="#21ac79"/><stop offset=".55" stop-color="#fbbc04"/><stop offset=".85" stop-color="#ec5146"/></linearGradient></defs></svg>'];
let sequence=0;
const who=i=>'<div class="who"><span class="logo">'+logos[i].replaceAll('ag)',"ag"+(++sequence)+')').replace('id="ag"','id="ag'+sequence+'"')+'</span>'+names[i]+'</div>';
$('#peers').innerHTML=who(0)+icon('swap')+who(1);
const waves=(color,flip)=>Array.from({length:16},(_,k)=>'<path d="M-12 '+(94+k*3)+' C115 '+(15+4*k)+' 200 '+(179-k*3)+' 370 '+(3+5*k)+'" stroke="'+color+'" opacity=".26" stroke-width=".85" fill="none" '+(flip?'transform="translate(350 0) scale(-1 1)"':'')+'/>').join('');
$('#pairArt').innerHTML='<svg viewBox="0 0 350 125" preserveAspectRatio="none">'+waves('#a6b8ff',true)+waves('#51ecda',false)+'</svg>';
const esc=t=>String(t??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const btn=(act,text,cls='',data='')=>'<button class="'+cls+'" data-do="'+act+'" '+data+'>'+text+'</button>';
const post=(cmd,obj={})=>window.chrome.webview.postMessage({cmd,...obj});
const m=$('#modal'),main=$('#main'),brief=$('#brief');
const viewer=document.body.dataset.mode==='reader';
let writing=false,rounds=5,files=[],settings={},checks=[],historyList=[],job=null,tab='',pick=-1,reading=false,starting=false,toastTime,modalType='',miss=0;
// Keep the unsubmitted new-task draft separate from each continuation draft.
let baseTask=null;
const drafts=new Map();
function switchDraft(parent=null,submitted=false){
 const key=baseTask?.id||'',next=parent?.id||'';
 if(key===next&&!submitted)return;
 if(!submitted){
  drafts.set(key,{brief:brief.value,files,writing,rounds,directing,controlDraft,editor:$('#editor').value,
   groupId,projects,pins,routes,captions,tune});
 }
 const saved=drafts.get(next);
 drafts.delete(next);
 baseTask=parent;
 if(saved){
  ({files,writing,rounds,directing,controlDraft,groupId,projects,pins,routes,captions,tune}=saved);
  brief.value=saved.brief;$('#editor').value=saved.editor;
 }else if(parent){
  groupId='';projects=[null,null];pins=[...parent.pins];routes=[...parent.routes];
  captions=parent.captions.map((v,i)=>v||(routes[i]==='manual'?'手动接入':shortId(pins[i])));
  tune=modelCopy(parent.options);writing=parent.writing;rounds=Math.min(10,parent.rounds||5);
  directing=!!parent.command;controlDraft=defaultControl(parent);
  $('#editor').value=String(parent.editor);brief.value='';
  files=parent.sources.map(({name,content})=>({name,content}));
 }else{
  brief.value='';files=[];setPair(null);
 }
 setControlForm();drawGroups();drawModels();
}
function iterationHeader(){
 const p=baseTask;
 $('#home').classList.toggle('iterating',!!p);
 $('#iteration').hidden=!p;
 $('#groups').disabled=!!p;
 $('#iteration').innerHTML=p?'<div class="iterationText"><div class="row"><span class="badge">第 '+((p.previous?.version||0)+2)+' 版</span><strong>'+esc(p.title)+'</strong></div>'+
 '<small>沿用原会话、上一版要求、'+(p.command?'执行与验收记录。':(p.writing?'合并稿':'结论')+'与双方终审意见。')+(p.status==='disputed'?'上一版仍有分歧。':'')+(p.sources.length?'原材料已带入，可移除或补充。':'')+'</small></div>'+
 btn('basePreview','查看上一版','outline tiny')+btn('new','返回新建','tiny'):'';
}
function previewPrevious(p){
 modal('上一版 · '+esc(p.title),'<div class="previousBody">'+
 [['任务要求',p.brief],[ (p.directed?'执行与验收':p.writing?'合并稿':'研讨结论')+(p.disputed?' · 待复核':''),p.result],
 ...(p.directed?[]:names.map((n,i)=>[n+' 终审',p.votes[i]]))].map(([name,t])=>'<h3>'+name+'</h3><article class="mdBody">'+typeset(t)+'</article>').join('')+'</div>',
 btn('close','返回','primary'));
 watchMath();
}
function previousOf(j){
 const last=j.steps.at(-1),fin=j.steps.findLast(s=>solo(s)&&s.answer[j.editor]);
 return {title:j.title,brief:j.brief,writing:j.writing,directed:!!j.command,disputed:j.status==='disputed',result:j.command?.summary||fin?.answer[j.editor]||'',votes:last.answer};
}
function iterationLinks(j){
 const p=j.previous,next=historyList.filter(x=>x.parentId===j.id);
 if(!p&&!next.length)return '';
 const go=(id,title)=>btn('show',esc(title),'tiny accent','data-id="'+esc(id)+'"');
 return '<div class="iterationLinks">'+(p?'<span class="badge">第 '+(p.version+1)+' 版</span>'+
 (historyList.some(x=>x.id===p.id)?go(p.id,'上一版 · '+p.title):btn('basePreview','查看上一版快照','tiny accent')):'')+
 next.map(x=>go(x.id,'后续 · '+x.title)).join('')+'</div>';
}
function editRequest(parent){
 if(starting||reading){say('请等待当前操作完成');return false}
 switchDraft(parent);job=null;page();brief.focus();return true;
}
/*SELECTION*/
/*READER*/
/*DIRECTION*/
function say(s){
 const t=$('#toast');(m.open?m:document.body).append(t);t.innerText=s;t.style.display='block';
 clearTimeout(toastTime);toastTime=setTimeout(()=>t.style.display='none',5200);
}
function close(){stopScan();document.body.append($('#toast'));m.close();modalType='';}
m.addEventListener('cancel',e=>{e.preventDefault();close()});
function modal(title,html,buttons='',type=''){
 if(m.open)close();modalType=type;
 m.innerHTML='<div class="line dialogHead"><h2>'+title+'</h2>'+btn('close',icon('close'),'icon')+'</div><div class="dialogBody">'+html+'</div>'+(buttons?'<div class="row foot">'+buttons+'</div>':'');
 m.showModal();m.scrollTop=0;
}
const desk=i=>settings[i?'modeA':'modeC']==='desktop';
function health(){
 let ok=checks.length&&checks.every(x=>x.ok),d=desk(0)||desk(1);
 $('#health').innerHTML='<span class="dot '+(!checks.length?'loading':!ok?'amber':d?'':'green')+'"></span>'+(!checks.length?'检测连接中':!ok?'检查连接':d?'含桌面会话':'两端已登录');
 if(modalType==='settings')checks.forEach((x,i)=>{let el=$('#check'+i);if(el)el.innerText=x.text+(x.version?' · '+x.version:'')});
}
const liveJob=x=>x.status==='running'||x.status==='queued';
const progressById=new Map();
function recordProgress(x){
 const step=x.steps.find(s=>actors(s,x).some(i=>!s.answer[i]));
 if(x.status==='running'&&step)progressById.set(x.id,step.label);
 else progressById.delete(x.id);
 const item=historyList.find(item=>item.id===x.id);
 if(item){item.status=x.status;item.pins=x.pins;item.updated=x.updated}
}
function drawHistory(){
 const running=historyList.filter(x=>x.status==='running'),waiting=historyList.filter(x=>x.status==='queued');
 const others=historyList.filter(x=>!liveJob(x));
 const row=x=>{
  const active=job?.id===x.id,live=liveJob(x),stamp=esc(x.updated.slice(5,16));
  const status=stateLabel(x)||'未知状态';
  const line=(x.version?'第 '+x.version+' 版':x.demo?'演示':x.directed?'指挥':x.writing?'写作':'研讨')+' · '+status+' · '+stamp;
  const detail=live?'<small>'+esc(x.status==='queued'?'等待共用会话':progressById.get(x.id)||'准备中')+'</small>':'';
  return btn('show',icon(x.directed?'sliders':x.writing?'pen':'chat')+'<span>'+esc(x.title)+'</span><div>'+line+'</div>'+detail,
   'hist '+(active?'active ':'')+(live?x.status:''),'data-id="'+esc(x.id)+'" title="'+esc(x.title)+'"');
 };
 const live=running.length+waiting.length;
 $('#historyHeading').textContent=live?'任务':'任务记录';
 $('#history').innerHTML=(live?'<div class="taskCounts"><b>运行中 '+running.length+'</b>'+(waiting.length?'<b>排队 '+waiting.length+'</b>':'')+'</div>':'')+
  running.map(row).join('')+waiting.map(row).join('')+(live&&others.length?'<div class="pastHeading">历史记录</div>':'')+
  others.map(row).join('')||'<div class="empty">'+icon('history')+'暂无任务记录<br>开始后将在这里自动保存</div>';
 if(miss)$('#history').innerHTML+='<small>'+miss+' 条记录读取失败</small>';
}
function hasSharedSession(bound,except=''){
 return names.filter((_,i)=>bound[i]&&historyList.some(x=>x.id!==except&&liveJob(x)&&x.pins?.[i]===bound[i]));
}
function overlapNote(shared){
 if(shared.length)return '<div class="notes queueNote">'+shared.join(' 和 ')+' 会话已有任务。确认后进入队列，前一任务完成后自动开始，会沿用该会话中的上下文。若需并行，请改选独立会话。</div>';
 return historyList.some(liveJob)?'<div class="notes">本任务可以与其他任务同时运行。两端分别使用各自的账号额度。</div>':'';
}
function update(){
 drawPins();
 const mode=directing?'direct':writing?'write':'discuss';
 $$('.mode').forEach(x=>{const on=x.dataset.do===mode;x.classList.toggle('selected',on);x.setAttribute('aria-pressed',on)});
 if($('#peers').dataset.mode!==mode){
  $('#peers').dataset.mode=mode;
  $('#peers').innerHTML=directing?who(1)+icon('arrow')+who(0):who(0)+icon('swap')+who(1);
 }
 $('#fieldLabel').textContent=baseTask?'本次新需求':directing?'任务目标与验收标准':writing?'写作要求':'议题与要求';
 brief.placeholder=baseTask?'只需写下新的要求，例如「保留上一版方案，补充实验步骤和评价指标，再检查双方分歧」…':directing?'写明要完成的工作、可操作的范围、验收标准与需要提交的证据…':writing?'描述文章主题、目标读者、篇幅与风格，或添加待修改的论文和审稿意见…':'输入想讨论的问题，可以补充背景、限制条件，以及你希望双方共同回答的关键问题…';
 $('#lead').textContent=writing?'主编':'汇总方';$('#rounds').textContent=rounds;
 $('[data-do="minus"]').disabled=rounds<=1;$('[data-do="plus"]').disabled=rounds>=10;
 $('#calls').innerHTML='预计 '+(4*rounds+5)+' 次答复，最多 '+(4*rounds+8)+' 次';
 $('#start').innerHTML=(baseTask?'发布新需求':directing?'开始执行':writing?'开始写作':'开始研讨')+icon('arrow');
 $('#start').disabled=reading||starting;
 $('#timeline').innerHTML=(directing?phases:writing?[['独立成稿','各自撰写一份完整初稿'],['自评与互审','逐项评审两份稿件'],['整稿修订','结合两稿和双方意见改写'],['合稿与终审','主编润色，双方核对同一版']]:[['独立分析','两方同时提出自己的判断'],['交叉质询','检查彼此的论据与分歧'],['回应与修正','根据双方意见完善各自结论'],['汇总与表决','双方独立确认同一份结论']]).map(([a,b],i)=>'<div class="phase"><span class="num">'+(i+1)+'</span><div><b>'+a+(i===1&&!directing?'<span class="badge">第 2–3 步 × '+rounds+'</span>':'')+'</b><small>'+b+'</small></div></div>').join('');
 updateControl();
 $('#files').innerHTML=files.map((x,i)=>'<div class="file">'+btn('preview',esc(x.name),'tiny','data-i="'+i+'" title="预览提取的文本"')+btn('remove',icon('close'),'tiny','data-i="'+i+'" title="移除"')+'</div>').join('');
 $('#count').textContent=reading?'正在提取正文…':brief.value.length+' 字'+(files.length?' · 材料 '+files.reduce((a,b)=>a+b.content.length,0)+' 字符':'');
}
function page(){
 if(!job){focused=false;expanded='';if(!viewer)iterationHeader()}
 applyWidths();
 $('#home').hidden=!!job;$('#task').hidden=!job;$('#crumb').innerHTML='工作台 '+icon('next')+' <b>'+(job?(job.demo?'离线演示':job.command?'指挥执行':job.writing?'协同写作':'双向研讨'):baseTask?'继续迭代':'新建任务')+'</b>';
 drawHistory();if(!viewer)update();if(job)render();main.scrollTop=0;
}
function prefs(){
 const field=(i)=>'<div class="setting"><div class="line">'+who(i)+'<small id="check'+i+'">检测连接中</small></div><select id="mode'+i+'"><option value="auto">自动调用 · 本机命令行</option><option value="desktop">桌面会话 · 文件接力</option></select><div id="auto'+i+'"><div class="row"><input id="path'+i+'" value="'+esc(settings[i?'agy':'codex'])+'" placeholder="'+esc(checks[i]?.path||'自动查找程序路径')+'">'+btn('path',icon('folder'),'icon','data-i="'+i+'" title="选择 EXE"')+'</div></div><p id="desk'+i+'">任务开始后，把接入指令发到这个应用的新对话中。需要允许它读写自己的任务文件夹，后续轮次由程序接力。</p><div class="line">'+btn('login','登录已保存的 CLI','tiny accent','data-i="'+i+'"')+'</div></div>';
 modal('连接设置',field(0)+field(1)+'<label>单次等待超时（分钟）<input type="number" min="1" max="180" id="timeout" value="'+(settings.minutes||20)+'"></label><p>Codex 原会话的接收确认与生成答复分别计时。确认时若正在压缩上下文，按检测到的压缩时长延长，最多再延长一个超时周期。</p><p>模型和推理强度在首页选择。修改路径和超时将在新任务或断点继续时生效。登录状态不代表剩余额度。</p>',btn('check','重新检测')+btn('save','保存设置','primary'),'settings');
 for(let i=0;i<2;i++){const sel=$('#mode'+i);sel.value=desk(i)?'desktop':'auto';sel.onchange=()=>{$('#auto'+i).hidden=sel.value==='desktop';$('#desk'+i).hidden=sel.value==='auto';$('#desk'+i).nextElementSibling.hidden=sel.value==='desktop'};sel.onchange()}health();
}
function guide(){
 modal('使用指南','<h3>指挥执行</h3><p>Antigravity 先派工，Codex 执行后由 Antigravity 根据反馈验收。未通过时可下发补做与补证指令。可按轮数、累计运行时间或两者先到者停止。单次等待超时仍遵守连接设置。只读为默认值，如需修改文件，先选择已有 Codex 项目或对应会话，勾选修改权限并核对目录。请备份重要文件。停止后仍需核对已经发给桌面端的任务。</p><h3>继续迭代</h3><p>在已结束的正式任务中点「继续迭代」，只填写新的要求。原材料可以增删，也可以切换研讨或写作。两端会收到上一版要求、结论或合并稿和双方终审意见。每次发布保留独立记录。仅想复用两个会话时，可在「会话与模型」中选择「沿用会话」。</p><h3>多任务</h3><p>任务运行时仍可点「新建任务」。不同会话可并行，同一端共用会话时按提交顺序排队。点击左侧任务单独查看、暂停或中断。若前一项未正常结束，依赖它的任务会停下，等待确认。关闭窗口前请留意全部运行任务，排队项会保留为已暂停。</p><h3>1　选择连接</h3><p>使用本机 Codex、Antigravity 的登录与额度。点击任一端的会话栏，选择「已有会话」或「在项目中新建」。选好项目后默认使用桌面新会话。Codex 在确认开始后自动创建，Antigravity 需要先在所选桌面项目发送一次开场白，再回到合议核对并绑定。请等任务结束后再在原会话发言。切换到「CLI 新会话」可全自动创建，但桌面端可能不显示。两端可分别选择。未选项目时，按连接设置使用 CLI 或手动接入。后续轮次沿用首轮会话。选择两端并分别设置模型和推理强度后，点「保存组合」。以后在首页直接选组合即可。临时调整不会覆盖组合。Antigravity 桌面 ID 需在 Automations 启用合议组件，CLI ID 可直接恢复。请避免同时在同一会话手动发言。想沿用桌面所选模型，可在连接设置中选择桌面会话，按任务页提示接入。</p><h3>2　添加任务与材料</h3><p>支持 TXT、MD、DOCX、PDF、TeX、Bib、CSV 和 JSON。点击附件名可预览提取的文本。请自行核对表格、公式、引用和扫描页，图片不会发送。只添加有权与双方共享的资料。</p><h3>3　设定轮次</h3><p>首轮之前双方独立作答。每轮先各自评审，再各自修订。最后由指定一方合并，双方审同一份文本。若有保留，多进行一次修改与复核。仍有分歧时，结果显示“待复核”。两端同意不代表事实已经查证。</p><h3>4　暂停与交付</h3><p>暂停会等当前步骤结束。中断会停止本机命令或等待，无法撤回已经发送的消息。选择记录后可以继续，已保存答复会复用。最终可导出 Markdown、基础 Word 和纯文本。</p><h3>5　阅读与对照</h3><p>拖动两篇答复之间的竖条来分配宽度，拖最右侧的竖条调整整个阅读区。双击可分别恢复平分和铺满。任务记录栏也能拖动，左上角按钮可以收起它。</p><p>点「目录」跳转到标题，点每栏右上角的展开图标单独阅读。点「专注阅读」可以隐藏其他信息，按 Esc 逐层返回。「原文」显示 Markdown 源码。复制答复保留原文，点击正文链接会复制网址。</p><h3>存储与隐私</h3><p>任务和提取的材料以明文保存在应用目录下的“任务记录”。两端产品可能各自保存会话。离线演示使用固定样例，不会把输入发送给模型。</p>',btn('close','知道了','primary'));
}
function solo(s){return ['merge','fix'].includes(s.kind)}
function actors(s,j=job){return s.kind==='execute'?[0]:['inspect','dispatch'].includes(s.kind)?[1]:solo(s)?[j.editor]:[0,1]}
function done(s){return actors(s).every(i=>s.answer[i])}
function taskBody(s,i){
 let text=s.answer[i],err=s.error[i],wait=job.status==='running'&&s===job.steps.find(z=>!done(z));
 let status=job.routes[i]!=='cli'&&!job.demo?'等待桌面会话回复':'正在生成答复…';
 if(i===0&&/already has an active writer/i.test(err||''))err='上次直接恢复时，Codex 桌面端已持有这个会话。新版会先检查原会话，必要时通过队列接入。';
 if(i===0&&s.queuePhase)status=({submitting:'正在提交到 Codex 原会话…',pending:'已收到队列回执，等待原会话接收…',queued:'消息正在 Codex 原会话中排队…',compacting:'Codex 正在压缩上下文，合议会继续等待…',confirming:'正在核对 Codex 消息与执行轮次…',working:'原会话已接收，等待最终答复…'})[s.queuePhase]||status;
 if(i===1&&['submitting','pending','queued','compacting','confirming'].includes(s.queuePhase))status='等待 Codex 确认后下发';
 if(i===1&&job.codexOnly)status='仅重试 Codex，本端未启动';
 const key=articleKey(s,i);
 return '<div class="result box seat'+i+'" data-key="'+esc(key)+'"><div class="line docTop">'+who(i)+(text?docTools(s,i):'')+'</div>'+
 (text?showText(text,key):err?'<p class="bad">'+esc(err)+'</p>':'<div class="standby row"><span class="dot '+(wait&&!(i===1&&job.codexOnly)?'loading':'')+'"></span>'+(wait?status:job.command&&job.status==='disputed'?'已停止，未收到本步答复':'等待执行')+'</div>')+
 (text?'<details class="details"><summary>'+esc(s.dates[i])+' · '+text.length+' 字符'+(!i&&s.queueTurn?' · 原会话队列':'')+'</summary><div>'+esc(s.session[i]||'本地记录')+'</div></details>':'')+'</div>';
}
function render(){
 let j=job,finished=['approved','disputed'].includes(j.status),running=j.status==='running',queued=j.status==='queued',at=j.steps.findIndex(s=>!done(s));
 let ans=j.steps.reduce((n,s)=>n+s.answer.filter(Boolean).length,0),total=j.steps.reduce((n,s)=>n+actors(s).length,0);
 let pos=at<0?j.steps.length-1:at,fin=j.steps.findLast(s=>solo(s)&&done(s));
 let head='<h1 class="tasktitle">'+esc(j.title)+'</h1><div class="taskhead"><span class="badge '+(['failed','disputed'].includes(j.status)?'warn':'')+'">'+esc(stateLabel(j))+'</span><small>'+(j.command?'Antigravity 指挥 · Codex 执行':j.rounds+' 轮 · '+names[j.editor]+(j.writing?' 主编':' 汇总'))+' · '+esc(j.created.slice(5,16))+'</small><div class="actions">'+btn('folder',icon('folder')+'文件夹')+btn('exportAll','导出全过程','outline')+(running?btn('stop','中断','outline')+btn('pause',icon('pause')+'暂停','primary'):queued?btn('cancelQueue','取消排队','outline'):finished?btn('export',icon('save')+(j.status==='disputed'?'导出待复核版':'导出结果'),canIterate(j)?'outline':'primary')+(canIterate(j)?btn('iterate',icon('plus')+'继续迭代','primary'):''):btn('resume','从断点继续','primary'))+'</div></div>';
 head='<div class="taskMeta">'+head+iterationLinks(j);
 if(!j.demo&&!viewer)head+='<details id="sessionMore" '+(openDetails?'open':'')+'><summary>会话与模型'+(j.groupName?' · '+esc(j.groupName):'')+'</summary>'+pinJob()+'</details>';
 if(j.command)head+=commandStatus(j);
 if(queued)head+='<div class="notes queueNote">共用会话或可写项目正在执行其他任务。前一任务完成后会自动开始，取消排队会保留本次内容。退出合议时，排队的任务会暂停。</div>';
 else if(j.demo)head+='<div class="notes">离线演示 · 内容为预设示例，未调用任何模型。</div>';
 else if(running&&!viewer){
  const seats=[0,1].filter(i=>j.routes[i]==='manual');
  if(j.codexOnly)head+='<div class="notes">正在单独补取 Codex 的本步答复，未启动 Antigravity。收到后会暂停。</div>';
  else if(j.routes[1]==='app')head=head.replace('</details>','<div class="notes">请保持 Antigravity 运行，出现文件访问请求时核对本任务目录。'+btn('box','打开专属文件夹','tiny accent','data-i="1"')+'</div></details>');
  if(!j.codexOnly&&seats.length)head+='<div class="notes">'+(j.previous?'请回到此前使用的原桌面对话，发送本次新的接入指令。':'请在对应的桌面应用里打开专属文件夹，新建对话并发送接入指令。')+'后续将自动等待回复。如会话提前结束，可再次发送指令。'+seats.map(i=>'<div class="line">'+who(i)+btn('box','专属文件夹','outline tiny','data-i="'+i+'"')+btn('invite','复制接入指令','outline tiny','data-i="'+i+'"')+'</div>').join('')+'</div>';
 }
 if(!j.command&&!viewer&&!j.demo&&!running&&!queued&&!finished&&at>=0&&j.pins[0]&&j.routes[0]==='cli'&&actors(j.steps[at]).includes(0)&&!j.steps[at].answer[0])
  head+='<div class="notes line"><span>只补当前步骤，完成后暂停。双端继续请选「从断点继续」。</span>'+btn('oneCodex','仅重试 Codex','outline')+'</div>';
 else if(!viewer&&!running&&!finished&&j.codexOnly&&j.status==='paused')head+='<div class="notes">单端操作已结束。点击「从断点继续」将按原任务恢复双端协作。</div>';
 if(!finished&&j.command)head+=commandProgress(j,pos,ans);
 else if(!finished)head+='<div class="progress box"><div class="line"><b>'+esc(j.steps[pos].label)+'</b><small>已收 '+ans+' / '+total+' 份答复</small></div><div class="track"><div style="width:'+100*ans/total+'%"></div></div></div>';
 if(j.status==='failed')head+='<div class="notice">'+esc(j.issue||'当前步骤缺少有效答复。检查下方报错和连接设置后，可从断点继续。')+btn('settings','连接设置','tiny accent')+'</div>';
 if(j.command&&finished)head+='<div class="'+(j.status==='approved'?'notes':'notice')+'">'+esc(j.command.reason)+(j.status==='approved'?'':'。尚未验收通过，请检查原会话与逐步记录。')+'</div>';
 else if(j.status==='disputed')head+='<div class="notice">复核仍有保留意见。以下是候选版本，请查看双方复核理由后再决定是否采用。</div>';
 if(finished&&tab===''&&pick<0)tab='final';
 let tabs=[...(finished&&j.command?[['final','执行与验收']]:finished?[['final',j.writing?'合并稿':'研讨结论'],['votes',j.steps.at(-1).kind==='vote'?'双方终审':'双方复核']]:[]),['steps','逐步记录'],['info','任务与材料']];
 let body='</div><div class="tabs">'+tabs.map(([k,t])=>btn('tab',t,(tab||'steps')===k?'on':'','data-target="'+k+'"')).join('')+readerBar()+'</div>';
 if(tab==='final'&&finished&&j.command){
  body+='<div class="result box"><div class="line docTop"><h2>执行与验收</h2>'+btn('copyReport',icon('copy')+'复制报告','tiny')+'</div>'+showText(j.command.summary,j.id+'-summary')+'</div>';
 }else if(tab==='final'&&fin){
  body+='<div class="result box"><div class="line docTop"><h2>'+(j.writing?'最终合稿':'汇总结论')+(j.status==='disputed'?' · 待复核':'')+'</h2>'+docTools(fin,j.editor,true)+'</div>'+showText(fin.answer[j.editor],articleKey(fin,j.editor))+'</div>';
 }else if(tab==='votes'&&finished){
  body+=sideBySide(j.steps.at(-1));
 }else if(tab==='info'){
  body+='<div class="result box infoBox"><div class="line docTop"><h2>'+(j.previous?'本次新需求':'任务要求')+'</h2>'+(j.previous?btn('basePreview','查看上一版快照','outline tiny'):'')+'</div>'+showText(j.brief)+'<div class="sourceRow">'+j.sources.map((x,i)=>btn('readSource',icon('clip')+esc(x.name)+' · '+x.content.length+' 字符','outline tiny','data-i="'+i+'"')).join('')+'</div></div>';
 }else{
  let n=pick<0?pos:pick,s=j.steps[n];
  body+='<div class="line picker">'+btn('prev',icon('back'),'outline','aria-label="上一步" '+(n===0?'disabled':''))+'<select id="stage" aria-label="选择轮次">'+j.steps.map((q,k)=>'<option value="'+k+'" '+(n===k?'selected':'')+'>'+(done(q)?'✓　':k===pos?'●　':'○　')+esc(q.label)+'</option>').join('')+'</select>'+btn('next',icon('next'),'outline','aria-label="下一步" '+(n===j.steps.length-1?'disabled':''))+(pick>=0&&!finished?btn('follow','跟随进度','tiny accent'):'')+'</div>'+(actors(s).length===1?taskBody(s,actors(s)[0]):sideBySide(s));
 }
 renderDocs(head+body);
 if($('#stage'))$('#stage').onchange=e=>{pick=+e.target.value;render()};
}
function run(demo){
 if(starting)return;
 starting=true;update();post('start',{...(!demo&&baseTask?{parentId:baseTask.id}:{}),job:{brief:demo?'示例':brief.value.trim(),sources:demo?[]:files,rounds:directing?directionLimits().rounds:rounds,writing,command:activePlan(),editor:+$('#editor').value,demo,pins,routes,captions,projects,options:tune,groupName:currentPair()?(currentPair().name+(groupChanged()?'（本次调整）':'')):''}});
}
function example(){
 brief.value=directing?'请制定一份 30 分钟组会议程。逐项写明时间、负责人、交付物和复查安排。验收时独立复算总时长，缺失事项必须补齐。':writing?'为研究组撰写一篇 800 字左右的中文短文，讨论如何设计可复现的消融实验。用一个明确标注为假设的例子说明对照组、变量和评价指标。不要虚构实验结果与引用。':'研究组每周有一次 60 分钟例会。怎样把会议缩短到 30 分钟，同时保留充分的技术讨论？请比较不同安排，给出可试行两周的具体方案和评价标准。';update();brief.focus();
}
function begin(resume=false){
 if(starting)return;
 if(!resume&&!brief.value.trim()){say('请先填写任务要求');brief.focus();return}
 if(resume&&job.demo){post('resume',{id:job.id});return}
 if(!checks.length||!modelsLoaded&&((resume?job.options:tune).modelA)){say('正在检测连接和模型，请稍候');return}
 const bound=resume?job.pins:pins;
 if(checks.some((x,i)=>!x.ok&&!bound[i])){prefs();say('请先检查未就绪的一端，或选用桌面会话。');return}
 let n=resume?job.rounds:directing?directionLimits().rounds:rounds;
 const plan=resume?job.command:activePlan();
 if(!resume&&plan){
  const {rule}=controlDraft;
  if(rule!=='clock'&&(!Number.isInteger(n)||n<1||n>100)){say('轮数请填 1 到 100 的整数');$('#turnCap').focus();return}
  if(rule!=='rounds'&&(!Number.isInteger(plan.minutes)||plan.minutes<1||plan.minutes>1440)){say('分钟请填 1 到 1440 的整数');$('#minuteCap').focus();return}
 }
 const shared=hasSharedSession(bound,resume?job.id:''),schedule=overlapNote(shared);
 const parent=resume?null:baseTask;
 const context=parent?'<div class="notes">接续「'+esc(parent.title)+'」。上一版要求、'+(parent.command?'执行与验收记录':(parent.writing?'合并稿':'结论')+'和双方终审意见')+'将随新需求发给原会话。'+(parent.status==='disputed'?'上一版仍待复核。':'')+(routes.includes('manual')?'手动接入端请在原对话重新发送接入指令。':'')+'原任务保持不变。</div>':'';
 modal(resume?'继续此任务':parent?'确认发布新需求':'确认下发任务',schedule+context+confirmCommand(resume,n,plan)+'<p>将把任务、附件提取文本与后续答复交给两端处理。请确认材料可以共享。'+(resume?'本次保留原会话、模型和强度，使用最新路径与超时。已有答复不会重复生成。':plan?(n?'最多 '+(2*n+1)+' 次答复。':'按时间推进，答复次数不固定。')+'将使用双方账号额度。':'本次 '+n+' 轮，预计 '+(4*n+5)+' 次答复，最多 '+(4*n+8)+' 次，使用双方账号额度。')+'</p>'+(resume?(job.groupName?'<p>组合 '+esc(job.groupName)+'</p>':''):(currentPair()?'<p>组合 '+esc(currentPair().name)+(groupChanged()?'（本次调整）':'')+'</p>':''))+pairSummary(bound,resume?job.captions:captions,resume?job.options:tune,resume?job.routes:routes,resume?job.projects:projects)+'<p>材料共 '+(resume?job.sources:files).length+' 份。'+(bound.some(Boolean)?'指定的原会话会继续保留上下文。请核对 ID，并确保没有其他任务同时占用这些会话。':(resume?job.routes.includes('manual'):[0,1].some(manualSeat))?'请在开始后复制桌面接入指令。':'可以在任务页随时暂停。')+'</p>',btn('close','取消')+btn(resume?'continue':'confirm',shared.length?'确认排队':'确认开始','primary'));
}
brief.addEventListener('input',update);
document.addEventListener('click',e=>{
 const el=e.target.closest('[data-do]');if(!el)return;
 const {do:cmd,id,target}=el.dataset,i=+el.dataset.i||0,jid=job?.id;
 switch(cmd){
 case 'side':fitText(()=>view.collapsed=!view.collapsed);saveReading();break;
 case 'fontDown':case 'fontUp':case 'fontReset':
  fitText(()=>view.font=cmd==='fontReset'?16:sizeClamp(view.font+(cmd==='fontUp'?1:-1),13,24));saveReading();break;
 case 'rawView':rawView=!rawView;render();break;
 case 'focusRead':focusToggle();break;
 case 'expandDoc':expandToggle(el.dataset.docid);break;
 case 'copyCode':post('copy',{text:el.closest('.codeBox').querySelector('code').textContent});break;
 case 'pin':pinPanel(i);break;
 case 'existingSession':showPicker(false);break;
 case 'newSession':{
  const filter=$('#projectFilter').value;
  if(filter&&projectRows.some(p=>p.name===filter)&&!$('#projectSearch').value){
   $('#projectSearch').value=filter;drawProjectList();
  }
  showPicker(true);break;
 }
 case 'pickProject':{
  projectPick=projectRows[i];
  for(const row of $$('#projectList .projectChoice')){
   const selected=+row.dataset.i===i;
   row.setAttribute('aria-pressed',String(selected));
  }
  drawNewMode();break;
 }
 case 'modeProject':nativeProject=target==='desktop';drawNewMode();break;
 case 'backProjects':stopScan();drawNewMode();break;
 case 'copyStarter':if(scan?.previous)post('copy',{text:scan.starter});break;
 case 'scanNow':requestScan();post('bridge');break;
 case 'pickDesktop':scan.selected=scan.items[i].id;drawCandidates();drawNewMode();break;
 case 'openCodex':post('openCodex',{id:jid});break;
 case 'clearPin':acceptPin(true);break;
 case 'usePin':selection=options.find(x=>x.id===id&&x.route===target);drawOptions();break;
 case 'setPin':acceptPin(false);break;
 case 'saveGroup':case 'saveTaskPair':savePair(cmd==='saveTaskPair');break;
 case 'createGroup':case 'updateGroup':post('group',{target:'save',group:{...groupDraft,id:cmd==='updateGroup'?groupId:'',name:$('#groupName').value.trim()}});break;
 case 'manage':groupManager();break;
 case 'loadGroup':setPair(groups.find(g=>g.id===id));close();break;
 case 'renameGroup':case 'removeGroup':manageOne(id,cmd==='removeGroup');break;
 case 'delOk':case 'renameOk':post('group',{target:cmd==='delOk'?'delete':'rename',group:{id,name:$('#groupName')?.value.trim()||''}});break;
 case 'reloadModels':say('正在刷新模型目录…');post('models');break;
 case 'bridge':case 'install':post(cmd);break;
 case 'copyId':post('copy',{text:job.pins[i]});break;
 case 'iterate':if(!viewer&&job&&!job.demo&&['approved','disputed'].includes(job.status))editRequest(job);break;
 case 'basePreview':previewPrevious(job?job.previous:previousOf(baseTask));break;
 case 'reuse':if(reading||starting)break;switchDraft(null);directing=!!job.command;controlDraft=defaultControl(job);setControlForm();setPair({pins:job.pins,routes:job.routes,captions:job.captions,settings:job.options});writing=job.writing;rounds=Math.min(10,job.rounds||5);$('#editor').value=String(job.editor);job=null;page();brief.focus();break;
 case 'new':editRequest(null);break;
 case 'direct':case 'write':case 'discuss':directing=cmd==='direct';writing=cmd==='write';update();break;
 case 'minus':case 'plus':rounds=Math.min(10,Math.max(1,rounds+(cmd==='plus'?1:-1)));update();break;
 case 'example':if(brief.value.trim())modal('替换当前文字','<p>示例会替换输入框中的内容，保留已添加的材料。</p>',btn('close','取消')+btn('fill','填入示例','primary'));else example();break;
 case 'fill':close();example();break;
 case 'add':if(!reading)post('add');break;
 case 'remove':files.splice(i,1);update();break;
 case 'readSource':case 'preview':{
  const f=(cmd==='preview'?files:job.sources)[i],mdFile=/\.(?:md|markdown)$/i.test(f.name);
  modal(esc(f.name),'<div class="line">附件内容 · '+f.content.length+' 字符'+(mdFile?btn('sourceRaw','原文','outline tiny'):'')+'</div><article id="previewBody"></article>');
  const body=$('#previewBody'),toggle=$('[data-do=sourceRaw]');
  function display(raw){
   body.className=raw?'verbatim':'mdBody';
   if(raw)body.textContent=f.content;else body.innerHTML=typeset(f.content);
   watchMath();
   if(toggle){toggle.textContent=raw?'排版':'原文';toggle.onclick=()=>display(!raw)}
  }
  display(!mdFile);break
 }
 case 'start':begin();break;
 case 'confirm':close();run(false);break;
 case 'demo':modal('离线演示','<p>用预设组会案例演示'+(directing?'两轮派工、补做与验收':'一轮协作')+'，不使用当前材料，不调用任何模型。</p>',btn('close','取消')+btn('try','演示'+(directing?'指挥执行':writing?'协同写作':'双向研讨'),'primary'));break;
 case 'try':close();run(true);break;
 case 'show':post('show',{id});break;
 case 'folder':case 'root':case 'box':post('folder',{id:cmd==='root'?'':jid,target:cmd,seat:i});break;
 case 'help':guide();break;
 case 'settings':prefs();break;
 case 'check':checks=[];health();$$('.setting small').forEach(t=>t.textContent='检测中…');post('check');break;
 case 'path':case 'login':post(cmd,{seat:i});break;
 case 'save':{
  const minutes=Number($('#timeout').value);
  if(!Number.isInteger(minutes)||minutes<1||minutes>180){say('超时范围为 1 到 180 分钟');return}
  let o={minutes,codex:$('#path0').value.trim(),agy:$('#path1').value.trim(),modeC:$('#mode0').value,modeA:$('#mode1').value,...modelCopy(settings)};
  if([o.modelC,o.modelA].some(t=>!/^[\w.:/-]{0,100}$/.test(t))){say('请使用有效的模型标识');return}
  checks=[];health();post('settings',{settings:o});close();break}
 case 'close':close();break;
 case 'resume':begin(true);break;
 case 'oneCodex':{
  const s=job.steps.find(z=>!done(z));
  modal('仅重试 Codex','<p>只处理「'+esc(s.label)+'」。本次不会向 Antigravity 发消息，也不会自动进入下一步。</p><div class="setting"><b>'+esc(job.captions?.[0]||'Codex 原会话')+'</b><p>'+esc(job.pins[0])+'</p>'+esc(labelModel(0,job.options))+'</div><p>如果原会话已由桌面端加载，将按该会话当前模型与强度接收。与指定值不一致时会停止。已投递的消息将按编号查找，避免重复发送。</p>',btn('close','取消')+btn('doCodex','确认仅重试 Codex','primary'));
  break}
 case 'doCodex':close();post('retryCodex',{id:jid});break;
 case 'continue':close();post('resume',{id:jid});break;
 case 'cancelQueue':post('cancelQueue',{id:jid});break;
 case 'pause':case 'stop':case 'invite':post(cmd,{id:jid,seat:i});break;
 case 'tab':tab=target;render();break;
 case 'prev':case 'next':pick=+$('#stage').value+(cmd==='next'?1:-1);render();break;
 case 'follow':pick=-1;render();break;
 case 'export':case 'exportAll':post('export',{id:jid,target:cmd==='exportAll'?'all':'final'});break;
 case 'copyReport':post('copy',{text:job.command.summary});break;
 case 'copy':post('copy',{text:job.steps[+el.dataset.step].answer[i]});break;
 }
});
window.chrome.webview.addEventListener('message',({data:{kind,data:x}})=>{
 switch(kind){
 case 'view':view=x;applyWidths();break;
 case 'settings':settings=x;if(!modelsReady){tune=modelCopy(x);modelsReady=true}drawModels();break;
 case 'models':catalog=x;modelsLoaded=true;drawModels();if($('#toast').innerText==='正在刷新模型目录…')say('已更新模型目录');break;
 case 'groups':groups=x;drawGroups();break;
 case 'groupChanged':onGroups(x);break;
 case 'workRoot':if(rootKey===x.id&&pins[0]===x.id){knownRoot=x.project;syncWorkRoot()}break;
 case 'projects':receiveProjects(x);break;
 case 'desktopScan':receiveScan(x);break;
 case 'sessions':if(modalType==='pin'&&x.seat===pinSeat&&x.ticket===pickerTicket){
  options=x.listing;loaded=true;
  const typed=$('#pinValue').value.trim().toLowerCase();
  selection=options.find(row=>typed?row.id===typed:row.id===pins[pinSeat]&&(!routes[pinSeat]||row.route===routes[pinSeat]))||null;
  updateProjects();drawOptions()
 }break;
 case 'bridge':bridge=x;bridgeUI();break;
 case 'history':historyList=x.items;miss=x.bad;drawHistory();if(viewer&&!job&&historyList.length)post('show',{id:historyList[0].id});break;
 case 'checks':checks=x;health();break;
 case 'path':if(m.open&&$('#path'+x.seat))$('#path'+x.seat).value=x.path;break;
 case 'reading':reading=x;update();break;
 case 'source':if(files.reduce((a,f)=>a+f.content.length,0)+x.content.length>160000)say('附件合计最多 16 万字符，未添加 '+x.name);else if(!files.some(v=>v.name===x.name&&v.content===x.content))files.push(x);update();break;
 case 'submitted':
 case 'show':
  if(kind==='submitted'&&!x.demo)switchDraft(null,true);
  starting=false;job=x;tab='';pick=-1;
  if(x.status==='running'){
   recordProgress(x);
   const at=x.steps.findIndex(s=>!done(s));
   if(viewer&&at>0&&!x.steps[at].answer.some(Boolean))pick=at-1;
  }
  page();break;
 case 'update':recordProgress(x);drawHistory();if(job?.id===x.id){job=x;render()}break;
 case 'workerError':say(x);break;
 case 'error':starting=false;if(!viewer)update();say(x);break;
 case 'notice':say(x);break;
 }
});
if(viewer){
 $('header .row:last-child').innerHTML='<span class="readerStatus">只读 · 自动刷新</span>';
 $('#home').innerHTML='<div class="empty">选择左侧的任务记录，查看每轮答复。</div>';
 $('#crumb').textContent='任务阅读器';
 drawHistory();
}else page();
post('ready');
