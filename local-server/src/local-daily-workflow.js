`backfill|補設備點檢|Backfill equipment inspection|Registrar inspección atrasada|Bổ sung kiểm tra thiết bị
backfillHelp|選擇過去的點檢日期及班別後填寫。系統另保留實際補登時間，送出後仍須主管簽核。|Choose a past inspection date and shift. The actual entry time is retained; supervisor approval is still required.|Elija una fecha pasada y turno. Se conserva la hora real de registro y se requiere aprobación.|Chọn ngày kiểm tra trước đây và ca. Giữ thời gian nhập thực tế; vẫn cần quản lý duyệt.
inspectionDate|點檢日期|Inspection date|Fecha de inspección|Ngày kiểm tra
recordedAt|實際登錄時間|Actual entry time|Hora real de registro|Thời gian nhập thực tế
backfillReason|補登原因|Reason for late entry|Motivo del registro tardío|Lý do bổ sung
backfillTag|補登|Late entry|Registro tardío|Bổ sung
startBackfill|補填此設備|Backfill this equipment|Registrar este equipo|Bổ sung thiết bị này
pastDateRequired|請選擇今天以前的有效日期|Choose a valid date before today|Elija una fecha válida anterior a hoy|Chọn ngày hợp lệ trước hôm nay
backfillReasonRequired|請填寫補登原因|Enter a reason for late entry|Indique el motivo del registro tardío|Nhập lý do bổ sung
normalEntry|一般點檢|Regular inspection|Inspección normal|Kiểm tra thông thường
entryType|登錄方式|Entry type|Tipo de registro|Loại nhập
usingCurrentForm|補登使用目前指定的點檢表，送出時保留項目與照片版本。|Late entries use the currently assigned form; item and photo versions are retained on submission.|Se usa el formulario asignado actualmente; se conserva la versión de ítems y fotos al enviar.|Bổ sung dùng biểu mẫu đang được chỉ định; giữ phiên bản mục và ảnh khi gửi.`.split('\n').forEach(line=>{const [key,...values]=line.split('|');translations[key]=Object.fromEntries(['zh','en','es','vi'].map((lang,i)=>[lang,values[i]]));});

function recordDay(record){return record.inspection_date||new Date(record.inspected_at).toLocaleDateString('en-CA',{timeZone:'Asia/Taipei'});}
function yesterday(){const d=new Date(localOffline.date()+'T00:00:00Z');d.setUTCDate(d.getUTCDate()-1);return d.toISOString().slice(0,10);}
function renderBackfill(){
    const rights=data.daily_permissions||{};
    if(!Object.values(rights).some(x=>x.backfill)){$('#content').textContent=t('accessNoRights');return;}
    backfillState.day ||= yesterday();
    const s=backfillState;
    const rows=filteredEquipment().filter(e=>rights[e.department_id]?.backfill).map(e=>{
        const record=data.records.find(r=>r.equipment_id===e.id&&recordDay(r)===s.day&&r.shift===s.shift&&!r.is_draft&&r.approval_status!=='rejected');
        const action=record?button('details',`data-record="${esc(record.id)}"`):data.assignments?.some(a=>a.equipment_id===e.id&&a.kind==='daily')?button('startBackfill',`data-backfill="${esc(e.id)}"`,'primary'):txt('assignFirst');
        return `<tr><td>${esc(e.equipment_code)}</td><td>${esc(nameOf(e))}</td><td>${txt(record?'completed':'pending')}</td><td>${action}</td></tr>`;
    });
    $('#content').innerHTML=filters()+`<div class="notice">${txt('backfillHelp')}<br>${txt('usingCurrentForm')}</div><div class="backfill-controls"><label>${txt('inspectionDate')}<input id="backfillDate" class="select" type="date" min="2000-01-01" max="${yesterday()}" value="${esc(s.day)}" required></label><label>${txt('shift')}<select id="backfillShift" class="select">${['day','night'].map(x=>`<option value="${x}" ${s.shift===x?'selected':''}>${txt(x)}</option>`).join('')}</select></label><label>${txt('inspector')}<input id="backfillName" class="select" maxlength="100" autocomplete="name" value="${esc(s.name??localStorage.getItem('inspection_operator_name')??'')}" required></label><label class="backfill-reason">${txt('backfillReason')}<textarea id="backfillNote" maxlength="1000" required>${esc(s.note)}</textarea></label></div>`+table(['equipmentCode','equipmentName','status','actions'],rows.join(''));
    $('#backfillDate').onchange=e=>{s.day=e.target.value;renderContent();};$('#backfillShift').onchange=e=>{s.shift=e.target.value;renderContent();};
    $('#backfillName').oninput=e=>{s.name=e.target.value;};$('#backfillNote').oninput=e=>{s.note=e.target.value;};
    for(const b of $$('[data-backfill]'))b.onclick=()=>{
        const date=$('#backfillDate'), name=$('#backfillName'), reason=$('#backfillNote');
        if(!date.reportValidity()||!name.reportValidity()||!reason.reportValidity())return;
        if(!name.value.trim()){toast('nameRequired');name.focus();return;}
        if(!reason.value.trim()){toast('backfillReasonRequired');reason.focus();return;}
        void startCheck(b.dataset.backfill,{day:date.value,shift:s.shift,name:name.value.trim(),reason:reason.value.trim()});
    };
    bindRecords();
}
const freshBackfill=()=>({day:'',shift:'day',name:null,note:''});
let backfillState=freshBackfill();
window.resetDailyWorkflow=()=>{backfillState=freshBackfill();for(const id of ['dailyReview','bulkReview','check','detail'])document.getElementById(id)?.remove();};

