const localOffline = (() => {
    const identityKey = 'inspection-local-identity';
    let db;
    let flushing = false;
    let refreshingPanel = 0;
    let displayed = '';
    const current = () => {
        try {
            const id = JSON.parse(localStorage.getItem(identityKey));
            return id?.account && id.token === localStorage.getItem('inspection_token') && Date.now() < id.until ? id : null;
        } catch { return null; }
    };
    const scope = id => [id.account, id.country];
    const same = id => {const active=current();return active?.token===id.token && active?.country===id.country;};
    function open() {
        if (!db) db = new Promise((resolve, reject) => {
            const req = indexedDB.open('inspection-local-v1', 1);
            req.onupgradeneeded = () => {
                const storage = req.result;
                storage.createObjectStore('workspace');
                storage.createObjectStore('queue', {keyPath:['account','country','requestId']}).createIndex('scope',['account','country']);
            };
            req.onsuccess = () => resolve(req.result);
            req.onerror = () => { db = null; reject(req.error); };
        });
        return db;
    }
    async function store(name, mode, request) {
        const tx = (await open()).transaction(name, mode);
        const result = request(tx.objectStore(name));
        return new Promise((resolve, reject) => {
            tx.oncomplete = () => resolve(result.result);
            tx.onabort = () => reject(tx.error || Error('offline storage aborted'));
        });
    }
    const fetchQueue = id => store('queue','readonly',s => s.index('scope').getAll(scope(id)));
    const put = item => store('queue','readwrite',s => s.put(item));
    const remove = item => store('queue','readwrite',s => s.delete([item.account,item.country,item.requestId]));
    function login(profile, token) {
        localStorage.setItem(identityKey, JSON.stringify({account:profile.account_code, token, country:profile.country_code, until:Date.now()+8*3600*1000}));
    }
    function logout() { localStorage.removeItem(identityKey); void panel(); }
    async function workspace() {
        const id = current();
        try {
            if (!id) throw Error('session_expired');
            const data = await api({action:'workspace',country_code:id.country});
            if (id && same(id) && id.account === data.profile.account_code && id.country === data.profile.country_code) {
                try { await store('workspace','readwrite',s => s.put(data, scope(id))); } catch { /* Online work still works when storage is full. */ }
            }
            if (!id || !same(id) || id.account !== data.profile.account_code || id.country !== data.profile.country_code) throw Error('session_changed');
            return data;
        } catch (error) {
            if (!(error instanceof TypeError) || !id || !same(id)) throw error;
            const data = await store('workspace','readonly',s => s.get(scope(id)));
            if (!data || !same(id)) throw error;
            return data;
        }
    }
    const date = () => new Date(Date.now()+8*3600*1000).toISOString().slice(0,10);
    async function draft(equipment, form, version, shift, day) {
        const id=current();
        if (!id || profile?.account_code!==id.account || profile?.country_code!==id.country) return null;
        try {
            const items=await fetchQueue(id);
            if(!same(id)) return null;
            return items.filter(({state,payload:p})=>state==='pending' && p.is_draft && p.equipment_id===equipment && p.form_id===form && p.form_updated_at===version && p.shift===shift && p.inspection_date===day).sort((a,b)=>a.created-b.created).at(-1)?.payload.answers || null;
        } catch { return null; }
    }
    async function dailyPhoto(recordId, position, keepOffline=false) {
        const id=current();
        if(!id)throw Error('session_expired');
        const key=[...scope(id),'daily-answer-photo',recordId,position];
        try {
            const {photo}=await api({action:'record_answer_photo',country_code:id.country,record_id:recordId,position});
            if(!same(id))throw Error('session_changed');
            if(keepOffline) {
                try {await store('workspace','readwrite',s=>s.put(photo.url,key));} catch { /* The server can still retain the original reference. */ }
            }
            return photo.url;
        } catch(e) {
            if(!keepOffline||!(e instanceof TypeError)||!same(id))throw e;
            const src=await store('workspace','readonly',s=>s.get(key));
            if(!src||!same(id))throw e;
            return src;
        }
    }
    async function scopedRead(body) {
        const id=current();
        if(!id)throw Error('session_expired');
        const key=[...scope(id),body.action,body.department_id||'',body.month||'',body.start||'',body.end||'',body.mode||'',body.id||'',body.form_type||'',...(body.action==='crane_month'?[body.equipment_id,body.kind]:body.action==='environment_get'?[body.settings?'settings':'record',body.inspection_date||'']:body.action==='environment_photo_get'?[body.photo_id,body.record_id||'']:body.action==='environment_bulk_preview'?[...body.departments].sort():body.action==='scrap_quotes_get'?[body.currency]:[])];
        try {
            const result=await api({...body,country_code:id.country});
            if(!same(id))throw Error('session_changed');
            try {await store('workspace','readwrite',s=>s.put(result,key));} catch { /* Cache is optional online. */ }
            return result;
        } catch(e) {
            if(!(e instanceof TypeError)||!same(id))throw e;
            const result=await store('workspace','readonly',s=>s.get(key));
            if(!result||!same(id))throw e;
            return result;
        }
    }
    const targetOf=item=>item.payload.action==='record_approve'?`daily-review/${item.payload.id}`:item.payload.action==='maintenance_save'?`maintenance/${item.payload.id}`:item.scrap?.target?`scrap/${item.scrap.target}`:item.environment?.target?`environment/${item.environment.target}`:item.crane?.target?`crane/${item.crane.target}`:item.cadre?.target?`cadre/${item.cadre.target}`:item.fire?.target?`fire/${item.fire.target}`:null;
    async function add(item,id) {
        const target=targetOf(item);
        if(!target) {await put(item);return true;}
        const tx=(await open()).transaction('queue','readwrite');
        const s=tx.objectStore('queue');
        const request=s.index('scope').getAll(scope(id));
        let accepted=false;
        request.onsuccess=()=>{
            if(!request.result.some(x=>x.state==='pending'&&targetOf(x)===target)) {
                s.add(item);
                accepted=true;
            }
        };
        return new Promise((resolve,reject)=>{tx.oncomplete=()=>resolve(accepted);tx.onabort=()=>reject(tx.error||Error('offline storage aborted'));});
    }
    const scaleKey=(id,dept,month)=>[...scope(id),'scale',dept,month];
    async function scaleRead(dept,month) {
        const id=current();
        if (!id || !data.scale_permissions?.[dept]?.view) throw Error('forbidden');
        const key=scaleKey(id,dept,month);
        let result;
        try {
            result=await api({action:'scale_get',country_code:id.country,department_id:dept,month});
            if(!same(id)) throw Error('session_changed');
            try {await store('workspace','readwrite',s=>s.put(result,key));} catch { /* Cache is optional for online reads. */ }
        } catch(e) {
            if(!(e instanceof TypeError) || !same(id)) throw e;
            result=await store('workspace','readonly',s=>s.get(key));
            if(!result || !same(id)) throw e;
        }
        const waiting=(await fetchQueue(id)).filter(item=>item.state==='pending' && item.payload.action==='scale_save' && item.payload.department_id===dept && item.payload.month===month).sort((a,b)=>b.created-a.created)[0];
        if(!same(id)) throw Error('session_changed');
        return {...result,pendingDocument:waiting?.payload.document};
    }
    async function submit(payload, equipmentLabel, cadre, fire, crane, environment, scrap) {
        const id = current();
        if (!id || profile?.account_code !== id.account || payload.country_code!==id.country) throw Error('session_expired');
        const body=payload.action==='record_save'?{...payload,inspection_date:payload.inspection_date||date()}:payload;
        const item={account:id.account,country:id.country,requestId:payload.client_request_id,created:Date.now(),equipmentLabel,payload:body,cadre,fire,crane,environment,scrap,state:'pending'};
        // A write is only described as queued once IndexedDB has committed it.
        if(!await add(item,id))return {queued:true,alreadyQueued:true};
        const responses=new Map();
        await flush(responses);
        const remaining=await store('queue','readonly',s=>s.get([item.account,item.country,item.requestId]));
        return {queued:!!remaining,conflict:remaining?.state==='conflict',error:remaining?.error,response:responses.get(item.requestId)};
    }
    async function flush(responses) {
        const id=current();
        if (!id || !navigator.onLine || flushing) {await panel(); return false;}
        flushing=true;
        let sent=false;
        let scaleChanged=false;
        let cadreChanged=false;
        let environmentChanged=false;
        let scrapChanged=false;
        try {
            const items=(await fetchQueue(id)).sort((a,b)=>a.created-b.created);
            for (const item of items) {
                if (item.state!=='pending') continue;
                if (!same(id)) break;
                try {
                    const response=await api(item.payload);
                    if(item.payload.action==='scale_save' && response.record){
                        const key=scaleKey(item,item.payload.department_id,item.payload.month);
                        try {await store('workspace','readwrite',s=>s.put({record:response.record,template:null},key));} catch { /* Server receipt remains authoritative. */ }
                    }
                    await remove(item);
                    responses?.set(item.requestId,response);
                    sent=true;
                    scaleChanged ||= item.payload.action==='scale_save';
                    cadreChanged ||= !!item.cadre;
                    environmentChanged ||= !!item.environment;
                    scrapChanged ||= !!item.scrap;
                } catch(e) {
                    if (e instanceof TypeError || e.status===401 || e.status>=500) break;
                    if (!e.status) break;
                    await put({...item,state:'conflict',error:e.message});
                    scaleChanged ||= item.payload.action==='scale_save';
                    cadreChanged ||= !!item.cadre;
                    environmentChanged ||= !!item.environment;
                    scrapChanged ||= !!item.scrap;
                }
            }
        } finally {
            flushing=false;
            await panel();
            if(scaleChanged && same(id)) window.dispatchEvent(new Event('local-scale-queue-changed'));
            if(scrapChanged&&same(id)&&!responses)window.dispatchEvent(new Event('local-scrap-queue-changed'));
            if(environmentChanged&&same(id)&&!responses)window.dispatchEvent(new Event('local-environment-queue-changed'));
            if(cadreChanged && same(id)) window.dispatchEvent(new Event('local-cadre-queue-changed'));
        }
        return sent;
    }
    function element(tag,text) {const el=document.createElement(tag); el.textContent=text; return el;}
    async function panel() {
        const counter=++refreshingPanel;
        const node=document.querySelector('#localQueue');
        if (!node) return;
        const id=current();
        let items=[];
        try { if (id) items=await fetchQueue(id); } catch { /* Offline writes will report storage errors. */ }
        if (counter!==refreshingPanel) return;
        if (id && !same(id)) return;
        const fingerprint=JSON.stringify([id?.account,id?.country,primary,secondary,items.map(({requestId,state,error})=>[requestId,state,error])]);
        if(displayed===fingerprint)return;
        displayed=fingerprint;
        node.setAttribute('aria-label', t('localPending'));
        node.replaceChildren();
        node.hidden=!id || !items.length;
        if (node.hidden) return;
        const pending=items.filter(item=>item.state==='pending').length;
        node.append(element('p', `${t('localPending')}: ${pending} · ${t('localNeedsReview')}: ${items.length-pending}`));
        const retry=element('button',t('localRetry')); retry.type='button'; retry.onclick=sync;
        node.append(retry);
        for (const item of items) {
            const entry=element('details','');
            entry.append(element('summary', `${item.state==='pending'?t('localPending'):t('localNeedsReview')} · ${item.equipmentLabel} · ${item.payload.inspection_date||item.payload.month||item.environment?.date||item.cadre?.date||item.fire?.date||item.payload.year||item.payload.review_date||''}`));
            if (item.error) entry.append(element('p', `${t('localRecordConflict')} (${item.error})`));
            const fields=element('ol','');
            if(item.payload.action==='scale_save'){
                const doc=item.payload.document;
                fields.append(element('li',`${t('scWeight')}: ${doc.weightId||'?'} ? ${doc.minimum}?${doc.maximum}`));
                for(const row of doc.rows){
                    if(!row.number) continue;
                    const readings=Object.entries(row.days).map(([d,entry])=>`${d}: ${entry.value} (${entry.inspector})`);
                    fields.append(element('li',`${row.number} ? ${readings.join('; ')}`));
                }
                for(const [key,label] of [['notes','scRepair'],['supervisor','scSupervisor'],['custodian','scCustodian']]){
                    if(doc[key])fields.append(element('li',`${t(label)}: ${doc[key]}`));
                }
            }
            if(item.fire){
                const record=item.payload.record||item.fire.record;
                fields.append(element('li',record?.responsible_area||''));
                if(record?.implementer_name)fields.append(element('li',record.implementer_name));
                if(record?.situation_report)fields.append(element('li',record.situation_report));
                if(item.payload.manager_disposition)fields.append(element('li',`${item.payload.decision}: ${item.payload.manager_disposition}`));
                if(item.payload.manager_name)fields.append(element('li',`${item.payload.manager_name} / ${item.payload.manager_signature||''}`));
                for(const row of record?.entries||[]){
                    const values=row.item?[row.status]:[row.fire_use,row.electrical_wiring,row.cigarette,row.shutdown_fire,row.combustibles];
                    fields.append(element('li',`${row.item||row.day}: ${values.map(v=>v||'-').join(' / ')} ${row.note||''}`));
                }
            }
            if(item.payload.action==='record_approve')fields.append(element('li',`${item.payload.reviewer_name}: ${item.payload.review_note}`));
            if(item.payload.action==='maintenance_save'){
                const p=item.payload;
                fields.append(element('li',`${t(p.status)}: ${p.performer_name}`));
                for(const row of p.rows)fields.append(element('li',[multilingual(row.item?.name)||row.item_index+1,row.planned_start,row.planned_end,row.completed_date,row.note].join(' / ')));
            }
            if(item.scrap){
                const p=item.payload;if(p.currency)fields.append(element('li',p.currency));
                for(const label of Object.values(p.details||{}))if(label)fields.append(element('li',label));
                for(const row of p.rows||[])fields.append(element('li',[row.group_name,row.barrel_no,row.item,row.gross_weight,row.tare_weight,row.note].join(' / ')));
                for(const q of p.quotes||[])fields.append(element('li',q.item+': '+(q.price??'—')));
            }
            if(item.environment){
                const p=item.payload;
                for(const label of [p.inspector,p.supervisor_name])if(label)fields.append(element('li',label));
                for(const [i,row] of (p.results||[]).entries())fields.append(element('li',`${i+1}: ${row.value||'—'} ${row.note||''}`));
            }
            if(item.crane){
                const p=item.payload;
                for(const label of [p.inspector_name,p.leader_name,p.supervisor_name,...Object.values(p.details||{})])if(label)fields.append(element('li',label));
                for(const row of p.results||[])fields.append(element('li',`${row.id}: ${row.value||'—'} ${Object.entries(row.diameter_measurements||{}).map(([k,v])=>v?`${k}mm: ${v}`:'').filter(Boolean).join(' / ')}`));
            }
            if(item.cadre){
                const p=item.payload;
                const duty=p.duty_name||item.cadre.duty;
                const supervisor=p.supervisor_name||p.reviewer_name;
                if(duty)fields.append(element('li',`${t('cadreDuty')}: ${duty}`));
                if(supervisor)fields.append(element('li',`${t('cadreSupervisor')}: ${supervisor}`));
                for(const row of p.results||item.cadre.results||[])fields.append(element('li',`${row.id}: ${row.value||'-'} ${row.note||''}`));
            }
            for (const answer of item.payload.answers||[]) {
                const field=element('li',`${multilingual(answer.item?.name)}: ${answer.value||'—'} ${answer.note}`);
                if (/^data:image\/(png|jpeg|webp);base64,/.test(answer.photo)) {
                    const img=document.createElement('img'); img.src=answer.photo; img.alt=t('photo'); img.width=120; field.append(img);
                }
                fields.append(field);
            }
            entry.append(fields); node.append(entry);
        }
    }
    async function changeCountry(country) {
        const id=current();
        if (!id || !profile?.allowed_countries?.includes(country) || country===id.country) return;
        localStorage.setItem(identityKey,JSON.stringify({...id,country}));
        window.InspectionManagement?.resetCountry();
        window.resetItemPhotoCountry?.();
        window.resetDailyWorkflow?.();
        for(const name of ['accountEditor','maintenanceEditor','pmEquipmentDialog','pmSchedule','oilItemsEditor','exportPreview','editor','equipmentEditor','assignmentDialog','downloads','dailyImportPreview','pmImportPreview','pmImportErrors'])document.getElementById(name)?.remove();
        view='board'; department=''; group=''; check=null;
        data={departments:[],equipment:[],groups:[],forms:[],records:[]};
        profile={...profile,country_code:country};
        render(); void panel(); await load(); void sync();
    }
    async function craneSave(body,label) {
        const id=current();
        if(!id)throw Error('session_expired');
        const period=body.kind==='monthly'?body.inspection_date.slice(0,7):body.inspection_date;
        const result=await submit({...body,country_code:id.country,client_request_id:crypto.randomUUID()},label,undefined,undefined,{target:[body.equipment_id,body.kind,period].join(':')});
        if(result.conflict)throw Error(result.error||'record_changed');
        if(result.alreadyQueued)throw Error('localAlreadyQueued');
        return result.queued?{queued:true}:result.response;
    }
    async function craneRead(body) {
        const id=current();
        const result=await scopedRead(body);
        if(!id||!same(id))throw Error('session_changed');
        const pending=(await fetchQueue(id)).filter(({state,payload:p})=>state==='pending'&&p.action==='crane_save'&&p.equipment_id===body.equipment_id&&p.kind===body.kind&&p.inspection_date.startsWith(body.month+'-')).map(x=>x.payload);
        if(!same(id))throw Error('session_changed');
        return {...result,pending};
    }
    async function environmentRead(body) {
        const id=current();
        const result=await scopedRead(body);
        if(!id||!same(id))throw Error('session_changed');
        if(!['environment_get','environment_bulk_preview'].includes(body.action)||body.settings)return result;
        const waiting=(await fetchQueue(id)).filter(x=>x.state==='pending'&&x.environment);
        if(!same(id))throw Error('session_changed');
        if(body.action==='environment_bulk_preview')return {...result,rows:result.rows.map(row=>waiting.some(x=>x.environment.target===row.department_id+'/'+row.inspection_date)?{...row,eligible:false,queued:true}:row)};
        const pending=waiting.find(x=>x.environment.target===body.department_id+'/'+body.inspection_date);
        return {...result,pending:pending?.payload};
    }
    async function environmentSave(body,dept,day,label) {
        const id=current();if(!id)throw Error('session_expired');
        const result=await submit({...body,country_code:id.country,client_request_id:crypto.randomUUID()},label,undefined,undefined,undefined,{target:dept+'/'+day,date:day});
        if(result.conflict)throw Error(result.error||'record_changed');
        if(result.alreadyQueued)throw Error('localAlreadyQueued');
        return result.queued?{queued:true}:result.response;
    }
    async function resizeReferenceImage(file) {
  if(!file||file.size>10*1024*1024||!['image/jpeg','image/png','image/webp'].includes(file.type))throw Error('photoInvalid');
  const dataUrl=await new Promise((resolve,reject)=>{const reader=new FileReader();reader.onload=()=>resolve(reader.result);reader.onerror=reject;reader.readAsDataURL(file);});
    const image=new Image();image.src=dataUrl;await image.decode();
    if(!image.naturalWidth||!image.naturalHeight)throw Error('photoInvalid');
    const scale=Math.min(1,1600/Math.max(image.naturalWidth,image.naturalHeight));
    const canvas=document.createElement('canvas');canvas.width=Math.max(1,Math.round(image.naturalWidth*scale));canvas.height=Math.max(1,Math.round(image.naturalHeight*scale));
    const ctx=canvas.getContext('2d');ctx.fillStyle='#fff';ctx.fillRect(0,0,canvas.width,canvas.height);ctx.drawImage(image,0,0,canvas.width,canvas.height);
    let output=canvas.toDataURL('image/jpeg',.82);
    if(output.length>2600000)output=canvas.toDataURL('image/jpeg',.6);
    if(output.length>2600000)throw Error('photoInvalid');return output;
}
    const scrapTarget=body=>[body.department_id?'document':'quote',body.department_id||body.currency,body.month].join('/');
    async function scrapRead(body){
        const id=current();const result=await scopedRead(body);
        if(!id||!same(id))throw Error('session_changed');
        const target=scrapTarget({...body,department_id:result.record?.department_id||body.department_id});
        const pending=(await fetchQueue(id)).find(x=>x.state==='pending'&&x.scrap?.target===target);
        if(!same(id))throw Error('session_changed');return {...result,pending:pending?.payload};
    }
    async function scrapSave(body,label){
        const id=current();if(!id)throw Error('session_expired');
        const result=await submit({...body,country_code:id.country,client_request_id:crypto.randomUUID()},label,undefined,undefined,undefined,undefined,{target:scrapTarget(body)});
        if(result.conflict)throw Error(result.error||'record_changed');if(result.alreadyQueued)throw Error('localAlreadyQueued');
        return result.queued?{queued:true}:result.response;
    }
    async function maintenanceSave(body){
        const id=current();if(!id)throw Error('session_expired');
        const label=data.equipment.find(e=>e.id===body.equipment_id)?.equipment_code||body.equipment_id;
        const result=await submit({...body,country_code:id.country,client_request_id:body.client_request_id||crypto.randomUUID()},label);
        if(!same(id))throw Error('session_changed');
        return {...result,record:result.response?.record};
    }
    async function dailyReview(body,record){
        const id=current();if(!id)throw Error('session_expired');
        const title=dailyRecordEquipment(record)?.equipment_code||record.equipment_id;
        const result=await submit({...body,country_code:id.country,review_date:record.inspection_date,client_request_id:crypto.randomUUID()},title);
        if(!same(id))throw Error('session_changed');
        return result;
    }
    async function sync() {try { if (await flush() && !['fireDaily','environment','environmentManage','environmentBulk','scrap','scrapDetails'].includes(view)) await load(); } catch { toast('error'); }}
    return {login, logout, workspace, submit, sync, panel, date, draft, dailyPhoto, changeCountry, scaleRead, cadreRead:scopedRead, fireRead:scopedRead, craneRead, craneSave, environmentRead, environmentSave, resizeReferenceImage, scrapRead, scrapSave, maintenanceSave, dailyReview};
})();
