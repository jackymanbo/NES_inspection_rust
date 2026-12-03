/* Administrator approval of existing environmental audits only. */
(()=>{
const labels={
environmentBulk:['QR17-01 環境表批次核准','QR17-01 Batch environmental approval','QR17-01 Aprobación ambiental por lote','QR17-01 Duyệt hàng loạt kiểm tra môi trường'],
ebHelp:['選擇組別與週期，分別輸入各組主管姓名，再讀取清單。只核准已有完整正常／不適用結果的紀錄，不補填查核；須改善、未完整與已核准紀錄會排除。實際操作帳號與主管姓名會分別留存。','Choose departments and periods, enter each supervisor name, then load records. Only complete OK / N/A audits qualify; no results are created. Incomplete, needs-improvement and approved records are excluded. Actor account and supervisor name are stored separately.','Seleccione grupos y períodos, introduzca cada supervisor y cargue registros. Solo auditorías completas conformes / N/A; no se crean resultados. Se excluyen pendientes, incompletos y aprobados. Se guardan cuenta y nombre por separado.','Chọn tổ và chu kỳ, nhập tên quản lý từng tổ rồi tải danh sách. Chỉ duyệt bản ghi đầy đủ đạt / N/A; không tạo kết quả. Loại trừ thiếu, cần cải thiện và đã duyệt. Lưu riêng tài khoản thao tác và tên quản lý.'],
ebAllPeriods:['所有週期（全部歷史）','All periods (all history)','Todos los períodos','Tất cả chu kỳ (toàn bộ lịch sử)'],ebStart:['開始日期','Start date','Fecha inicial','Từ ngày'],ebEnd:['結束日期','End date','Fecha final','Đến ngày'],ebName:['主管姓名（各組分別輸入）','Supervisor name (per department)','Supervisor (por grupo)','Tên quản lý (từng tổ)'],ebAllDept:['全選／取消全部組別','Select / deselect all departments','Todos / ningún grupo','Chọn / bỏ tất cả tổ'],ebLoad:['讀取核准清單','Load approval list','Cargar lista','Tải danh sách duyệt'],ebApprove:['一鍵核准所選紀錄','Approve selected records','Aprobar seleccionados','Duyệt các bản ghi đã chọn'],ebConfirm:['我已查核所選部門、週期與結果，確認使用各組主管姓名核准。','I reviewed the departments, periods and results and confirm approval with each supervisor name.','He revisado grupos, períodos y resultados y confirmo los nombres.','Tôi đã kiểm tra tổ, chu kỳ và kết quả, xác nhận duyệt theo tên quản lý từng tổ.'],ebEligible:['可核准','Eligible','Elegible','Có thể duyệt'],ebExcluded:['已核准／未完整／須改善，排除','Approved / incomplete / needs improvement; excluded','Aprobado / incompleto / requiere mejora; excluido','Đã duyệt / thiếu / cần cải thiện; loại trừ'],ebRequired:['請選組別、有效區間、紀錄，填入所選組別主管姓名並勾選確認。','Select departments, valid dates and records; enter the selected supervisors and confirm.','Seleccione grupos, fechas y registros; introduzca supervisores y confirme.','Chọn tổ, ngày hợp lệ và bản ghi; nhập quản lý các tổ đã chọn và xác nhận.'],ebEmpty:['此範圍沒有已儲存的查核紀錄。','No saved audits in this range.','Sin auditorías guardadas.','Không có bản ghi đã lưu trong khoảng này.'],ebSelected:['全選／取消可核准紀錄','Select / deselect eligible records','Seleccionar / desmarcar elegibles','Chọn / bỏ bản ghi hợp lệ'],ebProgress:['成功／未完成','Approved / incomplete','Aprobados / pendientes','Đã duyệt / chưa hoàn tất'],ebError:['操作未完成，請重新讀取清單後再試；已成功核准的不會重複處理。','Not completed. Reload and retry; approved records are not processed twice.','No completado. Recargue y reintente; no se repiten aprobados.','Chưa hoàn tất. Tải lại rồi thử; không xử lý lại bản ghi đã duyệt.'],ebWeek:['第 {n} 週','Week {n}','Semana {n}','Tuần {n}']};
for(const[k,v]of Object.entries(labels))translations[k]=Object.fromEntries(['zh','en','es','vi'].map((l,i)=>[l,v[i]]));
let context='',rows=[],selected=new Set(),departments=new Set(),names={},all=true,start='',end='',busy=false,loaded=false,seq=0,message='';
const ebCountry=()=>localTest?profile?.country_code:activeCountry;
const ebEpoch=()=>localTest?0:countryGeneration;
const ebToday=()=>localTest?localOffline.date():inspectionDay();
if(localTest)window.canLeaveEnvironmentBulk=()=>!busy;
const page=()=>view==='environmentBulk'&&profile?.role==='admin'&&!!ebCountry(),scope=()=>[ebCountry(),ebEpoch(),profile?.account_id].join(':');
const previousRender=render;render=function(){if(view==='environmentBulk'&&profile?.role!=='admin')view='board';previousRender();if(!localTest&&profile?.role==='admin'&&ebCountry()){const parent=$('.side details[data-section="backoffice"] .nav-section-items');if(!parent)return;const b=document.createElement('button');b.className='nav'+(page()?' active':'');b.dataset.view='environmentBulk';b.innerHTML='▶ '+txt('environmentBulk');b.onclick=()=>{view='environmentBulk';render();};parent.append(b);if(page())parent.parentElement.open=true;}};
const previousContent=renderContent;renderContent=function(){if(!page())return previousContent();draw();};
function week(date){const d=new Date(date+'T00:00:00Z'),first=new Date(Date.UTC(d.getUTCFullYear(),d.getUTCMonth(),1)).getUTCDay();return Math.floor((d.getUTCDate()-1+(first+6)%7)/7)+1;}
function draw(){
 const ds=Array.isArray(data?.departments)?data.departments.filter(d=>d.is_active!==false):[];
 if(context!==scope()){context=scope();rows=[];selected.clear();departments=new Set(ds.map(d=>d.id));names={};all=true;end=ebToday();start=end.slice(0,7)+'-01';loaded=false;message='';seq++;}
 $('.page-title h1').innerHTML=txt('environmentBulk');
 $('#content').innerHTML=`<p class="notice">${txt('ebHelp')}</p><div class="filter-row"><label><input type="checkbox" id="ebAllPeriods" ${all?'checked':''}>${txt('ebAllPeriods')}</label><label>${txt('ebStart')}<input class="select" id="ebStart" type="date" min="2000-01-01" max="${ebToday()}" value="${esc(start)}" ${all?'disabled':''}></label><label>${txt('ebEnd')}<input class="select" id="ebEnd" type="date" max="${ebToday()}" value="${esc(end)}" ${all?'disabled':''}></label></div><label><input type="checkbox" id="ebAllDept" ${departments.size===ds.length?'checked':''}>${txt('ebAllDept')}</label><div class="table-wrap"><table><thead><tr><th>${txt('department')}</th><th>${txt('ebName')}</th></tr></thead><tbody>${ds.map(d=>`<tr><td><label><input type="checkbox" data-eb-dept="${d.id}" ${departments.has(d.id)?'checked':''}>${esc(nameOf(d))}</label></td><td><input class="select" maxlength="100" data-eb-name="${d.id}" aria-label="${esc(nameOf(d)+' '+t('ebName'))}" value="${esc(names[d.id]||'')}"></td></tr>`).join('')}</tbody></table></div><button class="btn secondary" id="ebLoad">${txt('ebLoad')}</button><section class="notice"><p id="ebMessage" role="status">${esc(message)}</p><label><input type="checkbox" id="ebConfirmed">${txt('ebConfirm')}</label><button class="btn primary" id="ebApprove" ${loaded&&selected.size?'':'disabled'}>${txt('ebApprove')}</button></section><label><input type="checkbox" id="ebSelect">${txt('ebSelected')}</label><div class="table-wrap"><table><thead><tr><th></th><th>${txt('department')}</th><th>${txt('ebAllPeriods')}</th><th>${txt('inspectionDate')}</th><th>${txt('envInspector')}</th><th>${txt('ebName')}</th><th>${txt('result')}</th></tr></thead><tbody id="ebResults">${rows.map(r=>`<tr><td><input type="checkbox" data-eb-row="${r.id}" aria-label="${esc(r.inspection_date+' '+nameOf(ds.find(d=>d.id===r.department_id)))}" ${selected.has(r.id)?'checked':''} ${r.eligible?'':'disabled'}></td><td>${esc(nameOf(ds.find(d=>d.id===r.department_id)))}</td><td>${esc(r.inspection_date.slice(0,7))} · ${esc(t('ebWeek').replaceAll('{n}',String(week(r.inspection_date))))}</td><td>${esc(r.inspection_date)}</td><td>${esc(r.inspector)}</td><td>${esc(r.supervisor_name||names[r.department_id]||'—')}</td><td>${txt(r.queued?'localPending':r.error==='record_changed'?'envConflict':r.eligible?'ebEligible':'ebExcluded')}</td></tr>`).join('')}</tbody></table></div>${loaded&&!rows.length?`<p>${txt('ebEmpty')}</p>`:''}`;
 const invalidate=()=>{rows=[];selected.clear();loaded=false;seq++;draw();};
 $('#ebAllPeriods').onchange=e=>{all=e.target.checked;invalidate();};for(const id of ['ebStart','ebEnd'])$('#'+id).oninput=()=>{start=$('#ebStart').value;end=$('#ebEnd').value;rows=[];selected.clear();loaded=false;seq++;$('#ebApprove').disabled=true;$('#ebResults').replaceChildren();};
 $('#ebAllDept').onchange=e=>{departments=e.target.checked?new Set(ds.map(d=>d.id)):new Set();invalidate();};$$('[data-eb-dept]').forEach(e=>e.onchange=()=>{e.checked?departments.add(e.dataset.ebDept):departments.delete(e.dataset.ebDept);invalidate();});
 $$('[data-eb-name]').forEach(e=>e.oninput=()=>{names[e.dataset.ebName]=e.value;});
 $$('[data-eb-row]').forEach(e=>e.onchange=()=>{e.checked?selected.add(e.dataset.ebRow):selected.delete(e.dataset.ebRow);$('#ebApprove').disabled=!selected.size;});$('#ebSelect').onchange=e=>{$$('[data-eb-row]:not(:disabled)').forEach(x=>{x.checked=e.target.checked;x.checked?selected.add(x.dataset.ebRow):selected.delete(x.dataset.ebRow);});$('#ebApprove').disabled=!selected.size;};
 $('#ebLoad').onclick=preview;$('#ebApprove').onclick=approve;if(busy)$('#content').querySelectorAll('input,select,button').forEach(e=>e.disabled=true);
}
async function request(body){if(localTest)return localOffline.environmentRead({...body,action:'environment_bulk_preview'});const r=await fetch('https://dpenlftkwzqwhgpvutwk.supabase.co/functions/v1/environment-bulk-api',{method:'POST',headers:{'Content-Type':'application/json',Authorization:'Bearer '+localStorage.getItem('inspection_token')},body:JSON.stringify({...body,country_code:ebCountry()})});const j=await r.json();if(!r.ok){if(r.status===401&&typeof handleSessionExpired==='function')handleSessionExpired();throw Error(j.error||'HTTP_'+r.status);}return j;}
async function preview(){if(busy)return;start=$('#ebStart').value;end=$('#ebEnd').value;const a=all?'2000-01-01':start,b=all?ebToday():end;if(!departments.size||!a||!b||b<a||b>ebToday()){message=t('ebRequired');draw();return;}const k=scope(),n=++seq;busy=true;message=t('envSaving');draw();try{const r=await request({action:'preview',start:a,end:b,departments:[...departments]});if(k!==scope()||n!==seq||!page())return;rows=r.rows;selected=new Set(rows.filter(r=>r.eligible).map(r=>r.id));loaded=true;message='';}catch{message=t('ebError');loaded=false;}finally{busy=false;if(k===scope()&&page())draw();}}
async function approve(){
 if(busy)return;
 const targets=rows.filter(r=>selected.has(r.id)&&r.eligible);
 if(!targets.length||!$('#ebConfirmed').checked||targets.some(r=>!names[r.department_id]?.trim())){message=t('ebRequired');$('#ebMessage').textContent=message;return;}
 const k=scope();busy=true;let success=0,failed=0,queued=0;draw();
 try{
  for(let offset=0;offset<targets.length;offset+=25){
   if(k!==scope()||!page())break;
   const batch=targets.slice(offset,offset+25);
   const input=row=>({id:row.id,revision:row.revision,supervisor_name:names[row.department_id].trim()});
   let results;
   if(localTest){
    results=[];
    for(const row of batch){
     if(k!==scope()||!page())break;
     try{const result=await localOffline.environmentSave({action:'environment_bulk_approve',...input(row)},row.department_id,row.inspection_date,nameOf(data.departments.find(d=>d.id===row.department_id)));results.push({id:row.id,success:!result.queued,queued:result.queued});}
     catch(e){results.push({id:row.id,success:false,error:e.message});}
    }
   }else results=(await request({action:'approve',rows:batch.map(input)})).results;
   for(const result of results){
    const row=rows.find(x=>x.id===result.id);
    if(result.success||result.queued){if(result.queued)queued++;else success++;selected.delete(result.id);if(row){row.eligible=false;row.queued=result.queued;if(result.success)row.supervisor_name=names[row.department_id].trim();}}
    else{failed++;if(row&&result.error==='record_changed'){row.error=result.error;row.eligible=false;selected.delete(result.id);}}
   }
   message=t('ebProgress')+`: ${success} / ${failed}`+(queued?' · '+t('localPending')+': '+queued:'');
   if(k===scope()&&page())$('#ebMessage').textContent=message;
  }
 }catch{failed=targets.length-success-queued;message=t('ebProgress')+`: ${success} / ${failed} · `+t('ebError');}
 finally{busy=false;if(k===scope()&&page())draw();}
}
document.addEventListener('click',e=>{if(busy&&e.target.closest('.side [data-view],#switchCountry,#loginButton,#refresh')){e.preventDefault();e.stopImmediatePropagation();}},true);
window.addEventListener('beforeunload',e=>{if(busy){e.preventDefault();e.returnValue='';}});
if(!localTest)render();
})();
