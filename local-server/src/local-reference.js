`referencePhoto|項目參考照片|Item reference photo|Foto de referencia del ítem|Ảnh tham khảo của mục
uploadReference|上傳／更換照片|Upload / replace photo|Subir / reemplazar foto|Tải lên / thay ảnh
removeReference|移除參考照片|Remove reference photo|Quitar foto de referencia|Gỡ ảnh tham khảo
noReference|尚未設定參考照片|No reference photo yet|Sin foto de referencia|Chưa có ảnh tham khảo
photoUploading|照片上傳中，請稍候|Uploading photo; please wait|Subiendo foto; espere|Đang tải ảnh; vui lòng đợi
photoLoadError|照片無法載入，按此重試|Photo unavailable; click to retry|Foto no disponible; pulse para reintentar|Không tải được ảnh; bấm để thử lại
photoInvalid|請選擇 10 MB 以下的 JPG、PNG 或 WebP 照片|Choose a JPG, PNG or WebP photo under 10 MB|Elija una foto JPG, PNG o WebP de menos de 10 MB|Chọn ảnh JPG, PNG hoặc WebP dưới 10 MB
enlargePhoto|點擊放大照片|Click to enlarge photo|Pulse para ampliar|Bấm để phóng to`.split('\n').forEach(line=>{const [key,...values]=line.split('|');translations[key]=Object.fromEntries(['zh','en','es','vi'].map((lang,i)=>[lang,values[i]]));});

const photoCache = new Map();
let photoCacheToken = '';
const resizeReferencePhoto = file => localOffline.resizeReferenceImage(file);
function clearLocalReferencePhotos(){photoCache.clear();photoCacheToken='';}
function referencePhotoMarkup(item,{form_id,record_id}={}){
    const id=item?.reference_photo_id;
    return id&&form_id?`<div class="reference-photo-block"><strong>${txt('referencePhoto')}</strong><button type="button" class="reference-photo-button" data-reference-photo="${esc(id)}" data-photo-form="${esc(form_id)}" data-photo-record="${esc(record_id||'')}">${txt('loading')}</button></div>`:'';
}
function bindReferencePhotos(container=document){
    for(const el of container.querySelectorAll('[data-reference-photo]:not([data-reference-bound])')){
        el.dataset.referenceBound='1';
        const loadPhoto=async()=>{
            if(el.disabled)return;
            const token=localStorage.getItem('inspection_token'),country=profile?.country_code;
            const {referencePhoto:key,photoForm:form,photoRecord:record}=el.dataset;
            if(!token||!country)return;
            const valid=()=>el.isConnected&&token===localStorage.getItem('inspection_token')&&country===profile?.country_code;
            el.disabled=true;
            try {
                const preview=!!el.closest('#itemPhotoManager')&&!record;
                const pending=photoCacheToken===token&&preview&&photoCache.get(key);
                const url=pending?.country===country&&pending.expires>Date.now()?pending.url:(await api({action:'reference_photo_get',country_code:country,form_id:form,photo_id:key,record_id:record||undefined,preview})).photo.url;
                if(!valid())return;
                if(!/^data:image\/(jpeg|png|webp);base64,[A-Za-z0-9+/=]+$/.test(url))throw Error('invalid_photo');
                const picture=new Image();picture.alt=t('referencePhoto');picture.src=url;
                await picture.decode();if(!valid())return;
                el.replaceChildren(picture,document.createTextNode(t('enlargePhoto')));
                el.onclick=()=>{
                    if(!valid())return;
                    const m=dialog('referencePhotoViewer',t('referencePhoto'),`<img class="reference-photo-large" src="${esc(url)}" alt="${txt('referencePhoto')}">`);
                    m.style.zIndex='20';m.setAttribute('role','dialog');m.setAttribute('aria-modal','true');m.setAttribute('aria-label',t('referencePhoto'));
                    const button=m.querySelector('.x');button.focus();
                    const close=()=>{m.remove();if(el.isConnected)el.focus();};
                    button.onclick=close;m.onkeydown=e=>{if(e.key==='Escape'){e.stopPropagation();close();}else if(e.key==='Tab')e.preventDefault();};
                };
            }catch{if(valid()){el.textContent=t('photoLoadError');el.onclick=loadPhoto;}}
            finally {el.disabled=false;}
        };
        void loadPhoto();
    }
}
{
    const baseCheck=renderCheck;
    renderCheck=function(){
        baseCheck();const modal=$('#check');if(!modal||!check)return;
        modal.querySelectorAll('.dialog-body > .item').forEach((box,n)=>box.querySelector('.answers')?.insertAdjacentHTML('beforebegin',referencePhotoMarkup(check.answers[n]?.item,{form_id:check.form.id})));
        bindReferencePhotos(modal);
    };
    const baseDetail=recordDetail;
    recordDetail=function(id){
        baseDetail(id);const record=data.records.find(r=>r.id===id),modal=$('#detail');if(!record||!modal)return;
        modal.querySelectorAll('tbody tr').forEach((row,n)=>row.cells[0]?.insertAdjacentHTML('beforeend',referencePhotoMarkup(record.answers[n]?.item,{form_id:record.form_id,record_id:id})));
        bindReferencePhotos(modal);
    };
    const baseFormDetail=formDetail;
    formDetail=function(id){
        baseFormDetail(id);const form=data.forms.find(f=>f.id===id),modal=$('#detail');if(!form||!modal)return;
        modal.querySelectorAll('tbody tr').forEach((row,n)=>row.cells[1]?.insertAdjacentHTML('beforeend',referencePhotoMarkup(form.items[n],{form_id:id})));
        bindReferencePhotos(modal);
    };
    const baseLogout=logout;
    logout=function(){clearLocalReferencePhotos();baseLogout();};
}