{
    const baseCheck=renderCheck;
    renderCheck=function(){baseCheck();if(!check?.backfill)return;$('#check .dialog-body').insertAdjacentHTML('afterbegin',`<p class="notice">${txt('backfillTag')} · ${esc(check.day)} · ${txt(check.shift)}<br>${txt('backfillReason')}: ${esc(check.reason)}</p>`);};
    const baseDetail=recordDetail;
    recordDetail=function(id){
        baseDetail(id);const r=data.records.find(x=>x.id===id),equipment=dailyRecordEquipment(r),body=$('#detail .dialog-body');if(!r||!body)return;
        body.insertAdjacentHTML('afterbegin',`<p>${equipment?`${txt('equipmentCode')}: ${esc(equipment.equipment_code)} · ${esc(nameOf(equipment))}<br>`:''}${txt('inspectionDate')}: <strong>${esc(recordDay(r))}</strong> · ${txt(r.shift)}<br>${txt('recordedAt')}: ${dateText(r.recorded_at||r.inspected_at)}${r.is_backfill?`<br>${txt('backfillReason')}: ${esc(r.backfill_reason)}`:''}${r.reviewed_at?`<br>${txt('reviewerName')}: ${esc(r.reviewer_name||r.reviewer||'')} · ${dateText(r.reviewed_at)}<br>${txt('reviewNote')}: ${esc(r.review_note||'')}`:''}</p>`);
    };
    const markDates=()=>{for(const b of $$('#content [data-record]')){const r=data.records.find(x=>x.id===b.dataset.record);if(r&&b.closest('tr')?.cells[0])b.closest('tr').cells[0].textContent=recordDay(r)+(r.is_backfill?' · '+t('backfillTag'):'');}};
    const baseHistory=renderHistory;
    renderHistory=function(){baseHistory();markDates();};
    const baseApprovals=renderApprovals;
    renderApprovals=function(){baseApprovals();markDates();for(const b of $$('[data-approve],[data-reject]')){
        const r=data.records.find(x=>x.id===(b.dataset.approve||b.dataset.reject)),e=dailyRecordEquipment(r);
        if(!data.daily_permissions?.[e?.department_id]?.approve){b.remove();continue;}
        b.onclick=()=>openDailyReview(r,!!b.dataset.approve);
    }};
    const oldLogout=logout;
    logout=function(){window.resetDailyWorkflow();oldLogout();};
}
function openDailyReview(record,approve){
    const country=profile.country_code,account=profile.account_code;
    document.getElementById('dailyReview')?.remove();
    const modal=document.createElement('dialog');modal.id='dailyReview';modal.className='daily-review';modal.setAttribute('aria-labelledby','dailyReviewTitle');
    modal.innerHTML=`<form method="post" action="/api"><h2 id="dailyReviewTitle">${txt(approve?'approve':'reject')}</h2><p>${esc(recordDay(record))} · ${esc(dailyRecordEquipment(record)?.equipment_code)} · ${esc(record.inspector_name)}</p><label>${txt('reviewerName')}<input autofocus name="reviewer_name" class="select" id="reviewName" maxlength="100" autocomplete="name" required value="${esc(localStorage.getItem('inspection_reviewer_name')||profile.account_code)}"></label><label>${txt('reviewNote')}<textarea name="review_note" class="select" id="reviewNote" maxlength="2000" required></textarea></label><label class="checkbox-line"><input name="review_confirmed" type="checkbox" id="reviewChecked" required>${txt('reviewChecked')}</label><p id="dailyReviewStatus" role="status"></p><div class="daily-review-actions"><button type="button" class="btn secondary" id="dailyReviewClose">${txt('close')}</button><button type="submit" class="btn primary" id="${approve?'reviewApprove':'reviewReject'}">${txt(approve?'approve':'reject')}</button></div></form>`;
    if(record.answers?.some(a=>a.has_photo)){
        const photos=modal.querySelector('form');
        photos.querySelector('p').insertAdjacentHTML('afterend',`<details><summary>${txt('photo')}</summary>${record.answers.map((answer,position)=>answer.has_photo?`<p>${position+1}. ${dailyPhotoPlaceholder(record.id,position)}</p>`:'').join('')}</details>`);
        photos.querySelector('details').addEventListener('toggle',event=>{if(event.currentTarget.open&&!event.currentTarget.dataset.requested){event.currentTarget.dataset.requested='true';void paintDailyPhotos(modal);}});
    }
    document.body.append(modal);modal.addEventListener('close',()=>modal.remove());modal.showModal();
    let saving=false;
    const cancel=modal.querySelector('#dailyReviewClose'),form=modal.querySelector('form'),status=modal.querySelector('#dailyReviewStatus'),submit=form.querySelector('button[type=submit]');
    cancel.onclick=()=>{if(!saving)modal.close();};modal.oncancel=e=>{if(saving)e.preventDefault();};
    form.onsubmit=async event=>{
        event.preventDefault();if(saving||country!==profile?.country_code||account!==profile?.account_code)return;
        const name=form.elements.reviewer_name.value.trim(),note=form.elements.review_note.value.trim();
        if(!name||!note){status.textContent=t('reviewRequired');(name?form.elements.review_note:form.elements.reviewer_name).focus();return;}
        saving=true;submit.disabled=cancel.disabled=true;
        try{
            const result=await localOffline.dailyReview({action:'record_approve',id:record.id,approve,reviewer_name:name,review_note:note,review_confirmed:true},record);
            if(!modal.isConnected)return;
            if(result.alreadyQueued){status.textContent=t('localAlreadyQueued');return;}
            localStorage.setItem('inspection_reviewer_name',name);modal.close();
            if(!result.queued)await load();
            toast(result.conflict?'localNeedsReview':result.queued?'localPending':'saved');
        }catch(e){if(modal.isConnected)status.textContent=t(e.message==='record_changed'?'recordChanged':'error');}
        finally{saving=false;submit.disabled=cancel.disabled=false;}
    };
}

