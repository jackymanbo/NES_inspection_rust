const countryNames={TW:{zh:'台灣',en:'Taiwan',es:'Taiwán',vi:'Đài Loan'},VM:{zh:'越南',en:'Vietnam',es:'Vietnam',vi:'Việt Nam'},MX:{zh:'墨西哥',en:'Mexico',es:'México',vi:'Mexico'}};
`country|國家|Country|País|Quốc gia
chooseCountry|請先選擇國家|Choose a country first|Seleccione primero un país|Vui lòng chọn quốc gia trước
countryHelp|選擇後進入該國的設備點檢功能。|Continue to equipment inspections for the selected country.|Acceda a las inspecciones del país seleccionado.|Tiếp tục kiểm tra thiết bị của quốc gia đã chọn.
switchCountry|切換國家|Switch country|Cambiar país|Đổi quốc gia
countryEmpty|此國家目前沒有您可使用的設備資料。|No equipment is available to you in this country yet.|Aún no tiene equipos disponibles en este país.|Hiện chưa có thiết bị bạn có thể sử dụng tại quốc gia này.
countrySwitchConfirm|切換國家會關閉尚未儲存的表單，是否繼續？|Switching country closes unsaved forms. Continue?|Cambiar de país cierra los formularios sin guardar. ¿Continuar?|Đổi quốc gia sẽ đóng biểu mẫu chưa lưu. Tiếp tục?`.split('\n').forEach(line=>{const[k,...v]=line.split('|');translations[k]=Object.fromEntries(['zh','en','es','vi'].map((l,n)=>[l,v[n]]));});
translations.countryLoading={zh:'正在讀取國別資料…',en:'Loading country data…',es:'Cargando datos del país…',vi:'Đang tải dữ liệu quốc gia…'};
translations.countryCached={zh:'目前先顯示此裝置最近載入的資料；背景連線確認後會自動更新。',en:'Showing the latest data saved on this device. It will update when the background connection succeeds.',es:'Se muestran los datos más recientes guardados en este dispositivo. Se actualizarán cuando la conexión en segundo plano funcione.',vi:'Đang hiển thị dữ liệu gần nhất đã lưu trên thiết bị này. Dữ liệu sẽ cập nhật khi kết nối nền thành công.'};
translations.countryLoadingSlow={zh:'資料較多，仍在讀取中，請稍候…',en:'This country has a lot of data. Please keep waiting…',es:'Hay muchos datos. Espere un momento…',vi:'Dữ liệu khá nhiều, vui lòng chờ…'};
translations.countryLoadError={zh:'讀取失敗，請重新選擇國別再試一次。',en:'Could not load data. Select the country again to retry.',es:'No se pudieron cargar los datos. Seleccione el país para volver a intentarlo.',vi:'Không thể tải dữ liệu. Hãy chọn lại quốc gia để thử lại.'};
translations.countryRetrying={zh:'連線短暫不穩，正在自動重試…',en:'Connection interrupted. Retrying automatically…',es:'Conexión interrumpida. Reintentando automáticamente…',vi:'Kết nối gián đoạn. Đang tự động thử lại…'};
translations.countryRetryButton={zh:'重新讀取資料',en:'Retry loading data',es:'Reintentar la carga de datos',vi:'Thử tải lại dữ liệu'};
translations.countryRetryHelp={zh:'資料尚未載入完成。請確認網路後按「重新讀取」；目前登入狀態會保留。',en:'The data has not finished loading. Check the connection and retry; your login will be kept.',es:'Los datos no terminaron de cargarse. Revise la conexión y vuelva a intentarlo; conservará la sesión.',vi:'Dữ liệu chưa tải xong. Kiểm tra kết nối rồi thử lại; phiên đăng nhập vẫn được giữ.'};
translations.countryRenderError={zh:'資料已收到，但頁面顯示時發生錯誤。請重新整理頁面；若持續發生，請提供錯誤代碼。',en:'Data arrived, but the page could not display it. Refresh the page; if this continues, share the error code.',es:'Los datos llegaron, pero no se pudieron mostrar. Actualice la página; si continúa, comparta el código de error.',vi:'Đã nhận dữ liệu nhưng trang không hiển thị được. Hãy tải lại trang; nếu vẫn xảy ra, cung cấp mã lỗi.'};
translations.countryErrorCode={zh:'錯誤代碼',en:'Error code',es:'Código de error',vi:'Mã lỗi'};
translations.loginLoading={zh:'登入中…',en:'Signing in…',es:'Iniciando sesión…',vi:'Đang đăng nhập…'};
let activeCountry='',countryGeneration=0,countryBusy=0,countryLoading=false,countryLoadSlow=false,countryLoadRetrying=false,countryLoadError=false,countryLoadDetail='',countryRenderError='',countryRenderStack='',countryLoadTimer=0,countryUsingCache=false,pendingCountryWorkspace=null;
const emptyCountryData=()=>({departments:[],equipment:[],groups:[],forms:[],records:[],assignments:[],maintenanceRecords:[]});
const baseCountryApi=api;
api=async function(payload){
 const isLogin=payload.action==='login',global=isLogin||payload.action==='session';
 if(!global&&!activeCountry)throw Error('country_required');
 const generation=countryGeneration,country=activeCountry;countryBusy++;
 try{const result=await baseCountryApi(global?payload:{...payload,country_code:country});
  if(!global&&(generation!==countryGeneration||country!==activeCountry))throw Error('country_changed');
  if(isLogin){activeCountry='';countryGeneration++;data=emptyCountryData();}
  return result;
 }finally{countryBusy--;}
};
function countryLabel(code){return multilingual(countryNames[code])+' · '+code;}
const countryHeader=header;
header=function(){const html=countryHeader();return profile&&activeCountry?html.replace('<div class="top-actions">',`<div class="top-actions"><button id="switchCountry" class="btn secondary" title="${t('switchCountry')}">${esc(countryLabel(activeCountry))} · ${txt('switchCountry')}</button>`):html;};
const countryRender=render;
render=function(){countryRender();if(!profile||!activeCountry){$('.side').hidden=true;$('.layout').classList.add('country-layout');}if($('#switchCountry'))$('#switchCountry').onclick=resetCountry;};
const countryContent=renderContent;
renderContent=function(){if(profile&&!activeCountry){$('.page-title h1').innerHTML=txt('chooseCountry');$('#refresh')?.remove();$('#content').innerHTML=`<p>${txt('countryHelp')}</p><div class="country-grid">${(['TW','VM','MX'].filter(code=>profile.role==='admin'||(profile.allowed_countries||[]).includes(code))).map(code=>`<button class="country-card" data-country="${code}"><strong>${code}</strong><span>${esc(multilingual(countryNames[code]))}</span></button>`).join('')}</div><p id="countryError" role="alert">${countryLoadError?txt('countryLoadError'):''}</p>`;$$('[data-country]').forEach(b=>b.onclick=()=>selectCountry(b.dataset.country));return;}if(profile&&countryLoading){$('.page-title h1').innerHTML=txt('country');$('#refresh')?.remove();$('#content').innerHTML=`<section class="country-loading" role="status" aria-live="polite"><span class="country-spinner" aria-hidden="true"></span><div><strong>${esc(multilingual(countryNames[activeCountry]))} · ${activeCountry}</strong><p id="countryLoadingText">${txt(countryLoadRetrying?'countryRetrying':countryLoadSlow?'countryLoadingSlow':'countryLoading')}</p></div></section>`;return;}if(profile&&activeCountry&&countryRenderError){$('.page-title h1').innerHTML=txt('country');$('#content').innerHTML=`<div class="notice" role="alert">${txt('countryRenderError')}<p>${txt('countryErrorCode')}: <code>${esc(countryRenderError)}</code></p>${countryRenderStack?`<details><summary>技術診斷資訊</summary><pre class="country-render-stack">${esc(countryRenderStack)}</pre></details>`:''}<button class="btn secondary" id="reloadCountry">${txt('refresh')}</button></div>`;$('#reloadCountry').onclick=()=>location.reload();return;}if(profile&&activeCountry&&countryLoadError){$('.page-title h1').innerHTML=txt('country');$('#content').innerHTML=`<div class="notice" role="alert">${txt('countryRetryHelp')}<p>${txt('countryErrorCode')}: <code>${esc(countryLoadDetail||'READ_ERROR')}</code></p><button class="btn secondary" id="retryCountry">${txt('countryRetryButton')}</button></div>`;$('#retryCountry').onclick=retryCountryLoad;return;}countryContent();if(profile&&activeCountry&&countryUsingCache)$('#content').insertAdjacentHTML('afterbegin',`<div class="notice country-cache-notice">${txt('countryCached')}</div>`);if(profile&&activeCountry&&!data.equipment.length)$('#content').insertAdjacentHTML('afterbegin',`<div class="notice country-empty">${txt('countryEmpty')}</div>`);};
function finishCountryLoading(){countryLoading=false;countryLoadSlow=false;countryLoadRetrying=false;if(countryLoadTimer){clearTimeout(countryLoadTimer);countryLoadTimer=0;}}
function hasCountryEdits(){return !!(editing||check||pendingReferenceUploads||window.InspectionManagement?.hasUnsaved?.()||document.querySelector('.modal'))}
function applyCountryWorkspace(detail,renderNow=true){const code=detail?.country_code,workspace=detail?.workspace;if(!profile||!code||code!==activeCountry||!workspace?.profile)return;if(countryLoading){pendingCountryWorkspace=detail;return}if(hasCountryEdits())return;data=workspace;profile=workspace.profile;countryUsingCache=false;countryLoadError=false;countryLoadDetail='';countryRenderError='';countryRenderStack='';pendingCountryWorkspace=null;if(renderNow)try{render()}catch(e){console.error('Country background refresh rendering failed',e)}}
function applyPendingCountryWorkspace(){const detail=pendingCountryWorkspace;pendingCountryWorkspace=null;if(detail)applyCountryWorkspace(detail,false)}
window.addEventListener('inspection-workspace-cache-used',e=>{if(e.detail?.country_code!==activeCountry)return;countryUsingCache=!!e.detail.stale;if(!countryLoading)renderContent()});
window.addEventListener('inspection-workspace-revalidated',e=>applyCountryWorkspace(e.detail,true));
function clearCountryState(){finishCountryLoading();countryUsingCache=false;pendingCountryWorkspace=null;countryLoadError=false;countryLoadDetail='';countryRenderError='';countryRenderStack='';data=emptyCountryData();department='';group='';query='';status='';view='board';kind='daily';editing=null;check=null;window.InspectionManagement.resetCountry();assignmentMachine='';assigningForm=null;photoCache.clear();$$('.modal').forEach(e=>e.remove());}
function resetCountry(){if(countryBusy||pendingReferenceUploads)return;if((editing||check||window.InspectionManagement.hasUnsaved())&&!confirm(t('countrySwitchConfirm')))return;activeCountry='';countryGeneration++;clearCountryState();render();}
function armCountryLoadTimer(){if(countryLoadTimer)clearTimeout(countryLoadTimer);countryLoadSlow=false;countryLoadTimer=setTimeout(()=>{if(!countryLoading)return;countryLoadSlow=true;const label=$('#countryLoadingText');if(label)label.textContent=t('countryLoadingSlow');},3000);}
function retryCountryLoad(){if(countryBusy||countryLoading||!activeCountry)return;countryLoadError=false;countryLoadDetail='';countryLoading=true;countryLoadRetrying=true;armCountryLoadTimer();countryLoadRetrying=true;render();load();}
async function selectCountry(code){if(!countryNames[code]||countryBusy||countryLoading)return;activeCountry=code;countryGeneration++;clearCountryState();countryLoading=true;armCountryLoadTimer();render();await load();}
load=async function(){
 if(!activeCountry){try{const r=await api({action:'session'});profile=r.profile;data=emptyCountryData();render();}catch(e){if(!['country_changed','session_expired'].includes(e.message))console.error('Country session read failed',e);}return;}
 const requestedCountry=activeCountry;let result=null,lastError=null;
 for(let attempt=0;attempt<2;attempt++){
  try{result=await api({action:'workspace'});lastError=null;break;}
  catch(e){
   if(['country_changed','session_expired'].includes(e.message)){finishCountryLoading();return;}
   lastError=e;
   const transient=e?.name==='AbortError'||e instanceof TypeError||e instanceof SyntaxError||e.status===429||e.status>=500;
   if(attempt===0&&transient){countryLoadSlow=true;countryLoadRetrying=true;const label=$('#countryLoadingText');if(label)label.textContent=t('countryRetrying');await new Promise(resolve=>setTimeout(resolve,900));if(requestedCountry!==activeCountry)return;continue;}
   break;
  }
 }
 if(!result){countryLoadError=true;countryLoadDetail=lastError?.status?`HTTP_${lastError.status}`:lastError instanceof TypeError?'NETWORK':lastError?.name||'READ_ERROR';finishCountryLoading();try{render();}catch(renderError){console.error('Country load error screen failed',renderError);}toast('error');return;}
 data=result;profile=result.profile;finishCountryLoading();applyPendingCountryWorkspace();countryLoadError=false;countryLoadDetail='';countryRenderError='';
 try{render();}catch(e){countryRenderError=[e?.name,e?.message].filter(Boolean).join(': ').slice(0,500)||'RENDER_ERROR';countryRenderStack=String(e?.stack||'').slice(0,1800);console.error('Country data loaded but page rendering failed',e);const content=$('#content');if(content){content.innerHTML=`<div class="notice" role="alert">${txt('countryRenderError')}<p>${txt('countryErrorCode')}: <code>${esc(countryRenderError)}</code></p>${countryRenderStack?`<details><summary>技術診斷資訊</summary><pre class="country-render-stack">${esc(countryRenderStack)}</pre></details>`:''}<button class="btn secondary" id="reloadCountry">${txt('refresh')}</button></div>`;$('#reloadCountry').onclick=()=>location.reload();}}
};
const countryLogout=logout;
logout=function(){activeCountry='';countryGeneration++;clearCountryState();countryLogout();};
// Exports retain country identification even when separated from the website.
const countryCsv=csvDownload;
csvDownload=function(name,columns,rows){return countryCsv(activeCountry+'-'+name,['國別 / Country',...columns],rows.map(r=>[activeCountry,...r]));};
render();if(localStorage.getItem('inspection_token'))load();
