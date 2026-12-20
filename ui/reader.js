// All formatting happens in the WebView. Markdown never supplies HTML, commands,
// network requests, or executable URLs to the host.
const md=window.markdownit({html:false,breaks:false,linkify:false,typographer:false,maxNesting:40});
// Chinese prose often has no spaces around a bold quotation, e.g. 用**“检索”**表示.
// Adjust only those punctuation boundaries. The normal emphasis pass still pairs
// the delimiters, leaving code spans, escaped markers and math tokens alone.
md.inline.ruler.before('emphasis','duet_cjk_bold',(st,silent)=>{
 const p=st.pos;
 if(silent||st.src.slice(p,p+2)!=='**'||st.src[p+2]==='*'||st.src[p-1]==='*')return false;
 const prev=st.src[p-1]||'',next=st.src[p+2]||'';
 const open=/\p{Script=Han}/u.test(prev)&&/[“‘「『《【（(]/u.test(next);
 const close=/[”’」』》】）)]/u.test(prev)&&/\p{Script=Han}/u.test(next);
 if(!open&&!close)return false;
 const delim=st.scanDelims(p,true);
 for(let i=0;i<2;i++){
  st.push('text','',0).content='*';
  st.delimiters.push({marker:42,length:2,token:st.tokens.length-1,end:-1,open:open||delim.can_open,close:close||delim.can_close});
 }
 st.pos+=2;return true
});
md.renderer.rules.image=(tokens,n)=>'<span class="mdImage">[图片 · '+esc(tokens[n].content||'未加载')+']</span>';
md.renderer.rules.link_open=(tokens,n)=>{
 const url=tokens[n].attrGet('href')||'';
 return /^https?:\/\//i.test(url)?'<span class="mdLink" tabindex="0" role="button" title="复制链接 · '+esc(url)+'" data-url="'+esc(url)+'">':'<span>';
};
md.renderer.rules.link_close=()=>'</span>';
md.renderer.rules.table_open=()=>'<div class="tableWrap" tabindex="0"><table>';
md.renderer.rules.table_close=()=>'</table></div>';
const fence=md.renderer.rules.fence;
md.renderer.rules.fence=(tokens,n,...args)=>{
 const lang=tokens[n].info.trim().split(/\s/)[0].slice(0,36);
 return '<div class="codeBox"><div class="codeTop">'+esc(lang||'代码')+btn('copyCode','复制代码','tiny')+'</div>'+fence(tokens,n,...args)+'</div>';
};
function texFormula(tex,display,raw){
 try{
  if(tex.length>14000)throw Error('long formula');
  const result=katex.renderToString(tex,{displayMode:display,throwOnError:true,trust:false,
   strict:'ignore',maxSize:30,maxExpand:800,output:'htmlAndMathml'});
  return '<span class="'+(display?'mathBlock':'mathInline')+'" title="'+esc(tex)+'">'+result+'</span>';
 }catch{return '<code class="texFallback" title="公式未能排版，保留原文">'+esc(raw)+'</code>'}
}
// Parse math as markdown tokens so escape processing, emphasis and code
// fences cannot consume TeX commands or subscripts.
md.inline.ruler.before('escape','duet_math',(st,silent)=>{
 const p=st.pos,src=st.src;
 if(src[p]!=='$'&&src[p]!=='\\')return false;
 const lead=src.slice(p,p+2);
 const end=lead==='\\('? '\\)' :lead==='\\['?'\\]':lead==='$$'?'$$':src[p]==='$'?'$':null;
 if(!end)return false;
 const start=p+end.length;
 if(end==='$'&&/\s/.test(src[start]||' '))return false;
 let k=start;
 while((k=src.indexOf(end,k))>=0&&k<st.posMax){
  let b=k;while(b>start&&src[b-1]==='\\')b--;
  if((k-b)%2){k+=end.length;continue}
  if(k===start||k+end.length>st.posMax)return false;
  if(end==='$'&&(/\s/.test(src[k-1])||/[0-9]/.test(src[k+1]||'')))return false;
  if(!silent){
   const token=st.push('duet_math','math',0);
   token.content=src.slice(start,k).trim();
   token.markup=src.slice(p,k+end.length);
   token.meta={display:end==='$$'||end==='\\]'};
  }
  st.pos=k+end.length;return true
 }
 return false
});
md.renderer.rules.duet_math=(tokens,n)=>texFormula(tokens[n].content,tokens[n].meta.display,tokens[n].markup);
md.block.ruler.before('fence','duet_equation',(st,line,limit,silent)=>{
 const start=st.bMarks[line]+st.tShift[line],lead=st.src.slice(start,start+2);
 if(lead!=='$$'&&lead!=='\\[')return false;
 const close=lead==='$$'?'$$':'\\]';
 for(let j=line;j<limit;j++){
  let content=st.src.slice(j===line?start+2:st.bMarks[j]+st.tShift[j],st.eMarks[j]).trimEnd();
  const k=content.indexOf(close);
  if(k<0)continue;
  if(k+2!==content.length)return false;
  if(silent)return true;
  const raw=st.getLines(line,j+1,st.blkIndent,false).trim();
  const t=st.push('duet_equation','math',0);
  t.map=[line,j+1];t.content=raw.slice(2,-2).trim();t.markup=raw;st.line=j+1;
  return true
 }
 return false
},{alt:['paragraph','reference','blockquote','list']});
md.renderer.rules.duet_equation=(tokens,n)=>texFormula(tokens[n].content,true,tokens[n].markup);
function typeset(t){
 try{return md.render(t)}catch{return '<div class="verbatim">'+esc(t)+'</div>'}
}

