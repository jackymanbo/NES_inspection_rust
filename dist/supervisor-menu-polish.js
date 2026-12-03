/* Supervisor menu order, labels, and a visual marker for pages with one-click actions. */
(()=>{
const words={
 approval:['點檢與保養單簽核','Inspection and maintenance approvals','Aprobaciones de inspección y mantenimiento','Duyệt phiếu kiểm tra và bảo dưỡng'],
 cadreManage:['QR18-13 幹部日常管理點檢表','QR18-13 Cadres daily checklist','QR18-13 Lista diaria de inspección de mandos','QR18-13 Kiểm tra hằng ngày của cán bộ'],
 mapping:['QR18-02 設備登錄表（設定）','QR18-02 Equipment Registration Form (Settings)','QR18-02 Registro de equipos (Configuración)','QR18-02 Phiếu đăng ký thiết bị (Thiết lập)'],
 backfill:['QR18-03 每日設備點檢(補登)','QR18-03 Daily equipment inspection (backfill)','QR18-03 Inspección diaria de equipos (registro atrasado)','QR18-03 Kiểm tra thiết bị hằng ngày (bổ sung)'],
 environmentManage:['QR17-01 環境維護權責表及查核表（設定）','QR17-01 Environmental maintenance responsibility and audit form (Settings)','QR17-01 Formulario de responsabilidades y auditoría ambiental (Configuración)','QR17-01 Biểu trách nhiệm và kiểm tra môi trường (Thiết lập)'],
 craneMonthlyManage:['QR18-05 固定式起重機每月定期檢查表（設定）','QR18-05 Fixed crane monthly inspection (Settings)','QR18-05 Inspección mensual de grúa fija (Configuración)','QR18-05 Kiểm tra cầu trục cố định hằng tháng (Thiết lập)'],
 items:['QR18-13 機器日常點檢設定（設定）','QR18-13 Machine daily inspection settings','QR18-13 Configuración de inspección diaria de máquinas','QR18-13 Thiết lập kiểm tra máy hằng ngày'],
 maintenance:['QR18-04 預防保養設備（設定）','QR18-04 Preventive maintenance equipment (Settings)','QR18-04 Equipos de mantenimiento preventivo (Configuración)','QR18-04 Thiết bị bảo dưỡng phòng ngừa (Thiết lập)'],
 assignment:['QR18-03 設備點檢表分配與啟用（設定）','QR18-03 Assign and activate inspection forms (Settings)','QR18-03 Asignar y activar formularios (Configuración)','QR18-03 Phân công và bật biểu mẫu kiểm tra (Thiết lập)'],
 formExport:['QR18-03 點檢報表匯出 (Excel)','QR18-03 Inspection report export (Excel)','QR18-03 Exportación de informes de inspección (Excel)','QR18-03 Xuất báo cáo kiểm tra (Excel)'],
 scrap:['下腳料報廢處分申請','Scrap disposal application','Solicitud de disposición de chatarra','Đơn đề nghị xử lý phế liệu'],
 scrapDetails:['製造部月下腳料明細','Manufacturing monthly scrap details','Detalle mensual de chatarra de fabricación','Chi tiết phế liệu sản xuất hằng tháng'],
 craneDailyBatch:['HR07-10 每日檢點批次完成','HR07-10 Batch daily inspection completion','HR07-10 Finalización de inspección diaria por lote','HR07-10 Hoàn tất kiểm tra hằng ngày theo lô'],
 supervisorFormBatch:['起重機／火源批次點檢與審核','Crane / fire batch inspection and approval','Inspección y aprobación por lote: grúas / fuego','Kiểm tra và duyệt hàng loạt: cầu trục / nguồn lửa'],
 supervisorQuick:['此頁面提供一鍵功能','This page has a one-click action','Esta página incluye una acción con un clic','Trang này có chức năng thao tác một lần']
};
for(const [key,value] of Object.entries(words))translations[key]=Object.fromEntries(['zh','en','es','vi'].map((lang,index)=>[lang,value[index]]));
const order=['approval','cadreManage','mapping','backfill','environmentManage','craneMonthlyManage','items','maintenance','pmBatch','assignment','formExport','scrap','scrapDetails','craneDailyBatch','supervisorFormBatch'];
const oneClick=new Set(['approval','cadreManage','pmBatch','craneDailyBatch','supervisorFormBatch']);
const previousRender=render;
render=function(){
 previousRender();
 const section=$('.side details[data-section="supervisor"] .nav-section-items');
 if(!section)return;
 const buttons=new Map([...section.querySelectorAll(':scope > [data-view]')].map(button=>[button.dataset.view,button]));
 const sorted=order.map(key=>buttons.get(key)).filter(Boolean);
 const extras=[...section.querySelectorAll(':scope > [data-view]')].filter(button=>!order.includes(button.dataset.view));
 section.replaceChildren(...sorted,...extras);
 for(const [key,button] of buttons){
  const obsolete=key==='equipmentAdmin';
  if(obsolete){button.remove();continue;}
  let label=button.querySelector('.menu-text');
  if(!label){const text=button.textContent.replace(/^\s*▶\s*/, '').trim();button.replaceChildren();const symbol=document.createElement('span');symbol.className='menu-symbol';symbol.setAttribute('aria-hidden','true');symbol.textContent='▶';label=document.createElement('span');label.className='menu-text';label.textContent=text;button.append(symbol,label);}
  if(oneClick.has(key)){
   let icon=button.querySelector('.menu-one-click');
   if(!icon){icon=document.createElement('span');icon.className='menu-one-click';icon.setAttribute('aria-hidden','true');const image=document.createElement('img');image.src='/power-check.png?v=58';image.alt='';icon.append(image);label.after(icon);}
   const hint=translations.supervisorQuick?.[primary]||translations.supervisorQuick.zh;button.title=`${label.textContent.trim()} · ${hint}`;
  }
 }
};
render();
})();
