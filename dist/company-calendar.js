(()=>{
const words={
 companyCalendar:['公司行事曆','Company calendar','Calendario de empresa','Lịch công ty'],
 calendarHelp:['各國獨立設定。週六、日於隔週一中午 12:00；平日休假於隔天中午 12:00，以當地時間執行，不需登入。僅無任何點檢資料的設備自動標記 X 停用。','Each country has its own calendar. Weekends are processed on Monday at noon; weekday holidays on the next day at noon, local time, without login. Only equipment with no inspection data is marked X.','Cada país tiene su calendario. Fines de semana: lunes a las 12:00; festivos entre semana: día siguiente a las 12:00, hora local y sin iniciar sesión. Solo se marca X si no hay datos de inspección.','Mỗi quốc gia có lịch riêng. Cuối tuần xử lý lúc 12:00 thứ Hai; ngày nghỉ trong tuần lúc 12:00 hôm sau, theo giờ địa phương, không cần đăng nhập. Chỉ đánh dấu X khi chưa có dữ liệu kiểm tra.'],
 calendarHolidayHelp:['請依公司公告新增國定假日與補班日；未登錄的平日視為工作日。補班日優先，不會自動停用。','Add public holidays and makeup workdays according to company notices. Unlisted weekdays are working days. Workday overrides prevent automatic stops.','Añada festivos y jornadas de recuperación según la empresa. Días laborables no registrados se consideran de trabajo. Las excepciones laborales impiden la parada automática.','Thêm ngày lễ và ngày làm bù theo thông báo công ty. Ngày thường chưa đăng ký là ngày làm việc. Ngày làm bù không tự đánh dấu ngừng máy.'],
 calendarEnabled:['啟用休假日自動停用','Enable automatic holiday stops','Activar parada automática en días de descanso','Bật tự động ngừng máy ngày nghỉ'],
 calendarWeekend:['週六、日休假','Saturday and Sunday off','Descanso sábado y domingo','Nghỉ thứ Bảy và Chủ nhật'],
 calendarTimezone:['當地時區','Local time zone','Zona horaria local','Múi giờ địa phương'],
 calendarStart:['開始適用日期','Effective from','Vigente desde','Ngày bắt đầu áp dụng'],
 calendarStartHelp:['不回填開始日期以前的空白資料；天車不適用。暫停功能會保留既有系統註記。','No backfill before the effective date. Cranes are excluded. Pausing retains existing system marks.','No se rellenan fechas anteriores. Se excluyen grúas. Pausar conserva las marcas existentes.','Không bổ sung trước ngày bắt đầu. Loại trừ cầu trục. Tạm dừng vẫn giữ dấu hệ thống đã có.'],
 calendarHoliday:['休假日／國定假日','Holiday / public holiday','Descanso / festivo','Ngày nghỉ / ngày lễ'],
 calendarWorkday:['補班／工作日','Makeup / working day','Jornada de recuperación / laboral','Ngày làm bù / làm việc'],
 calendarDate:['日期','Date','Fecha','Ngày'],
 calendarEnd:['結束日期（可連續新增）','End date (add a range)','Fecha final (añadir intervalo)','Ngày kết thúc (thêm khoảng ngày)'],
 calendarType:['日期類型','Day type','Tipo de día','Loại ngày'],
 calendarName:['休假／補班名稱','Holiday / workday name','Nombre del festivo / jornada','Tên ngày nghỉ / làm bù'],
 calendarAdd:['新增／更新日期','Add / update dates','Añadir / actualizar fechas','Thêm / cập nhật ngày'],
 calendarDelete:['移除','Remove','Eliminar','Xóa'],
 calendarSave:['儲存公司行事曆','Save company calendar','Guardar calendario','Lưu lịch công ty'],
 calendarSaved:['已儲存','Saved','Guardado','Đã lưu'],
 calendarRefreshNeeded:['行事曆已儲存，請重新整理以更新看板。','Calendar saved. Refresh to update the board.','Calendario guardado. Actualice el panel.','Đã lưu lịch. Tải lại để cập nhật bảng.'],
 calendarUnsaved:['有尚未儲存的變更','Unsaved changes','Cambios sin guardar','Có thay đổi chưa lưu'],
 calendarDiscard:['捨棄尚未儲存的行事曆變更？','Discard unsaved calendar changes?','¿Descartar cambios del calendario?','Bỏ thay đổi lịch chưa lưu?'],
 calendarInvalid:['請檢查日期、年份、時區及名稱；開始日期不可早於已啟用的日期。','Check dates, year, time zone and name. The effective date cannot move earlier.','Revise fechas, año, zona y nombre. No se puede adelantar la fecha de inicio.','Kiểm tra ngày, năm, múi giờ và tên. Không thể dời ngày bắt đầu sớm hơn.'],
 calendarConflict:['其他管理員已更新，請重新載入行事曆後再修改。','Another administrator updated this calendar. Reload before editing.','Otro administrador actualizó el calendario. Recárguelo antes de editar.','Quản trị viên khác đã cập nhật. Tải lại lịch trước khi sửa.'],
 calendarReload:['重新載入行事曆','Reload calendar','Recargar calendario','Tải lại lịch'],
 calendarEmpty:['本年度尚未設定休假或補班日期。','No holiday or workday overrides for this year.','No hay excepciones para este año.','Chưa có ngày nghỉ hoặc làm bù cho năm này.'],
 calendarLastRun:['最近排程執行','Last scheduled run','Última ejecución','Lần chạy gần nhất'],
 calendarPending:['等待下一次排程','Waiting for next run','Esperando próxima ejecución','Chờ lần chạy tiếp theo'],
 calendarAutoStop:['X 停用（休假日系統自動補登）','X Stopped (automatic holiday entry)','X Parado (registro automático por descanso)','X Ngừng máy (tự ghi ngày nghỉ)'],
 calendarLegend:['X：依公司行事曆自動補登的休假日停用，並非人工點檢或簽核；任何班別已有資料（含草稿）不補登，後續可補登實際結果。','X: automatic rest-day stop from the company calendar, not a human inspection or approval. Any existing shift record, including drafts, prevents it. Actual results may be entered later.','X: parada automática según el calendario, no inspección ni aprobación humana. Cualquier registro, incluso borrador, la impide. Se pueden registrar resultados reales después.','X: tự ghi ngừng máy ngày nghỉ theo lịch, không phải kiểm tra hay ký duyệt thủ công. Có dữ liệu bất kỳ ca nào, kể cả nháp, thì không tự ghi. Có thể bổ sung kết quả thực tế sau.']
};
for(const[k,v]of Object.entries(words))translations[k]=Object.fromEntries(['zh','en','es','vi'].map((l,i)=>[l,v[i]]));
let state=null,dirty=false,busy=false,epoch=0,selectedYear=new Date().getFullYear();
const countryCode=()=>localTest?profile?.country_code:activeCountry;
const accountCode=()=>localTest?profile?.account_code:profile?.account_id;
const calendarApi=payload=>api(localTest?{...payload,country_code:countryCode()}:payload);
const oldRender=render;render=function(){if(view==='companyCalendar'&&profile?.role!=='admin')view='board';oldRender();if(!localTest&&profile?.role==='admin'&&countryCode()){const b=document.createElement('button');b.className='nav'+(view==='companyCalendar'?' active':'');b.dataset.view='companyCalendar';b.innerHTML=txt('companyCalendar');b.onclick=()=>{view='companyCalendar';if(!dirty)state=null;render();};$('.side').append(b);}};
const oldContent=renderContent;renderContent=function(){if(view!=='companyCalendar')return oldContent();if(profile?.role!=='admin')return;$('.page-title h1').id='calendarHeading';$('.page-title h1').innerHTML=txt('companyCalendar');if(state?.country!==countryCode()||state?.account!==accountCode())state=null;if(!state){$('#content').innerHTML=txt('loading');fetchCalendar();}else draw();};
function canLeaveCalendar(){if(busy)return false;if(dirty&&!confirm(t('calendarDiscard')))return false;dirty=false;state=null;epoch++;return true;}
if(localTest)window.canLeaveCompanyCalendar=()=>view!=='companyCalendar'||canLeaveCalendar();
else {const oldReset=resetCountry;resetCountry=function(){if(canLeaveCalendar())oldReset();};}
window.addEventListener('beforeunload',e=>{if(dirty){e.preventDefault();e.returnValue='';}});
async function fetchCalendar(){const ticket=++epoch,country=countryCode(),account=accountCode();try{const r=await calendarApi({action:'calendar_get',year:selectedYear});if(ticket!==epoch||country!==countryCode()||account!==accountCode())return;state={country,account,...r};dirty=false;if(view==='companyCalendar')draw();}catch(e){if(ticket===epoch&&view==='companyCalendar'){$('#content').innerHTML=`<p role="alert">${txt('error')}</p><button class="btn secondary" id="calendarRetry">${txt('calendarReload')}</button>`;$('#calendarRetry').onclick=fetchCalendar;}}}
function changed(){dirty=true;$('#calendarMessage').textContent=t('calendarUnsaved');}
function draw(){const c=state.calendar;
 $('#content').innerHTML=`<p class="notice">${txt('calendarHelp')}</p><p>${txt('calendarHolidayHelp')}</p><form id="calendarForm" method="post" action="/api" aria-labelledby="calendarHeading"><div class="editor-fields"><label><input id="calEnabled" name="calEnabled" type="checkbox" ${c.enabled?'checked':''}> ${txt('calendarEnabled')}</label><label><input id="calWeekends" name="calWeekends" type="checkbox" ${c.weekends_off?'checked':''}> ${txt('calendarWeekend')}</label><label>${txt('calendarTimezone')}<select id="calTimezone" name="calTimezone" class="select">${[...new Set([c.timezone,'Asia/Taipei','Asia/Ho_Chi_Minh','America/Mexico_City','America/Tijuana','America/Ciudad_Juarez','America/Cancun','America/Hermosillo'])].map(z=>`<option ${z===c.timezone?'selected':''}>${esc(z)}</option>`).join('')}</select></label><label>${txt('calendarStart')}<input class="select" id="calStart" name="calStart" type="date" value="${esc(c.effective_date)}" min="${esc(c.effective_date)}" required></label></div><p class="muted">${txt('calendarStartHelp')}</p><div class="filter-row"><label>${txt('year')} <input class="select" id="calYear" name="calYear" type="number" min="2000" max="2100" value="${selectedYear}" style="width:130px"></label><button type="button" id="calReload" class="btn secondary">${txt('calendarReload')}</button></div><div class="editor-fields"><label>${txt('calendarDate')}<input type="date" id="calFrom" name="calFrom" class="select" min="${selectedYear}-01-01" max="${selectedYear}-12-31"></label><label>${txt('calendarEnd')}<input type="date" id="calTo" name="calTo" class="select" min="${selectedYear}-01-01" max="${selectedYear}-12-31"></label><label>${txt('calendarType')}<select class="select" id="calType" name="calType"><option value="holiday">${txt('calendarHoliday')}</option><option value="workday">${txt('calendarWorkday')}</option></select></label><label>${txt('calendarName')}<input class="select" id="calName" name="calName" maxlength="100"></label></div><p><button type="button" id="calAdd" class="btn secondary">${txt('calendarAdd')}</button></p><div class="table-wrap"><table class="matrix" style="min-width:500px"><thead><tr>${['calendarDate','calendarType','calendarName','actions'].map(k=>`<th>${txt(k)}</th>`).join('')}</tr></thead><tbody>${state.days.map((d,i)=>`<tr><td>${esc(d.calendar_date)}</td><td>${txt(d.day_type==='holiday'?'calendarHoliday':'calendarWorkday')}</td><td>${esc(d.label)}</td><td><button type="button" class="btn secondary" data-calendar-remove="${i}">${txt('calendarDelete')}</button></td></tr>`).join('')||`<tr><td colspan="4">${txt('calendarEmpty')}</td></tr>`}</tbody></table></div><p id="calendarMessage" role="status">${dirty?txt('calendarUnsaved'):''}</p><button class="btn primary" id="calSave" type="submit">${txt('calendarSave')}</button><p class="muted">${txt('calendarLastRun')}：${c.last_run_at?esc(new Intl.DateTimeFormat(primary==='zh'?'zh-TW':primary,{dateStyle:'medium',timeStyle:'short',timeZone:c.timezone}).format(new Date(c.last_run_at)))+' · '+esc(c.timezone):txt('calendarPending')}</p></form><p class="notice">${txt('calendarLegend')}</p>`;
 for(const[id,key,checkbox]of [['calEnabled','enabled',true],['calWeekends','weekends_off',true],['calTimezone','timezone'],['calStart','effective_date']])$('#'+id).onchange=e=>{c[key]=checkbox?e.target.checked:e.target.value;changed();};
 $('#calYear').onchange=e=>{const y=Number(e.target.value);if(!Number.isInteger(y)||y<2000||y>2100){e.target.value=selectedYear;return;}if(dirty&&!confirm(t('calendarDiscard'))){e.target.value=selectedYear;return;}selectedYear=y;fetchCalendar();};
 $('#calReload').onclick=()=>{if(!dirty||confirm(t('calendarDiscard')))fetchCalendar();};
 $$('[data-calendar-remove]').forEach(b=>b.onclick=()=>{state.days.splice(Number(b.dataset.calendarRemove),1);dirty=true;draw();});
 $('#calAdd').onclick=()=>{const from=$('#calFrom').value,to=$('#calTo').value||from,label=$('#calName').value.trim(),type=$('#calType').value;
 if(!from||!to||from>to||!from.startsWith(selectedYear+'-')||!to.startsWith(selectedYear+'-')||!label){$('#calendarMessage').textContent=t('calendarInvalid');return;}
 for(let date=new Date(from+'T00:00:00Z');date<=new Date(to+'T00:00:00Z');date.setUTCDate(date.getUTCDate()+1)){const day=date.toISOString().slice(0,10);state.days=state.days.filter(d=>d.calendar_date!==day);state.days.push({calendar_date:day,day_type:type,label});}
 state.days.sort((a,b)=>a.calendar_date.localeCompare(b.calendar_date));dirty=true;draw();};
 $('#calendarForm').onsubmit=async e=>{e.preventDefault();if(busy)return;busy=true;const form=e.target;for(const el of form.elements)el.disabled=true;try{const r=await calendarApi({action:'calendar_save',year:selectedYear,revision:c.revision,timezone:c.timezone,enabled:c.enabled,weekends_off:c.weekends_off,effective_date:c.effective_date,days:state.days.map(d=>({date:d.calendar_date,type:d.day_type,label:d.label}))});state.calendar=r.calendar;dirty=false;let refreshed=true;try{const fresh=await (localTest?localOffline.workspace():api({action:'workspace'}));data=fresh;}catch{refreshed=false;}if(view==='companyCalendar'){draw();$('#calendarMessage').textContent=t(refreshed?'calendarSaved':'calendarRefreshNeeded');}}catch(e){if(view==='companyCalendar')$('#calendarMessage').textContent=t(e.message==='record_changed'?'calendarConflict':'calendarInvalid');}finally{busy=false;for(const el of form.elements)el.disabled=false;}};
}
if(localTest){
function visualMonthStatus(records){
 const valid=records.filter(r=>!r.is_draft&&r.approval_status!=='rejected');
 if(!valid.length)return {symbol:'—',label:'noRecord',style:''};
 const answers=valid.flatMap(r=>r.answers||[]);
 if(answers.some(a=>a.value==='disable')||valid.some(r=>r.overall_status==='disable'))return {symbol:'╳',label:'disable',style:'visual-disabled'};
 if(answers.some(a=>a.value==='maintenance')||valid.some(r=>['abnormal','maintenance'].includes(r.overall_status)))return {symbol:'△',label:'maintenanceResult',style:'visual-maintenance'};
 if(valid.some(r=>r.overall_status==='normal')||answers.length&&answers.every(a=>a.value==='normal'))return {symbol:'○',label:'normal',style:'normal'};
 return {symbol:'—',label:'noRecord',style:''};
}
Object.assign(translations,{
 visualDay:{zh:'日',en:'Day',es:'Día',vi:'Ngày'},
 visualMonth:{zh:'月份',en:'Month',es:'Mes',vi:'Tháng'},
 dailySymbols:{zh:'每日點檢狀態（依點檢日期）',en:'Daily inspection status (by inspection date)',es:'Estado diario (por fecha de inspección)',vi:'Trạng thái hằng ngày (theo ngày kiểm tra)'},
 dailyPriority:{zh:'橫軸為所選月份日期。同日多筆紀錄以停用 ╳ 優先，其次維修 △，再正常 ○。草稿及退回紀錄不計入；今天以前無有效結果預設顯示 X（停止使用），今天及未來日期顯示 —。預設 X 僅為顯示，補登後依實際結果更新。',en:'Columns show dates in the selected month. Priority: Disabled ╳, Maintenance △, Normal ○. Draft and rejected records are excluded. Without a valid result, past dates display X (stopped); today and future dates display —. Default X is display only and is replaced by actual inspection results.',es:'Las columnas muestran fechas del mes. Prioridad: Detener ╳, Mantenimiento △, Normal ○. Se excluyen borradores y rechazados. Sin resultado válido, fechas pasadas muestran X (detenido); hoy y fechas futuras muestran —. La X predeterminada es solo visual y se sustituye con resultados reales.',vi:'Các cột hiển thị ngày trong tháng. Ưu tiên: Ngừng dùng ╳, Bảo trì △, Bình thường ○. Không tính bản nháp và bị từ chối. Khi chưa có kết quả hợp lệ, ngày trước hôm nay hiển thị X (ngừng dùng); hôm nay và tương lai hiển thị —. X mặc định chỉ để hiển thị, được thay bằng kết quả thực tế.'},
 defaultPastStop:{zh:'X 停止使用（過去日期無有效結果，預設顯示）',en:'X Stopped (past date without a valid result; default display)',es:'X Detenido (fecha pasada sin resultado válido; visualización predeterminada)',vi:'X Ngừng dùng (ngày đã qua chưa có kết quả hợp lệ; hiển thị mặc định)'}
});
function visualToday(now=new Date()) {
 const zone=data.calendar?.timezone||'Asia/Taipei';
 return new Intl.DateTimeFormat('en-CA',{timeZone:zone,year:'numeric',month:'2-digit',day:'2-digit'}).format(now);
}
function visualDailyStatus(records,date,today,autoStop) {
 const result=visualMonthStatus(records);
 if(result.symbol!=='—')return result;
 if(date>=today)return result;
 if(!records.length&&autoStop)return {symbol:'X',label:'calendarAutoStop',style:'visual-disabled calendar-auto'};
 return {symbol:'X',label:'defaultPastStop',style:'visual-disabled visual-default-stop'};
}
let visualSelectedYear=null,visualSelectedMonth=null;
renderVisual=function(){
 // Cranes are managed in HR07-10 and QR18-05; retain their equipment and history elsewhere.
 const equipment=filteredEquipment().filter(e=>!/天車|起重機/.test(e.name_zh+' '+(e.equipment_groups?.name_zh||data.groups?.find(g=>g.id===e.equipment_group_id)?.name_zh||'')));
 const today=visualToday(),currentYear=Number(today.slice(0,4)),year=visualSelectedYear||currentYear,month=visualSelectedMonth||Number(today.slice(5,7));
 const available=[...new Set([currentYear,year,...Array.from({length:12},(_,i)=>currentYear-6+i),...data.records.map(r=>Number((r.inspection_date||r.inspected_at.slice(0,10)).slice(0,4)))])].filter(Number.isFinite).sort((a,b)=>b-a);
 const days=Array.from({length:new Date(Date.UTC(year,month,0)).getUTCDate()},(_,i)=>i+1);
 const dateFor=day=>`${year}-${String(month).padStart(2,'0')}-${String(day).padStart(2,'0')}`;
 const autoStops=new Map((data.autoStops||[]).filter(r=>!r.revoked_at).map(r=>[r.equipment_id+'|'+r.inspection_date,r]));
 const grouped=new Map();for(const r of data.records){const key=r.equipment_id+'|'+(r.inspection_date||r.inspected_at.slice(0,10));if(!grouped.has(key))grouped.set(key,[]);grouped.get(key).push(r);}
 $('#content').innerHTML=filters()+`<div class="filter-row"><label>${txt('year')}<select class="select" data-year="0">${available.map(v=>`<option ${v===year?'selected':''}>${v}</option>`).join('')}</select></label><label>${txt('visualMonth')}<select class="select" id="visualMonth">${Array.from({length:12},(_,i)=>`<option value="${i+1}" ${i+1===month?'selected':''}>${String(i+1).padStart(2,'0')}</option>`).join('')}</select></label></div><p>${txt('dailySymbols')}</p><div class="form-legend visual-legend"><strong>填表說明 Distinction Symbol (Símbolo de distinción):</strong><p>正常 Normal (Normal) : ○<br>維修 Maintenance (Mantenimiento) : △<br>停用 Disable (Detener) : ╳</p>${primary==='vi'||secondary==='vi'?'<p>Bình thường: ○<br>Bảo trì: △<br>Ngừng dùng: ╳</p>':''}</div><p class="muted">${txt('dailyPriority')}</p><p class="muted">${txt('calendarLegend')}</p><h2>${year}-${String(month).padStart(2,'0')}</h2><div class="table-wrap daily-visual-wrap"><table class="matrix daily-visual"><thead><tr><th>${txt('equipmentCode')}</th>${days.map(day=>`<th scope="col" title="${dateFor(day)}">${day}<small class="visual-day-unit">${txt('visualDay')}</small></th>`).join('')}</tr></thead><tbody>${equipment.map(e=>`<tr><th scope="row">${esc(e.equipment_code)}</th>${days.map(day=>{const date=dateFor(day),dayRecords=grouped.get(e.id+'|'+date)||[],autoStop=autoStops.get(e.id+'|'+date),result=visualDailyStatus(dayRecords,date,today,autoStop);return `<td data-inspection-day="${date}"><span class="tag visual-symbol ${result.style}" title="${date} · ${esc(t(result.label))}${result.label==='calendarAutoStop'?' · '+esc(autoStop.holiday_label||t('calendarWeekend')):''}" aria-label="${date} · ${esc(t(result.label))}${result.label==='calendarAutoStop'?' · '+esc(autoStop.holiday_label||t('calendarWeekend')):''}">${result.symbol}</span></td>`;}).join('')}</tr>`).join('')||`<tr><td colspan="${days.length+1}">${txt('noData')}</td></tr>`}</tbody></table></div>`;
 $('[data-year]').onchange=e=>{visualSelectedYear=Number(e.target.value);renderContent();};
 $('#visualMonth').onchange=e=>{visualSelectedMonth=Number(e.target.value);renderContent();};
};
}
render();
})();