let view={sidebar:228,split:50,pageWidth:100,font:16,collapsed:false},rawView=false,focused=false,expanded='',openDetails=false;
const readingPositions=new Map(),readerNodes=new Map(),pendingArticles=[];
const articleKey=(step,i)=>job.id+'-'+job.steps.indexOf(step)+'-'+i;
const sizeClamp=(v,lo,hi)=>Math.max(lo,Math.min(v,hi));
function rememberRead(){
 $$('#task .docScroll[data-doc]').forEach(node=>{
  if(node.clientHeight)readingPositions.set(node.dataset.doc,node.scrollTop);
 });
}
function showText(value,key){
 const id=(key||job.id+'-brief')+(rawView?'-raw':'-md');
 pendingArticles.push({id,text:value});
 return '<div class="docScroll" data-doc="'+esc(id)+'" tabindex="0"></div>';
}
function fillArticles(){
 for(const ref of pendingArticles.splice(0)){
  const key=ref.id,node=$('#task [data-doc="'+CSS.escape(ref.id)+'"]');
  if(!node)continue;
  let old=readerNodes.get(key);
  if(!old||old.text!==ref.text){
   const body=document.createElement('article');
   body.className=rawView?'verbatim':'mdBody';
   if(rawView)body.textContent=ref.text;else body.innerHTML=typeset(ref.text);
   old={body,text:ref.text};
  }
  readerNodes.delete(key);readerNodes.set(key,old);
  while(readerNodes.size>6)readerNodes.delete(readerNodes.keys().next().value);
  node.append(old.body);
  const jump=node.closest('.result')?.querySelector('.toc');
  if(jump&&!rawView){
   const titles=[...old.body.querySelectorAll('h1,h2,h3,h4,h5,h6')];
   if(titles.length>1){
    jump.hidden=false;
    const sel=jump.querySelector('select');
    const level=Math.min(...titles.map(el=>+el.tagName[1]));
    titles.forEach((h,k)=>{
     const text=h.cloneNode(true);
     text.querySelectorAll('.katex-mathml').forEach(n=>n.remove());
     sel.add(new Option('\u2002'.repeat(Math.max(0,+h.tagName[1]-level)*2)+text.textContent.trim().slice(0,88),String(k)));
    });
    sel.onchange=()=>{const h=titles[+sel.value];if(h)node.scrollTop+=h.getBoundingClientRect().top-node.getBoundingClientRect().top-16;sel.selectedIndex=0};
   }
  }
  node.scrollTop=readingPositions.get(ref.id)||0;
 }
}
function docTools(s,i,final=false){
 const key=articleKey(s,i),opened=expanded===key;
 return '<div class="row docActions"><label hidden class="toc" title="跳转到标题">'+icon('list')+'目录<select aria-label="按标题跳转"><option disabled selected>选择章节</option></select></label>'+
 btn('copy',icon('copy')+(final?'复制正文':'复制'),'tiny','title="复制原始 Markdown" data-i="'+i+'" data-step="'+job.steps.indexOf(s)+'"')+
 btn('expandDoc',icon(opened?'restore':'expand'),'tiny icon','data-docid="'+esc(key)+'" title="'+(opened?'返回对照':'展开阅读')+'" aria-label="'+(opened?'返回对照':'展开阅读')+'"')+'</div>';
}
function readerBar(){
 return '<div class="readTools"><div class="scale">'+btn('fontDown','A−','tiny','title="缩小字号" aria-label="缩小字号"')+btn('fontReset',view.font,'tiny','id="readSize" title="恢复 16 像素"')+btn('fontUp','A+','tiny','title="放大字号" aria-label="放大字号"')+'</div>'+
 btn('rawView',icon('source')+(rawView?'排版':'原文'),'tiny','title="'+(rawView?'显示 Markdown 排版':'查看 Markdown 原文')+'"')+
 btn('focusRead',icon(focused?'restore':'expand')+(focused?'退出专注':'专注阅读'),'tiny accent','title="切换专注阅读，Esc 可退出"')+'</div>';
}
function sideBySide(s){
 const key=articleKey(s,0);
 return '<div class="two compare" data-pair="'+esc(key)+'">'+taskBody(s,0)+
 '<div class="grip splitGrip" role="separator" aria-label="调整左右答复宽度" aria-orientation="vertical" title="拖动分配宽度，双击平分" tabindex="0"><span></span></div>'+taskBody(s,1)+'</div>';
}


