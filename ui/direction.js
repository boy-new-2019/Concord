// A separate set of limits preserves the discussion/writing draft when switching modes.
let directing=false,controlDraft=defaultControl(),rootKey='',knownRoot=null;
function defaultControl(j){
 return {rule:!j||!j.command?'both':!j.rounds?'clock':!j.command.minutes?'rounds':'both',
  turns:j?.rounds||5,minutes:j?.command?.minutes||60};
}
function directionLimits(){
 const {rule,turns,minutes}=controlDraft;
 return {rounds:rule==='clock'?0:Number(turns),minutes:rule==='rounds'?0:Number(minutes)};
}
function capText(r,m){
 return [r?r+' 轮':'',m?m+' 分钟':''].filter(Boolean).join('或 ')+(r&&m?'，先到即停':'');
}
function targetRoot(){
 if(manualSeat(0))return null;
 return (baseTask?.projects?.[0]||projects[0]||(rootKey===pins[0]?knownRoot:null));
}
function syncWorkRoot(){
 const box=$('#writeProject');
 if(!box)return;
 const local=baseTask?.projects?.[0]||projects[0];
 const key=local?JSON.stringify([local.id,local.root,pins[0]]):pins[0];
 if(!directing||rootKey!==key){
  rootKey=directing?key:'';
  knownRoot=null;
  box.checked=false;
  if(directing&&!local&&pins[0])post('workRoot',{id:pins[0]});
 }
 const p=targetRoot();
 box.disabled=!p;
 if(!p)box.checked=false;
 $('#projectPath').textContent=p?p.root:'仅只读。如需改文件，选择 Codex 项目或该项目下的会话。';
 $('#projectPath').title=p?.root||'';
}
function activePlan(){
 if(!directing)return null;
 return {minutes:directionLimits().minutes,workspace:$('#writeProject').checked?targetRoot():null};
}
function setControlForm(){
 $('#stopRule').value=controlDraft.rule;
 $('#turnCap').value=controlDraft.turns;
 $('#minuteCap').value=controlDraft.minutes;
 $('#writeProject').checked=false;
}
function updateControl(){
 $('#home').classList.toggle('directing',directing);
 $('#modeIntro').textContent=directing?'Antigravity 拆解目标并验收，Codex 按反馈逐轮执行。':'Codex 与 Antigravity 独立作答，交换意见，逐轮完善。';
 $('#turnCap').disabled=controlDraft.rule==='clock';
 $('#minuteCap').disabled=controlDraft.rule==='rounds';
 syncWorkRoot();
 if(!directing)return;
 const {rounds:r,minutes:m}=directionLimits();
 $('#calls').textContent=r?'最多 '+(1+r*2)+' 次答复，验收通过即停':'按时间推进，验收通过即停';
 $('#timeHint').textContent=(r&&m?'轮数或时间先到即停。':'')+'1 轮含一次执行和一次验收。排队和暂停不计时。';
}
for(const [id,key] of [['stopRule','rule'],['turnCap','turns'],['minuteCap','minutes']]){
 $('#'+id).addEventListener('input',e=>{controlDraft[key]=e.target.value;updateControl()});
}
const phases=[['Antigravity 派工','拆解目标，列出验收标准'],['Codex 执行','完成任务，交付结果与验证证据'],['Antigravity 核验','逐项验收，未通过则派发下一步'],['结束与归档','验收通过、发生阻塞或达到上限时停止']];
function confirmCommand(resume,n,plan){
 if(!plan)return '';
 const work=plan.workspace;
 return '<div class="notes"><b>Antigravity 指挥与验收 · Codex 执行</b><br>'+capText(n,plan.minutes)+'。验收通过或阻塞会提前停止。'+
 (resume?'延续已用时长。':'')+'已送达桌面端的请求可能在停表后继续运行。</div>'+
 (work?'<div class="notice"><b>允许 Codex 修改文件并运行本地测试</b><br>'+esc(work.root)+'<br>请确认此目录与授权范围。改动不会自动撤销。若目录内有其他写入任务，合议将安排排队。</div>':'<p>只读执行，未授权修改项目。Antigravity 依据回传证据核验。</p>');
}
function durationText(ms){
 let s=Math.floor(Math.max(0,ms)/1000);
 return Math.floor(s/60)+' 分 '+String(s%60).padStart(2,'0')+' 秒';
}
function elapsedText(j){
 const c=j.command;
 let ms=c.elapsedMs+(j.status==='running'&&c.activeSince?Math.max(0,Date.now()-c.activeSince):0);
 if(c.minutes)ms=Math.min(ms,c.minutes*60000);
 return '已用 '+durationText(ms);
}
setInterval(()=>{const e=$('#elapsed');if(e&&job?.command&&job.status==='running')e.textContent=elapsedText(job)},1000);
function commandStatus(j){
 const d=j.command,round=j.steps.at(-1).round;
 return '<div class="commandStatus"><b>'+(round?'第 '+round+' 轮':'初始派工')+'</b><span>上限 '+capText(j.rounds,d.minutes)+'</span><span id="elapsed">'+elapsedText(j)+'</span><span title="'+esc(d.workspace?.root||'')+'">'+(d.workspace?'可修改 · '+esc(d.workspace.name):'只读执行')+'</span></div>';
}
function commandProgress(j,pos,ans){
 const max=j.rounds?1+j.rounds*2:0;
 return '<div class="progress box"><div class="line"><b>'+esc(j.steps[pos].label)+'</b><small>已收 '+ans+' 份答复</small></div>'+
 (max?'<div class="track"><div style="width:'+Math.min(100,100*ans/max)+'%"></div></div>':'')+'</div>';
}
function canIterate(j){
 return !j.demo&&!viewer&&(!j.command||j.pins.every((x,i)=>x||j.routes[i]==='manual'));
}
function stateLabel(j){
 return j.command||j.directed?({approved:'验收通过',disputed:'未通过验收'}[j.status]||labels[j.status]):labels[j.status];
}
