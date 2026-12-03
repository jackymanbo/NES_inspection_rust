(() => {
  if (!localTest) return;
  const messages = {
    database: ['本機資料庫狀態', 'Local database status', 'Estado de la base local', 'Trạng thái cơ sở dữ liệu cục bộ'],
    databaseSchema: ['資料結構版本', 'Schema version', 'Versión del esquema', 'Phiên bản lược đồ'],
    databaseScope: ['下列統計只包含目前國別，並非完整性檢查。', 'Counts cover the selected country. This is not an integrity check.', 'Los recuentos corresponden al país seleccionado; no verifican la integridad.', 'Số liệu chỉ gồm quốc gia đã chọn, không kiểm tra tính toàn vẹn.'],
    databaseUnavailable: ['無法查詢本機資料庫，請確認服務正在運作。', 'Cannot check the local database. Check that the service is running.', 'No se puede consultar la base local. Comprueba que el servicio esté activo.', 'Không thể kiểm tra cơ sở dữ liệu. Hãy kiểm tra dịch vụ có đang chạy.'],
    dataExport: ['資料匯出', 'Data export', 'Exportar datos', 'Xuất dữ liệu'],
    exportDataset: ['資料表', 'Dataset', 'Tabla de datos', 'Bảng dữ liệu'],
    exportAll: ['全部資料表', 'All datasets', 'Todas las tablas', 'Tất cả bảng'],
    exportOneHelp: ['匯出目前國別的報表資料。只匯出照片索引，不含登入憑證。完整還原請使用本機備份。', 'Export the selected country. Photos are indexed, not included. Credentials are excluded. Use a local backup for restoration.', 'Exporta el país seleccionado. Solo incluye índices de fotos, sin credenciales. Usa una copia local para restaurar.', 'Xuất dữ liệu của quốc gia đã chọn. Chỉ gồm chỉ mục ảnh, không có thông tin đăng nhập. Dùng bản sao lưu để khôi phục.'],
    exportPage: ['分頁下載', 'Download one page', 'Descargar una página', 'Tải một trang'],
    exportStartRow: ['起始列（從 1 開始）', 'First row (starting at 1)', 'Primera fila (desde 1)', 'Dòng đầu (bắt đầu từ 1)'],
    exportPageSize: ['每頁列數（最多 500）', 'Rows per page (max 500)', 'Filas por página (máx. 500)', 'Số dòng mỗi trang (tối đa 500)'],
    exportPageHelp: ['每頁是獨立匯出。資料更新可能改變列序；要取得一致的整份資料，請使用完整匯出或本機備份。', 'Each page is a separate export. Changes can shift the row order. For a consistent snapshot, use a full export or local backup.', 'Cada página se exporta por separado. Los cambios pueden desplazar filas. Para una copia coherente, usa la exportación completa o una copia local.', 'Mỗi trang được xuất riêng. Dữ liệu thay đổi có thể làm dịch chuyển vị trí dòng. Để có bản nhất quán, hãy xuất toàn bộ hoặc sao lưu cục bộ.'],
    exportNextRow: ['下一頁從第 {row} 列開始。', 'Start the next page at row {row}.', 'Comienza la siguiente página en la fila {row}.', 'Bắt đầu trang tiếp theo ở dòng {row}.'],
    exportNoMore: ['沒有更多列。', 'No more rows.', 'No hay más filas.', 'Không còn dòng nào.'],
    exportBusy: ['正在產生匯出檔…', 'Preparing the export…', 'Preparando la exportación…', 'Đang chuẩn bị tệp xuất…'],
    exportDone: ['已開始下載', 'Download started', 'Descarga iniciada', 'Đã bắt đầu tải xuống'],
    exportFailure: ['匯出失敗，沒有下載不完整的檔案。請重試。', 'Export failed. No partial file was downloaded. Try again.', 'La exportación falló. No se descargó un archivo parcial. Inténtalo de nuevo.', 'Xuất thất bại. Không tải tệp chưa đầy đủ. Hãy thử lại.'],
    exportSize: ['超過匯出上限。請選擇單一資料表分頁下載，或使用本機備份。', 'The export is too large. Download one dataset in pages or use a local backup.', 'La exportación es demasiado grande. Descarga una tabla por páginas o usa una copia local.', 'Tệp xuất quá lớn. Hãy tải từng trang của một bảng hoặc dùng bản sao lưu.'],
    exportCell: ['部分內容超過 Excel 單格上限，請改用 JSON。', 'Some values exceed Excel’s cell limit. Export as JSON instead.', 'Algunos valores superan el límite de Excel. Exporta en JSON.', 'Một số giá trị vượt giới hạn của Excel. Hãy xuất JSON.'],
    exportSensitive: ['來源含需清理的內容，未下載檔案。', 'The source contains content that must be cleaned. No file was downloaded.', 'El origen contiene datos que deben limpiarse. No se descargó ningún archivo.', 'Nguồn có nội dung cần làm sạch. Không tải tệp xuống.'],
    photoExportTitle: ['參考照片匯出', 'Reference photo export', 'Exportar fotos de referencia', 'Xuất ảnh tham chiếu'],
    photoExportHelp: ['下載參考照片和索引，不含日檢填報時上傳的作答照片。', 'Download reference photos and their index. Photos attached to inspection answers are not included.', 'Descarga fotos de referencia y su índice. No incluye fotos de las respuestas.', 'Tải ảnh tham chiếu và chỉ mục. Không gồm ảnh đính kèm câu trả lời.'],
    photoExportAll: ['全部部門', 'All departments', 'Todos los departamentos', 'Tất cả bộ phận'],
    photoExportUnassigned: ['無對應部門', 'No linked department', 'Sin departamento asociado', 'Không có bộ phận liên kết'],
    photoExportDownload: ['下載照片 ZIP', 'Download photo ZIP', 'Descargar ZIP de fotos', 'Tải ZIP ảnh'],
    photoExportEmpty: ['沒有符合的參考照片。', 'No matching reference photos.', 'No hay fotos de referencia para esta selección.', 'Không có ảnh tham chiếu phù hợp.'],
    photoExportSize: ['照片超過匯出上限，請選擇單一部門或使用本機備份。', 'The photo export is too large. Choose one department or use a local backup.', 'Las fotos superan el límite. Elige un departamento o usa una copia local.', 'Ảnh vượt giới hạn. Hãy chọn một bộ phận hoặc dùng bản sao lưu.'],
    photoExportUnreadable: ['有照片遺失或損毀，未下載不完整的 ZIP。', 'A photo is missing or damaged. No partial ZIP was downloaded.', 'Falta una foto o está dañada. No se descargó un ZIP parcial.', 'Có ảnh bị thiếu hoặc hỏng. Không tải ZIP chưa đầy đủ.'],
  };
  for (const [key, labels] of Object.entries(messages)) translations[key] = Object.fromEntries(['zh', 'en', 'es', 'vi'].map((lang, i) => [lang, labels[i]]));
  const formats = [
    ['json', 'JSON', 'application/json'],
    ['xlsx', 'Excel (.xlsx)', 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'],
  ];
  const scope = () => [profile?.country_code, profile?.account_code, localStorage.getItem('inspection_token')];
  const authorized = () => profile?.role === 'admin' && profile.department_id == null;
  const sameScope = key => authorized() && scope().every((value, i) => value === key[i]);
  const textCell = value => {
    const cell = typeof value === 'object' && value !== null ? JSON.stringify(value) : value;
    if (typeof cell === 'string' && cell.length > 32767) throw Error('export_cell_too_long');
    return cell;
  };
  function workbook(snapshot) {
    const book = XLSX.utils.book_new();
    const metadata = [
      ['format', 'schema_version', 'country_code', 'exported_at', 'row_count'],
      [snapshot.format, snapshot.schema_version, snapshot.country_code, snapshot.exported_at, snapshot.row_count],
    ];
    if (snapshot.page) {
      metadata[0].push('offset', 'limit', 'total', 'next_offset');
      metadata[1].push(snapshot.page.offset, snapshot.page.limit, snapshot.page.total, snapshot.page.next_offset);
    }
    XLSX.utils.book_append_sheet(book, XLSX.utils.aoa_to_sheet(metadata), 'export_info');
    for (const [key, records] of Object.entries(snapshot.tables)) {
      const columns = snapshot.columns[key];
      // AOA strings are written as string cells, never as formulas or hyperlinks.
      const rows = [columns, ...records.map(record => columns.map(key => textCell(record[key])))];
      XLSX.utils.book_append_sheet(book, XLSX.utils.aoa_to_sheet(rows), key.slice(0, 31));
    }
    return XLSX.write(book, {bookType:'xlsx',type:'array'});
  }
  function download(blob, filename) {
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
  }
  async function showPhotos(section, owner, current) {
    const form = section.querySelector('form');
    const select = form.elements.department_id;
    const button = form.querySelector('button');
    const status = form.querySelector('[role=status]');
    status.textContent = t('loading');
    try {
      const {departments} = await api({action:'admin_reference_photo_export_departments',country_code:owner[0]});
      if (!current()) return;
      select.add(new Option(t('photoExportAll'), ''));
      for (const department of departments) select.add(new Option(nameOf(department) || department.id, department.id));
      select.add(new Option(t('photoExportUnassigned'), '__unassigned__'));
      select.disabled = button.disabled = false;
      status.textContent = '';
    } catch {
      if (current()) status.textContent = t('exportFailure');
      return;
    }
    form.addEventListener('submit', async event => {
      event.preventDefault();
      if (!current() || button.disabled) return;
      const department = select.value;
      select.disabled = button.disabled = true;
      status.textContent = t('exportBusy');
      try {
        const snapshot = await api({action:'admin_reference_photo_export_zip',country_code:owner[0],department_id:department});
        if (!current()) return;
        if (snapshot.country_code !== owner[0] || snapshot.department_id !== department || snapshot.format !== 'nes-reference-photo-export-v1') throw Error('invalid_export_response');
        if (!snapshot.files.length) { status.textContent = t('photoExportEmpty'); return; }
        const zip = new JSZip();
        const {files, ...metadata} = snapshot;
        const index = files.map(({base64, ...file}) => {
          zip.file(file.archive_path,base64,{base64:true});
          return file;
        });
        zip.file('manifest.json',JSON.stringify({...metadata,files:index},null,2));
        const columns = ['photo_id','source','archive_path','mime','size_bytes','sha256','department_ids','original_name','created_at'];
        const indexBook = XLSX.utils.book_new();
        XLSX.utils.book_append_sheet(indexBook,XLSX.utils.aoa_to_sheet([columns,...index.map(row=>columns.map(column=>textCell(row[column])))]),'references');
        zip.file('photo-index.xlsx',XLSX.write(indexBook,{bookType:'xlsx',type:'array'}));
        const archive = await zip.generateAsync({type:'blob',compression:'STORE'});
        if (!current()) return;
        download(archive,`inspection-reference-photos-${owner[0]}-${snapshot.exported_at.slice(0,10)}.zip`);
        status.textContent = t('exportDone');
      } catch (error) {
        if (current()) status.textContent = t(({photo_export_too_large:'photoExportSize',photo_export_unreadable:'photoExportUnreadable'})[error.message] || 'exportFailure');
      } finally {
        select.disabled = button.disabled = false;
      }
    });
  }
  async function showExport() {
    const container = $('#content');
    const owner = scope();
    const current = () => container.isConnected && view === 'dataExport' && sameScope(owner);
    container.textContent = t('loading');
    try {
      const {tables} = await api({action:'admin_export_tables', country_code:owner[0]});
      if (!current()) return;
      container.innerHTML = `<p class="notice" id="exportHelp">${txt('exportOneHelp')}</p><form id="dataExportForm" method="post" action="/api" aria-describedby="exportHelp"><label for="exportDataset">${txt('exportDataset')}</label> <select id="exportDataset" name="table" class="select"></select><div id="exportPageOptions" hidden><p><label><input id="exportPaged" type="checkbox" name="paged"> ${txt('exportPage')}</label></p><fieldset id="exportPageFields" hidden disabled aria-describedby="exportPageHelp"><legend>${txt('exportPage')}</legend><p id="exportPageHelp">${txt('exportPageHelp')}</p><label for="exportFirstRow">${txt('exportStartRow')}</label> <input class="select" id="exportFirstRow" name="first_row" type="number" min="1" max="9007199254740492" step="1" value="1" required> <label for="exportPageSize">${txt('exportPageSize')}</label> <input class="select" id="exportPageSize" name="limit" type="number" min="1" max="500" step="1" value="500" required></fieldset></div><p>${formats.map(([ext,label])=>`<button class="btn secondary" id="export-${ext}" type="submit" name="format" value="${ext}">${label}</button>`).join(' ')}</p><p id="dataExportStatus" role="status"></p></form><section id="photoExportPanel" aria-labelledby="photoExportHeading"><h2 id="photoExportHeading">${txt('photoExportTitle')}</h2><p id="photoExportHelp">${txt('photoExportHelp')}</p><form method="post" action="/api" aria-labelledby="photoExportHeading" aria-describedby="photoExportHelp"><label for="photoExportDepartment">${txt('department')}</label> <select id="photoExportDepartment" name="department_id" class="select" disabled></select><p><button id="photoExportStart" type="submit" class="btn secondary" disabled>${txt('photoExportDownload')}</button></p><p id="photoExportStatus" role="status"></p></form></section>`;
      void showPhotos(container.querySelector('#photoExportPanel'), owner, current);
      const form = container.querySelector('form');
      const select = form.elements.table;
      select.add(new Option(t('exportAll'), 'all'));
      for (const {id} of tables) select.add(new Option(id, id));
      const status = form.querySelector('[role=status]');
      const options = form.querySelector('#exportPageOptions');
      const paged = form.elements.paged;
      const fields = form.querySelector('#exportPageFields');
      const updatePage = () => {
        options.hidden = select.value === 'all';
        paged.disabled = options.hidden;
        fields.hidden = fields.disabled = options.hidden || !paged.checked;
      };
      select.addEventListener('change', () => {
        form.elements.first_row.value = '1';
        status.textContent = '';
        updatePage();
      });
      paged.addEventListener('change', updatePage);
      updatePage();
      form.addEventListener('submit', async event => {
        event.preventDefault();
        if (!current() || select.disabled) return;
        const [ext,,mime] = formats.find(([type]) => event.submitter?.value === type) || formats[0];
        const key = select.value;
        const range = key !== 'all' && paged.checked ? {
          offset:form.elements.first_row.valueAsNumber-1, limit:form.elements.limit.valueAsNumber,
        } : null;
        const controls = Array.from(form.elements);
        controls.forEach(control => control.disabled = true);
        status.textContent = t('exportBusy');
        try {
          const snapshot = await api({action:'admin_export', table:key, country_code:owner[0], ...range});
          if (!current()) return;
          if (snapshot.country_code !== owner[0] || snapshot.format !== 'nes-local-export-v1') throw Error('invalid_export_response');
          const page = snapshot.page;
          if (range && (page?.offset !== range.offset || page.limit !== range.limit)) throw Error('invalid_export_response');
          const content = ext === 'xlsx' ? workbook(snapshot) : JSON.stringify(snapshot);
          const rows = page ? `-from-row-${page.offset+1}` : '';
          download(new Blob([content], {type:mime}), `inspection-${owner[0]}-${key}-${snapshot.exported_at.slice(0,10)}${rows}.${ext}`);
          const next = page ? (page.next_offset === null ? t('exportNoMore') : t('exportNextRow').replace('{row}',String(page.next_offset+1))) : '';
          status.textContent = [t('exportDone'), next].filter(Boolean).join(' ');
        } catch (error) {
          if (current()) status.textContent = t(({export_too_large:'exportSize',export_cell_too_long:'exportCell',export_requires_sanitized_data:'exportSensitive'})[error.message] || 'exportFailure');
        } finally {
          controls.forEach(control => control.disabled = false);
          updatePage();
        }
      });
    } catch {
      if (current()) container.textContent = t('exportFailure');
    }
  }
  async function showDatabaseStatus() {
    const container = $('#content');
    const owner = scope();
    const current = () => container.isConnected && view === 'database' && sameScope(owner);
    container.innerHTML = `<p role="status">${txt('loading')}</p>`;
    try {
      const status = await api({action:'database_status', country_code:owner[0]});
      if (!current()) return;
      if (!status.connected || status.provider !== 'SQLite' || status.country_code !== owner[0]) throw Error('invalid_database_status');
      const rows = Object.entries(status.counts).map(([key,count]) => `<tr><th scope="row">${esc(key)}</th><td>${esc(String(count))}</td></tr>`);
      container.innerHTML = `<p id="databaseStatus" class="notice" role="status"><strong>SQLite</strong> · ${txt('connected')} · ${esc(status.country_code)}</p><p>${txt('databaseSchema')}: <span id="databaseSchema">${esc(String(status.schema_version))}</span> · ${txt('checkedAt')}: ${esc(status.checked_at)}</p><p>${txt('databaseScope')}</p><div class="table-wrap" tabindex="0" role="region" aria-labelledby="databaseCounts"><table class="matrix" style="min-width:0"><caption id="databaseCounts">${txt('database')}</caption><thead><tr><th scope="col">${txt('tableName')}</th><th scope="col">${txt('rowCount')}</th></tr></thead><tbody>${rows.join('')}</tbody></table></div>`;
    } catch {
      if (current()) container.innerHTML = `<p class="empty-note" role="status">${txt('databaseUnavailable')}</p>`;
    }
  }
  const renderBefore = renderContent;
  renderContent = function () {
    if (view !== 'dataExport' && view !== 'database') return renderBefore();
    if (!authorized()) { view = 'board'; return render(); }
    if (view === 'database') void showDatabaseStatus();
    else void showExport();
  };
})();