function pageSpace(){
 const css=getComputedStyle(main);
 return main.clientWidth-parseFloat(css.paddingLeft)-parseFloat(css.paddingRight);
}
function applyWidths(){
 const shell=$('#shell');
 const maxSide=Math.max(165,Math.min(innerWidth-680,420));
 const side=sizeClamp(view.sidebar,165,maxSide);
 shell.style.setProperty('--side',side+'px');
 shell.style.setProperty('--readingSize',view.font+'px');
 shell.classList.toggle('noSide',view.collapsed);
 shell.classList.toggle('focusRead',focused&&!!job);
 const grip=$('#sideGrip');
 grip.setAttribute('aria-valuenow',side);grip.setAttribute('aria-valuemin',165);grip.setAttribute('aria-valuemax',maxSide);
 const edge=$('#pageGrip');
 if(edge){
  const w=pageSpace(),minimum=Math.min(w,650),size=sizeClamp(w*view.pageWidth/100,minimum,w);
  $('#task').style.width=size+'px';
  edge.hidden=w<=650;
  edge.setAttribute('aria-valuemin',Math.ceil(minimum*100/w));edge.setAttribute('aria-valuemax',100);
  edge.setAttribute('aria-valuenow',Math.round(size*100/w));
 }
 for(const bar of $$('.splitGrip')){
  const pair=bar.parentElement,w=pair.clientWidth-18;
  if(w<=0)continue;
  const min=Math.min(.5,Math.max(.15,310/w));
  const ratio=sizeClamp(view.split/100,min,1-min);
  pair.style.setProperty('--first',Math.round(w*ratio)+'px');
  bar.setAttribute('aria-valuemin',Math.round(min*100));bar.setAttribute('aria-valuemax',Math.round((1-min)*100));
  bar.setAttribute('aria-valuenow',Math.round(ratio*100));
 }
 if($('#readSize'))$('#readSize').textContent=view.font;
}
let saveTimer;
function saveReading(){clearTimeout(saveTimer);saveTimer=setTimeout(()=>post('saveView',{view}),160)}
function fitText(change){
 const saved=$$('.docScroll').filter(n=>n.clientHeight).map(n=>{
  const start=n.getBoundingClientRect().top;
  const block=[...(n.firstElementChild?.children||[])].find(b=>b.getBoundingClientRect().bottom>=start);
  return {n,block,y:block?block.getBoundingClientRect().top-start:0};
 });
 change();applyWidths();
 for(const {n,block,y} of saved)if(block&&n.clientHeight)n.scrollTop+=block.getBoundingClientRect().top-n.getBoundingClientRect().top-y;
}
function syncPanels(){
 const active=expanded&&$$('#task .result[data-key]').find(x=>x.dataset.key===expanded);
 if(!active)expanded='';
 $('#task').classList.toggle('hasExpanded',!!active);
 for(const card of $$('#task .result[data-key]')){
  const open=card===active;
  card.classList.toggle('expanded',open);
  const button=card.querySelector('[data-do="expandDoc"]');
  if(button){button.innerHTML=icon(open?'restore':'expand');button.title=open?'返回对照':'展开阅读';button.setAttribute('aria-label',button.title)}
 }
 applyWidths()
}
function focusToggle(){
 fitText(()=>{focused=!focused;syncPanels()});
 const el=$('[data-do="focusRead"]');
 if(el)el.innerHTML=icon(focused?'restore':'expand')+(focused?'退出专注':'专注阅读');
}
function expandToggle(id){
 rememberRead();
 fitText(()=>{expanded=expanded===id?'':id;syncPanels()});
 if(!expanded)for(const n of $$('.docScroll'))if(n.closest('.result').dataset.key!==id)n.scrollTop=readingPositions.get(n.dataset.doc)||0;
}
function resizeBar(bar,amount,reset=false){
 const side=bar.id==='sideGrip';
 if(side)view.sidebar=reset?228:Math.round(sizeClamp(amount,165,Math.max(165,Math.min(innerWidth-680,420))));
 else if(bar.id==='pageGrip'){
  const w=pageSpace();
  view.pageWidth=reset?100:Math.round(sizeClamp(amount,Math.min(1,650/w),1)*1000)/10;
 }else{
  const min=Math.min(.50,Math.max(.15,310/(bar.parentElement.clientWidth-18)));
  view.split=reset?50:Math.round(sizeClamp(amount,min,1-min)*1000)/10;
 }
 applyWidths();
}
let drag=null;
document.addEventListener('pointerdown',e=>{
 const el=e.target.closest('.grip');
 if(!el||e.button!==0)return;
 e.preventDefault();
 el.setPointerCapture(e.pointerId);
 drag={el,id:e.pointerId,dx:e.clientX-el.getBoundingClientRect().left};
 document.body.classList.add('resizing');
});
document.addEventListener('pointermove',e=>{
 if(!drag||e.pointerId!==drag.id)return;
 const {el,dx}=drag;
 const x=e.clientX-dx;
 if(el.id==='sideGrip')resizeBar(el,x+el.offsetWidth/2);
 else if(el.id==='pageGrip'){
  const r=el.parentElement.getBoundingClientRect();
  resizeBar(el,2*(x-r.left-r.width/2)/pageSpace());
 }
 else resizeBar(el,(x-el.parentElement.getBoundingClientRect().left)/(el.parentElement.clientWidth-18));
});
function endDrag(e){
 if(!drag||e.pointerId!==drag.id)return;
 drag=null;document.body.classList.remove('resizing');saveReading();
}
for(const type of ['pointerup','pointercancel','lostpointercapture'])document.addEventListener(type,endDrag);
document.addEventListener('dblclick',e=>{
 const bar=e.target.closest('.grip');if(!bar)return;
 resizeBar(bar,0,true);saveReading();
});
document.addEventListener('keydown',e=>{
 if(m.open)return;
 const bar=e.target.closest('.grip');
 if(bar&&['ArrowLeft','ArrowRight','Home','End','Enter'].includes(e.key)){
  e.preventDefault();
  const dir=e.key==='ArrowLeft'?-1:1,side=bar.id==='sideGrip';
  const base=+bar.getAttribute('aria-valuenow'),amount=side?base+dir*16:(base+dir*3)/100;
  resizeBar(bar,e.key==='Home'?0:e.key==='End'?1000:amount,e.key==='Enter');saveReading();return
 }
 if(e.key==='Escape'&&expanded)expandToggle(expanded);
 else if(e.key==='Escape'&&focused)focusToggle();
 else if(e.key==='Enter'&&e.target.matches('.mdLink'))e.target.click();
});
document.addEventListener('click',e=>{
 const el=e.target.closest('.mdLink');if(el)post('copy',{text:el.dataset.url})
});
window.addEventListener('resize',applyWidths);
const watchWidth=new ResizeObserver(()=>applyWidths());
watchWidth.observe($('#right'));
watchWidth.observe(main);
// Short TeX subscripts can overhang their text box by a few pixels. Only a
// formula that actually runs past its available line needs a scrollbar.
const mathSizes=new ResizeObserver(entries=>{
 const widths=entries.filter(e=>e.contentRect.width).map(({target:n})=>
  [n,n.scrollWidth>n.clientWidth+3&&n.clientWidth>=n.parentElement.clientWidth*.8]);
 for(const [n,wide] of widths)n.classList.toggle('scrollMath',wide);
});
function watchMath(){
 mathSizes.disconnect();
 for(const n of $$('.mdBody .mathInline'))mathSizes.observe(n);
}
function renderDocs(content){
 rememberRead();
 $('#task').innerHTML=content+'<div class="grip" id="pageGrip" role="separator" aria-label="调整阅读区总宽度" aria-orientation="vertical" title="拖动调整阅读区总宽度，双击铺满" tabindex="0"></div>';
 syncPanels();
 fillArticles();
 watchMath();
 const d=$('#sessionMore');
 if(d)d.ontoggle=()=>{openDetails=d.open};
}
