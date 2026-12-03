/* Browser-local appearance; no workspace, account or API writes. */
(function () {
const languages=['zh','en','es','vi'];
const text=words=>esc(multilingual(Object.fromEntries(languages.map((lang,i)=>[lang,words[i]]))));
const words={
 title:['版面顏色設定','Page color settings','Configuración de colores','Thiết lập màu giao diện'],
 help:['配色只儲存在這個瀏覽器，不影響列印。','Colors are saved only in this browser and do not affect printing.','Los colores solo se guardan en este navegador y no afectan la impresión.','Màu chỉ lưu trong trình duyệt này và không ảnh hưởng bản in.'],
 bg:['背景顏色','Background color','Color de fondo','Màu nền'],
 ink:['字體顏色','Text color','Color del texto','Màu chữ'],
 borders:['框線與分隔線','Borders and dividers','Bordes y separadores','Viền và đường phân cách'],
 line:['框線顏色','Border color','Color del borde','Màu viền'],
 reset:['恢復預設配色','Restore default colors','Restaurar colores','Khôi phục màu mặc định'],
 contrast:['文字與背景的對比偏低。','Text and background contrast is low.','El contraste entre el texto y el fondo es bajo.','Độ tương phản giữa chữ và nền thấp.'],
 notSaved:['已套用，但瀏覽器無法儲存。','Applied, but this browser could not save it.','Se aplicó, pero el navegador no pudo guardarlo.','Đã áp dụng nhưng trình duyệt không lưu được.']
};
translations.settings=Object.fromEntries(languages.map((lang,i)=>[lang,words.title[i]]));
const colorKey='inspection_appearance_v2';
const zones=[
 ['side',['左側選單','Left menu','Menú izquierdo','Menu bên trái'],'#ffffff','#15263a'],
 ['nav',['選單選取項目','Selected menu','Menú seleccionado','Mục menu đã chọn'],'#e6f1f6','#086287'],
 ['top',['上方標題區','Top header','Encabezado superior','Thanh tiêu đề'],'#ffffff','#173d59'],
 ['page',['頁面工作區','Main page','Página principal','Trang chính'],'#f2f6f9','#15263a'],
 ['card',['設備卡片','Equipment cards','Tarjetas de equipos','Thẻ thiết bị'],'#ffffff','#18394f'],
 ['detail',['卡片內頁／彈出視窗','Card details / dialogs','Detalles / diálogos','Chi tiết / hộp thoại'],'#f6f9fb','#15263a'],
 ['table',['表格表頭','Table headers','Cabeceras de tabla','Tiêu đề bảng'],'#eef5f8','#476276'],
 ['input',['輸入框與下拉選單','Inputs and dropdowns','Campos y listas','Ô nhập và danh sách'],'#ffffff','#18394f'],
 ['button',['主要操作按鈕','Primary buttons','Botones principales','Nút chính'],'#12658a','#ffffff']
];
const defaults=Object.fromEntries(zones.flatMap(([k,,bg,ink])=>[[k,bg],[k+'-ink',ink]]));defaults.line='#d8e2eb';
const presets={
 red:{label:['典雅紅','Classic red','Rojo clásico','Đỏ cổ điển'],colors:{side:'#fff5f3','side-ink':'#572b30',nav:'#f5d4d1','nav-ink':'#762e38',top:'#8c3340','top-ink':'#ffffff',page:'#fbf4f2','page-ink':'#3d292c',card:'#fffdfc','card-ink':'#3d292c',detail:'#fff8f6','detail-ink':'#3d292c',table:'#f4e1dd','table-ink':'#602f36',input:'#ffffff','input-ink':'#3d292c',button:'#963746','button-ink':'#ffffff',line:'#dfc5c2'}},
 blue:{label:['沉穩藍','Calm blue','Azul sereno','Xanh dương trầm'],colors:{side:'#edf4fb','side-ink':'#243e58',nav:'#cee2f5','nav-ink':'#164b76',top:'#204f78','top-ink':'#ffffff',page:'#f1f6fb','page-ink':'#24384d',card:'#ffffff','card-ink':'#24384d',detail:'#f7faff','detail-ink':'#24384d',table:'#ddeaf7','table-ink':'#244c70',input:'#ffffff','input-ink':'#24384d',button:'#246398','button-ink':'#ffffff',line:'#c5d5e5'}},
 green:{label:['森林綠','Forest green','Verde bosque','Xanh lá rừng'],colors:{side:'#eef6f0','side-ink':'#284638',nav:'#d2e8d9','nav-ink':'#225b3b',top:'#285b43','top-ink':'#ffffff',page:'#f3f7f2','page-ink':'#2c4033',card:'#fefffc','card-ink':'#2c4033',detail:'#f7fbf5','detail-ink':'#2c4033',table:'#e0eddf','table-ink':'#31553b',input:'#ffffff','input-ink':'#2c4033',button:'#2c694a','button-ink':'#ffffff',line:'#c6d9c8'}},
 black:{label:['石墨黑','Graphite black','Negro grafito','Đen than chì'],colors:{side:'#262c35','side-ink':'#f0f3f7',nav:'#465367','nav-ink':'#ffffff',top:'#191e26','top-ink':'#ffffff',page:'#edf0f4','page-ink':'#283341',card:'#ffffff','card-ink':'#283341',detail:'#f7f8fa','detail-ink':'#283341',table:'#dce2ea','table-ink':'#283341',input:'#ffffff','input-ink':'#283341',button:'#354357','button-ink':'#ffffff',line:'#c7ced8'}},
 gold:{label:['暖陽金','Warm gold','Dorado cálido','Vàng ấm'],colors:{side:'#fbf5e9','side-ink':'#55432a',nav:'#f0dfb8','nav-ink':'#624715',top:'#6d5129','top-ink':'#ffffff',page:'#f7f3e9','page-ink':'#493c2c',card:'#fffef9','card-ink':'#493c2c',detail:'#fcf8ee','detail-ink':'#493c2c',table:'#eee2c8','table-ink':'#634b24',input:'#ffffff','input-ink':'#493c2c',button:'#805d27','button-ink':'#ffffff',line:'#dfd0b2'}}
};
const legacyKey='inspection_appearance_v1';
const root=document.documentElement;
const valid=value=>typeof value==='string' && /^#[0-9a-f]{6}$/i.test(value);
function luminance(hex){
 const [r,g,b]=hex.slice(1).match(/../g).map(v=>parseInt(v,16)/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);
 return r*.2126+g*.7152+b*.0722;
}
function lowContrast(bg,ink){
 const a=luminance(bg),b=luminance(ink);
 return (Math.max(a,b)+.05)/(Math.min(a,b)+.05)<4.5;
}
function read(){
 try {
  const saved=JSON.parse(localStorage.getItem(colorKey));
  if(saved && typeof saved==='object')return Object.fromEntries(Object.keys(defaults).filter(k=>valid(saved[k])).map(k=>[k,saved[k]]));
 } catch {}
 const result={};
 try {
  const saved=JSON.parse(localStorage.getItem(legacyKey));
  for(const k of ['side','page'])if(valid(saved?.[k])){
   result[k]=saved[k];result[k+'-ink']=luminance(saved[k])>.179?'#000000':'#ffffff';
  }
 } catch {}
 return result;
}
let colors=read();
function apply(){
 for(const k of Object.keys(defaults)){
  if(colors[k])root.style.setProperty('--user-'+k,colors[k]);
  else root.style.removeProperty('--user-'+k);
 }
 if(Object.keys(colors).length)root.setAttribute('data-local-appearance',Object.keys(colors).length===Object.keys(defaults).length?'full':'partial');
 else root.removeAttribute('data-local-appearance');
}
function save(reset=false){
 apply();
 try {
  localStorage.setItem(colorKey,JSON.stringify(colors));
  if(reset)localStorage.removeItem(legacyKey);
  return true;
 } catch {return false;}
}
apply();
const original=renderContent;
renderContent=function(){
 if(view!=='settings'||!profile)return original();
 const values={...defaults,...colors};
 const picker=(key,label)=>`<label for="${key}Color">${text(label)}</label><div class="color-control"><input type="color" data-color="${key}" id="${key}Color" value="${values[key]}"><output for="${key}Color" id="${key}ColorValue">${values[key]}</output></div>`;
 const panel=$('#content');
 panel.innerHTML=`<section class="appearance-panel"><p>${text(words.help)}</p><div class="palette-presets">${Object.entries(presets).map(([k,p])=>`<button type="button" class="btn secondary palette-option" data-palette="${k}"><span class="palette-swatches" aria-hidden="true">${['top','nav','page'].map(zone=>`<i style="background:${p.colors[zone]}"></i>`).join('')}</span>${text(p.label)}</button>`).join('')}</div><div class="palette-grid">${zones.map(([k,n])=>`<fieldset><legend>${text(n)}</legend>${picker(k,words.bg)}${picker(k+'-ink',words.ink)}<small data-contrast="${k}" ${lowContrast(values[k],values[k+'-ink'])?'':'hidden'}>${text(words.contrast)}</small></fieldset>`).join('')}<fieldset><legend>${text(words.borders)}</legend>${picker('line',words.line)}</fieldset></div><p><button type="button" class="btn secondary" id="resetColors">${text(words.reset)}</button></p><p role="status" id="paletteSaveStatus"></p></section>`;
 const status=ok=>{panel.querySelector('#paletteSaveStatus').innerHTML=ok?'':text(words.notSaved);};
 function syncControls(){
  const values={...defaults,...colors};
  for(const el of panel.querySelectorAll('[data-color]')){
   const k=el.dataset.color;el.value=values[k];panel.querySelector('#'+el.id+'Value').textContent=values[k];
  }
  for(const warning of panel.querySelectorAll('[data-contrast]')){
   const k=warning.dataset.contrast;warning.hidden=!lowContrast(values[k],values[k+'-ink']);
  }
 }
 for(const el of panel.querySelectorAll('[data-color]'))el.oninput=()=>{colors={...defaults,...colors,[el.dataset.color]:el.value};status(save());syncControls();};
 for(const el of panel.querySelectorAll('[data-palette]'))el.onclick=()=>{colors={...defaults,...presets[el.dataset.palette].colors};status(save());syncControls();};
 panel.querySelector('#resetColors').onclick=()=>{colors={};status(save(true));syncControls();};
};
})();
