/* Real BIFF8 workbooks. Tutorial sheets are never import input. */
(()=>{
 const tutorial='填寫範例與教學';
 const examples=['清潔設備外觀','檢查潤滑油位','檢查氣壓','檢查安全護罩','檢查異常聲音'];
 function sample(columns,seed=[],count=5){return Array.from({length:count},(_,n)=>columns.map((key,c)=>{
  const k=String(key),v=seed[c]??'';
  if(/國別|Country/.test(k))return v||'TW';
  if(/年月|月份/.test(k))return v||'2026-09';
  if(/幣別/.test(k))return v||'TWD';
  if(/報廢項目/.test(k))return ['鐵屑','調機品','製程報廢','鐵皮/鐵牌/鐵線','廠商下腳料'][n];
  if(/桶號/.test(k))return 'A'+(n+1);
  if(/總重量/.test(k))return [100,150,200,250,300][n];
  if(/桶重量/.test(k))return 0;
  if(/單價|價格/.test(k))return k.includes('報價')&&columns.some(x=>String(x).includes('桶號'))?'':9.4;
  if(/對應編號/.test(k))return '';
  if(/主管|報廢單號/.test(k))return '王小明';
  if(/供應商|廠商/.test(k))return '範例回收商';
  if(/報價日期/.test(k))return String(seed[0]||'2026-09')+'-01';
  if(/部門|組別/.test(k))return v||'螺帽成型組';
  if(k==='表單編號')return 'EXAMPLE-1';
  if(k==='檔名')return '填寫範例.xls';
  if(k==='表單類型')return v||'daily';
  if(/設備名稱/.test(k))return v||'空壓機';
  if(/設備群組/.test(k))return v||'空壓機';
  if(/機台編號|設備編號/.test(k))return v||'EXAMPLE-01';
  if(/財產編號/.test(k))return v||'M-00-00001';
  if(k==='順序')return n+1;
  const lang=k.split('_').at(-1);
  if(/^項目_/.test(k))return {zh:examples[n],en:['Clean equipment','Check oil level','Check air pressure','Check safety guard','Check unusual noise'][n],es:['Limpiar equipo','Comprobar aceite','Comprobar presión','Comprobar protección','Comprobar ruido'][n],vi:['Vệ sinh máy','Kiểm tra mức dầu','Kiểm tra áp suất','Kiểm tra tấm bảo vệ','Kiểm tra tiếng ồn'][n]}[lang]||examples[n];
  if(/^判定基準_/.test(k))return {zh:'無異常',en:'Normal',es:'Normal',vi:'Bình thường'}[lang]||'';
  if(/^檢查方法_/.test(k))return {zh:'目視',en:'Visual',es:'Visual',vi:'Quan sát'}[lang]||'';
  if(/^保養週期_/.test(k))return {zh:'每日',en:'Daily',es:'Diario',vi:'Hằng ngày'}[lang]||'';
  if(/備註/.test(k))return '參考資料，請依實際情況填寫';
  return v;
 }));}
 function addGuide(book,columns,rows,notes=[]){
  if(book.Sheets[tutorial])return;
  const matrix=[columns,...rows.slice(0,5),[],['填寫教學 / Instructions / Instrucciones / Hướng dẫn'],
   ['1. 僅填寫第一張資料工作表；此頁為範例，不會匯入。 / Fill the first data sheet only.'],
   ['2. 保留原表頭與欄位順序，一列一筆資料。 / Keep headers and column order; one row per entry.'],
   ['3. 部門、年月須與頁面選擇一致；編號請使用實際資料。 / Match department and month to the page.'],
   ['4. 儲存為 Excel 97-2003 (.xls)，上傳後核對內容，再確認匯入與儲存。 / Save as .xls, review, then confirm.'],
   ['5. 請勿直接匯入本頁範例；照片請在系統的照片設定上傳。 / Examples are not imported; upload photos in the system.'],...notes.map(x=>[x])];
  const ws=XLSX.utils.aoa_to_sheet(matrix);ws['!cols']=columns.map(()=>({wch:24}));XLSX.utils.book_append_sheet(book,ws,tutorial);
 }
 function write(book,name){XLSX.writeFile(book,name.replace(/\.(csv|xlsx|xls)$/i,'')+'.xls',{bookType:'biff8'});}
 function download(name,columns,rows){const book=XLSX.utils.book_new(),ws=XLSX.utils.aoa_to_sheet([columns,...rows]);ws['!cols']=columns.map(()=>({wch:24}));XLSX.utils.book_append_sheet(book,ws,'匯入資料');addGuide(book,columns,sample(columns,rows[0]));write(book,name);}
 window.ImportWorkbooks={tutorial,sample,addGuide,write,download,isGuide:name=>/^(填寫範例|填寫範例與教學|填寫教學|操作教學)$/.test(name)};
})();
