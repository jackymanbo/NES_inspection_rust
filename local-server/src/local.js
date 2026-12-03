translations.localAlreadyQueued={zh:'這一天已有待補傳內容，請先完成補傳。',en:'This day already has a queued change. Sync it before editing again.',es:'El día tiene cambios en cola. Sincronice antes de editar.',vi:'Ngày này có thay đổi đang chờ gửi.'};
Object.assign(translations,{
 batchDone:{zh:'完成',en:'Completed',es:'Completado',vi:'Hoàn tất'},
 batchSkipped:{zh:'略過',en:'Skipped',es:'Omitido',vi:'Đã bỏ qua'},
 batchPending:{zh:'未完成',en:'Remaining',es:'Pendiente',vi:'Còn lại'},
 batchReady:{zh:'可填報',en:'Eligible',es:'Disponibles',vi:'Có thể nhập'},
 batchRangeHelp:{zh:'請選擇有效的日期區間，最多 31 天，不得包含未來日期。',en:'Choose a valid range of up to 31 days with no future dates.',es:'Elija un intervalo válido de hasta 31 días sin fechas futuras.',vi:'Chọn khoảng hợp lệ tối đa 31 ngày, không gồm ngày tương lai.'},
 batchPreview:{zh:'讀取清單',en:'Load list',es:'Cargar lista',vi:'Tải danh sách'},
 batchRangeStart:{zh:'開始日期',en:'Start date',es:'Fecha inicial',vi:'Ngày bắt đầu'},
 batchRangeEnd:{zh:'結束日期',en:'End date',es:'Fecha final',vi:'Ngày kết thúc'},
 batchSelectAll:{zh:'選取全部',en:'Select all',es:'Seleccionar todo',vi:'Chọn tất cả'},
 reviewNote:{zh:'審核備註',en:'Review note',es:'Nota de revisión',vi:'Ghi chú duyệt'},
 reviewerName:{zh:'審核人姓名',en:'Reviewer name',es:'Nombre del revisor',vi:'Tên người duyệt'},
 accessDenied:{zh:'沒有操作權限',en:'Access denied',es:'Acceso denegado',vi:'Không có quyền'},
 accessNoRights:{zh:'無法存取此表單',en:'You do not have access to this form',es:'No tienes acceso a este formulario',vi:'Bạn không có quyền truy cập biểu mẫu'},
 envPrint:{zh:'列印',en:'Print',es:'Imprimir',vi:'In'},
 envReload:{zh:'重新讀取',en:'Reload',es:'Volver a cargar',vi:'Tải lại'},
 inspectionDate:{zh:'點檢日期',en:'Inspection date',es:'Fecha de inspección',vi:'Ngày kiểm tra'},
 networkProblem:{zh:'無法讀取資料',en:'Could not load data',es:'No se pudieron cargar los datos',vi:'Không thể tải dữ liệu'}
});
translations.assignFirst={zh:'請先指派點檢表單',en:'Assign an inspection form first',es:'Asigne primero un formulario',vi:'Hãy chỉ định biểu mẫu kiểm tra trước'};
translations.localCountry={zh:'國別',en:'Country',es:'País',vi:'Quốc gia'};
translations.loginLoading={zh:'登入中…',en:'Signing in…',es:'Iniciando sesión…',vi:'Đang đăng nhập…'};
translations.localRecordConflict={zh:'主機已有送審或簽核紀錄，未覆寫。你的填寫內容仍在表單內。',en:'This inspection already has a submission. Your changes remain in the form.',es:'Ya existe un registro enviado. Tus cambios siguen en el formulario.',vi:'Đã có phiếu được gửi. Nội dung đã nhập vẫn còn trong biểu mẫu.'};
render();
if(localStorage.getItem('inspection_token'))load();
translations.localPending={zh:'待補傳：僅存此裝置',en:'Queued on this device',es:'En cola en este dispositivo',vi:'Đang chờ gửi trên thiết bị này'};
translations.localNeedsReview={zh:'需要人工確認',en:'Needs review',es:'Requiere revisión',vi:'Cần xem lại'};
translations.localRetry={zh:'立即補傳',en:'Sync now',es:'Sincronizar ahora',vi:'Đồng bộ ngay'};
translations.localRecordConflict={zh:'這筆資料未送達，請核對下方保留內容。',en:'This entry was not sent. Review the saved content below.',es:'No se envió este registro. Revisa el contenido guardado.',vi:'Chưa gửi bản ghi này. Vui lòng xem lại nội dung đã lưu.'};
if ('serviceWorker' in navigator) navigator.serviceWorker.register('/local-worker.js').catch(()=>{});
const syncLocal = () => { void localOffline.sync(); window.resumeLocalNormalBatch?.(); };
window.addEventListener('online',syncLocal);
window.addEventListener('focus',syncLocal);
window.addEventListener('storage',event=>{if(['inspection_token','inspection-local-identity'].includes(event.key) && event.oldValue!==event.newValue) location.reload();});
setInterval(syncLocal,15000);
void localOffline.panel();