Object.assign(translations,{
 dailyPhotoLoading:{zh:'正在讀取原照片…',en:'Loading original photo…',es:'Cargando la foto original…',vi:'Đang tải ảnh gốc…'},
 dailyPhotoUnavailable:{zh:'目前無法顯示這張照片。',en:'This photo cannot be displayed right now.',es:'No se puede mostrar esta foto ahora.',vi:'Hiện không thể hiển thị ảnh này.'},
 dailyPhotoRetained:{zh:'目前無法預覽；送出時會保留主機上的原照片。',en:'Preview unavailable. The original photo on the host will be kept on submission.',es:'Vista previa no disponible. Se conservará la foto original al enviar.',vi:'Không thể xem trước. Ảnh gốc trên máy chủ sẽ được giữ khi gửi.'}
});
function dailyPhotoPlaceholder(recordId,position,keepOffline=false){
    return `<span role="status" data-daily-photo="${esc(recordId)}" data-daily-photo-position="${position}" ${keepOffline?'data-daily-photo-retain':''}>${txt('dailyPhotoLoading')}</span>`;
}
async function paintDailyPhotos(modal){
    const targets=[...modal.querySelectorAll('[data-daily-photo]')];
    let next=0;
    async function loadNext(){
        while(next<targets.length&&modal.isConnected){
            const node=targets[next++],keep='dailyPhotoRetain' in node.dataset;
            try {
                const src=await localOffline.dailyPhoto(node.dataset.dailyPhoto,Number(node.dataset.dailyPhotoPosition),keep);
                if(!node.isConnected)continue;
                if(!/^data:image\/(png|jpeg|webp);base64,/.test(src))throw Error('invalid_photo');
                const img=document.createElement('img');
                img.className='record-photo';img.alt=t('photo');img.src=src;
                node.replaceWith(img);
            } catch(e){
                if(node.isConnected)node.textContent=t(keep&&e instanceof TypeError?'dailyPhotoRetained':'dailyPhotoUnavailable');
            }
        }
    }
    await Promise.all(Array.from({length:Math.min(3,targets.length)},loadNext));
}
