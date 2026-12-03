/* QR18-04 batch entry uses the existing maintenance draft and approval flow. */
(() => {
  const words = {
    pmBatch: ['QR18-04 預防保養批次完成', 'QR18-04 Batch maintenance entry', 'QR18-04 Registro de mantenimiento por lote', 'QR18-04 Nhập bảo dưỡng hàng loạt'],
    pmBatchAll: ['所有設備', 'All equipment', 'Todos los equipos', 'Tất cả thiết bị'],
    pmBatchHelp: ['選擇排程日期區間。勾選實際完成的項目，填入保養人與完成日期後一次儲存，供主管簽核。', 'Choose a schedule date range. Select completed work and enter the performer and completion dates to save drafts for approval.', 'Elija un intervalo de fechas. Seleccione los trabajos realizados e indique responsable y fechas para guardar borradores para su aprobación.', 'Chọn khoảng ngày theo lịch. Chọn công việc đã hoàn thành, nhập người thực hiện và ngày để lưu nháp chờ duyệt.'],
    pmBatchDate: ['實際完成日期', 'Actual completion date', 'Fecha real de finalización', 'Ngày hoàn thành thực tế'],
    pmBatchApplyDate: ['套用日期到勾選項目', 'Apply date to selected items', 'Aplicar fecha a los ítems seleccionados', 'Áp dụng ngày cho mục đã chọn'],
    pmBatchSubmit: ['儲存所選保養紀錄', 'Save selected maintenance entries', 'Guardar registros seleccionados', 'Lưu hồ sơ đã chọn'],
    pmBatchRequired: ['請勾選已完成的項目，填寫保養人和有效完成日期。', 'Select completed items and enter a performer and valid completion dates.', 'Seleccione ítems realizados e indique responsable y fechas válidas.', 'Chọn mục đã hoàn thành, nhập người thực hiện và ngày hợp lệ.'],
    pmBatchRange: ['請輸入有效的起訖日期，且起日不得晚於迄日。', 'Enter a valid start and end date in order.', 'Indique fechas de inicio y fin válidas y en orden.', 'Nhập ngày bắt đầu và kết thúc hợp lệ, đúng thứ tự.'],
    pmBatchSkipped: ['已有完成日期或待簽核', 'Completion already entered or awaiting approval', 'Finalización registrada o pendiente de aprobación', 'Đã nhập ngày hoàn thành hoặc đang chờ duyệt'],
    pmBatchChanged: ['紀錄或保養人已變更，請重新核對。', 'Record or performer changed. Review again.', 'Cambió el registro o el responsable. Revise de nuevo.', 'Hồ sơ hoặc người thực hiện đã thay đổi. Hãy kiểm tra lại.'],
    pmBatchQueued: ['已暫存，等待補傳', 'Queued for sync', 'En cola de sincronización', 'Đang chờ đồng bộ'],
    pmBatchFailed: ['儲存失敗，請重新預覽後重試。', 'Save failed. Preview again before retrying.', 'Error al guardar. Revise antes de reintentar.', 'Lưu thất bại. Xem trước rồi thử lại.'],
    pmBatchSaved: ['已儲存，待簽核', 'Saved for approval', 'Guardado para aprobación', 'Đã lưu, chờ duyệt']
  };
  for (const [key, values] of Object.entries(words)) {
    translations[key] = Object.fromEntries(['zh', 'en', 'es', 'vi'].map((lang, i) => [lang, values[i]]));
  }

  const country = () => localTest ? profile?.country_code : activeCountry;
  const scopeKey = () => [country(), localTest ? null : countryGeneration, profile?.account_id].join(':');
  const latestWorkspace = () => api({action:'workspace', ...(localTest ? {country_code:country()} : {})});
  const allowed = () => country() && canManage() && accessAny('maintenance', 'view') &&
    (accessAny('maintenance', 'create') || accessAny('maintenance', 'edit'));
  const can = (equipment, action) => accessCan(equipment.department_id, 'maintenance', action);
  const dateValid = value => /^\d{4}-\d{2}-\d{2}$/.test(value) &&
    Number(value.slice(0, 4)) >= 2000 && Number(value.slice(0, 4)) <= 2100 &&
    !Number.isNaN(Date.parse(value)) && new Date(value).toISOString().slice(0, 10) === value;
  const inRange = (row, start, end, today) => row.planned_start && row.planned_end &&
    row.planned_end >= row.planned_start && row.planned_start <= today &&
    row.planned_start <= end && row.planned_end >= start;
  const occurrence = row => [row.item_index, row.cycle_code, row.planned_start, row.planned_end].join(':');
  let state;

  function plannedRows(form, year) {
    return form.items.flatMap((item, item_index) => {
      const counts = new Map();
      return pmDefaultSchedule(item).flatMap(({month, cycle_code}) => {
        if (!Number.isInteger(month) || month < 1 || month > 12 || !['W', 'M', 'Q', 'Y'].includes(cycle_code)) return [];
        const key = month + ':' + cycle_code;
        const ordinal = counts.get(key) || 0;
        counts.set(key, ordinal + 1);
        const last = new Date(Date.UTC(year, month, 0)).getUTCDate();
        const from = cycle_code === 'W' ? 1 + ordinal * 7 : 1;
        const to = cycle_code === 'W' ? Math.min(from + 6, last) : last;
        if (from > last || (cycle_code !== 'W' && ordinal)) return [];
        const prefix = year + '-' + String(month).padStart(2, '0') + '-';
        return [{
          item_index, cycle_code, cycle_text: multilingual(item.cycle) || cycle_code,
          planned_start: prefix + String(from).padStart(2, '0'),
          planned_end: prefix + String(to).padStart(2, '0'),
          completed_date: '', note: '', item
        }];
      });
    });
  }

  function candidates(workspace, batch) {
    const today = inspectionDay();
    const years = Array.from({length: Number(batch.end.slice(0, 4)) - Number(batch.start.slice(0, 4)) + 1},
      (_, i) => Number(batch.start.slice(0, 4)) + i);
    const forms = new Map(workspace.forms.map(form => [form.id, form]));
    const assignments = new Map(workspace.assignments.filter(a => a.kind === 'maintenance').map(a => [a.equipment_id, a.form_id]));
    const records = new Map();
    for (const record of workspace.maintenanceRecords || []) {
      const key = [record.equipment_id, record.form_id, record.year].join(':');
      if (!records.has(key)) records.set(key, []);
      records.get(key).push(record);
    }
    const rows = [];
    for (const equipment of workspace.equipment) {
      if (equipment.archived_at || equipment.is_active === false || !can(equipment, 'view') ||
        (!can(equipment, 'create') && !can(equipment, 'edit')) ||
        (batch.department && batch.department !== equipment.department_id)) continue;
      const form = forms.get(assignments.get(equipment.id));
      if (!form) {
        rows.push({equipment, status: 'assignFirst'});
        continue;
      }
      if (window.isOilReplacementForm?.(form)) continue;
      for (const year of years) {
        const existing = records.get([equipment.id, form.id, year].join(':')) || [];
        const entries = existing.flatMap(record => record.rows.map((row, index) => ({record, row, index})));
        const presets = plannedRows(form, year);
        // A saved schedule replaces one source occurrence in the same month and cycle.
        for (const entry of [...entries].sort((a, b) => (a.row.planned_start || '').localeCompare(b.row.planned_start || ''))) {
          const row = entry.row;
          const sameItem = JSON.stringify(form.items[row.item_index]?.name) === JSON.stringify(row.item?.name);
          if (!sameItem || !row.planned_start) continue;
          let match = presets.findIndex(p => occurrence(p) === occurrence(row));
          if (match < 0) match = presets.findIndex(p => p.item_index === row.item_index &&
            p.cycle_code === row.cycle_code && p.planned_start.slice(0, 7) === row.planned_start.slice(0, 7));
          if (match >= 0) presets.splice(match, 1);
        }
        for (const entry of entries) {
          if (!inRange(entry.row, batch.start, batch.end, today)) continue;
          const status = entry.record.status !== 'draft' || entry.row.completed_date ? 'pmBatchSkipped'
            : can(equipment, 'edit') ? '' : 'accessNoRights';
          rows.push({equipment, form, year, ...entry, status});
        }
        if (can(equipment, 'create')) {
          for (const row of presets) {
            if (inRange(row, batch.start, batch.end, today)) rows.push({equipment, form, year, row, status: ''});
          }
        }
      }
    }
    return rows;
  }

  async function recordId(entry) {
    const key = [country(), entry.equipment.id, entry.form.id, occurrence(entry.row)].join(':');
    const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(key)));
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    const hex = Array.from(bytes.slice(0, 16), b => b.toString(16).padStart(2, '0')).join('');
    return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)].join('-');
  }

  const field = (id, label, attributes) => '<label>' + txt(label) +
    '<input class="select" id="' + id + '" ' + attributes + '></label>';
  const buttonHtml = (id, label, primary = false) =>
    '<button type="button" class="btn ' + (primary ? 'primary' : 'secondary') + '" id="' + id + '">' + txt(label) + '</button>';

  function draw() {
    if (state?.scope !== scopeKey()) {
      const today = inspectionDay();
      state = {scope: scopeKey(), start: today.slice(0, 8) + '01', end: today, department: '', performer: '', date: today, message: '', rows: null, busy: false};
    }
    const batch = state;
    $('.page-title h1').innerHTML = txt('pmBatch');
    const departments = data.departments.filter(d => accessCan(d.id, 'maintenance', 'view'));
    const options = departments.map(d => '<option value="' + esc(d.id) + '"' +
      (d.id === batch.department ? ' selected' : '') + '>' + esc(nameOf(d)) + '</option>').join('');
    const date = value => 'type="date" value="' + esc(value) + '"';
    $('#content').innerHTML = '<p class="notice">' + txt('pmBatchHelp') + '</p><div class="editor-fields">' +
      '<label>' + txt('department') + '<select id="pmBatchDept" class="select"><option value="">' + txt('pmBatchAll') + '</option>' + options + '</select></label>' +
      field('pmBatchStart', 'batchRangeStart', date(batch.start)) + field('pmBatchEnd', 'batchRangeEnd', date(batch.end)) +
      '</div>' + buttonHtml('pmBatchPreview', 'batchPreview') + '<p id="pmBatchStatus" role="status">' + esc(batch.message) + '</p>' +
      (batch.rows ? results(batch) : '');
    const invalidate = () => {
      batch.department = $('#pmBatchDept').value;
      batch.start = $('#pmBatchStart').value;
      batch.end = $('#pmBatchEnd').value;
      batch.rows = null;
      batch.message = '';
      draw();
    };
    for (const id of ['pmBatchDept', 'pmBatchStart', 'pmBatchEnd']) $('#' + id).onchange = invalidate;
    $('#pmBatchPreview').onclick = () => preview(batch);
    if ($('#pmBatchSubmit')) {
      $('#pmBatchPerformer').oninput = event => { batch.performer = event.target.value; };
      $('#pmBatchDate').onchange = event => { batch.date = event.target.value; };
      $('#pmBatchSelect').onchange = event => {
        for (const row of batch.rows) if (!row.status) row.selected = event.target.checked;
        draw();
      };
      $('#pmBatchApply').onclick = () => {
        for (const row of batch.rows) if (row.selected && !row.status) row.date = batch.date;
        draw();
      };
      $$('[data-pm-batch-select]').forEach(input => input.onchange = () => {
        batch.rows[Number(input.dataset.pmBatchSelect)].selected = input.checked;
      });
      $$('[data-pm-batch-date]').forEach(input => input.onchange = () => {
        batch.rows[Number(input.dataset.pmBatchDate)].date = input.value;
      });
      $('#pmBatchSubmit').onclick = () => submit(batch);
      if (!batch.rows.some(row => !row.status)) $('#pmBatchSubmit').disabled = true;
    }
    if (batch.busy) $$('#content input,#content select,#content button').forEach(el => { el.disabled = true; });
  }

  function results(batch) {
    const content = batch.rows.map((entry, i) => {
      const {equipment, row, status} = entry;
      const label = equipment.equipment_code + ' · ' + nameOf(equipment);
      return '<tr><td>' + (!status ? '<input type="checkbox" data-pm-batch-select="' + i + '" aria-label="' + esc(label + ' · ' + multilingual(row.item.name)) + '"' + (entry.selected ? ' checked' : '') + '>' : '') +
        '</td><td>' + esc(label) + '</td><td>' + esc(row ? multilingual(row.item.name) : '—') +
        '</td><td>' + esc(row ? row.planned_start + ' ~ ' + row.planned_end : '—') + '</td><td>' +
        (status ? esc(row?.completed_date || entry.date && ['pmBatchSaved', 'pmBatchQueued'].includes(status) && entry.date || '—') :
          '<input class="select" type="date" data-pm-batch-date="' + i + '" aria-label="' + esc(t('pmBatchDate') + ' · ' + label) + '" value="' + esc(entry.date || '') + '" min="' + row.planned_start + '" max="' + inspectionDay() + '">') +
        '</td><td>' + (status ? txt(status) : '—') + '</td></tr>';
    }).join('');
    return '<div class="editor-fields">' +
      field('pmBatchPerformer', 'performerName', 'maxlength="100" value="' + esc(batch.performer) + '"') +
      field('pmBatchDate', 'pmBatchDate', 'type="date" value="' + esc(batch.date) + '" max="' + inspectionDay() + '"') +
      buttonHtml('pmBatchApply', 'pmBatchApplyDate') + '</div>' +
      '<label><input type="checkbox" id="pmBatchSelect"' + (batch.rows.some(r => !r.status) && batch.rows.every(r => r.status || r.selected) ? ' checked' : '') + '>' + txt('batchSelectAll') + '</label>' +
      table(['batchSelectAll', 'equipmentName', 'item', 'plannedStart', 'pmBatchDate', 'status'], content) +
      buttonHtml('pmBatchSubmit', 'pmBatchSubmit', true);
  }

  const current = batch => batch === state && batch.scope === scopeKey() && view === 'pmBatch';
  async function preview(batch) {
    if (batch.busy) return;
    if (!dateValid(batch.start) || !dateValid(batch.end) || batch.start > batch.end) {
      batch.message = t('pmBatchRange');
      draw();
      return;
    }
    batch.busy = true;
    batch.rows = null;
    batch.message = '';
    draw();
    try {
      if (!navigator.onLine) throw Error('offline');
      const workspace = await latestWorkspace();
      if (!current(batch)) return;
      batch.rows = candidates(workspace, batch);
      for (const entry of batch.rows) {
        entry.selected = false;
        entry.date = '';
      }
      if (!batch.rows.length) batch.message = t('noData');
    } catch {
      batch.message = t('pmBatchFailed');
    } finally {
      batch.busy = false;
      if (current(batch)) draw();
    }
  }

  async function submit(batch) {
    if (batch.busy || !allowed()) return;
    const selected = batch.rows.filter(entry => entry.selected && !entry.status);
    const performer = batch.performer.trim();
    if (!performer || !selected.length || selected.some(entry =>
      !dateValid(entry.date) || entry.date < entry.row.planned_start || entry.date > inspectionDay())) {
      $('#pmBatchStatus').textContent = t('pmBatchRequired');
      return;
    }
    batch.busy = true;
    if(!localTest)countryBusy++;
    draw();
    try {
      const workspace = await latestWorkspace();
      if (batch.scope !== scopeKey()) return;
      const identity = entry => JSON.stringify([
        entry.equipment.id, entry.form?.id, entry.record?.id, entry.index,
        entry.row && occurrence(entry.row), entry.record?.updated_at, entry.form?.updated_at
      ]);
      const latest = new Map(candidates(workspace, batch).map(entry => [identity(entry), entry]));
      const writes = new Map();
      for (const entry of selected) {
        const fresh = latest.get(identity(entry));
        if (!fresh || fresh.status || (fresh.record && fresh.record.performer_name !== performer)) {
          entry.status = fresh?.status === 'pmBatchSkipped' ? fresh.status : 'pmBatchChanged';
          continue;
        }
        const id = fresh.record?.id || await recordId(fresh);
        if (!writes.has(id)) writes.set(id, {fresh, rows: structuredClone(fresh.record?.rows || [fresh.row]), entries: []});
        const write = writes.get(id);
        write.rows[fresh.index ?? 0].completed_date = entry.date;
        write.entries.push(entry);
      }
      for (const [id, write] of writes) {
        if (batch.scope !== scopeKey()) break;
        const {fresh, rows, entries} = write;
        let status;
        try {
          const body = {
            action: 'maintenance_save', id, equipment_id: fresh.equipment.id,
            form_id: fresh.form.id, form_updated_at: fresh.form.updated_at,
            year: fresh.year, updated_at: fresh.record?.updated_at, rows,
            performer_name: performer, status: 'draft', client_request_id: crypto.randomUUID()
          };
          const result = await (localTest?localOffline.maintenanceSave(body):api(body));
          status = result.conflict ? 'pmBatchChanged' : result.queued ? 'pmBatchQueued' : result.record ? 'pmBatchSaved' : 'pmBatchFailed';
        } catch (error) {
          status = ['record_changed', 'form_changed', 'form_not_assigned', 'forbidden'].includes(error.message)
            ? 'pmBatchChanged' : 'pmBatchFailed';
        }
        for (const entry of entries) entry.status = status;
      }
    } catch {
      for (const entry of selected) entry.status ||= 'pmBatchFailed';
    } finally {
      if(!localTest)countryBusy--;
      batch.busy = false;
      batch.message = ['pmBatchSaved', 'pmBatchQueued', 'pmBatchSkipped', 'pmBatchChanged', 'pmBatchFailed']
        .map(key => [key, selected.filter(entry => entry.status === key).length])
        .filter(([, count]) => count)
        .map(([key, count]) => t(key) + ' ' + count).join(' · ');
      if (current(batch)) draw();
      if (batch.scope === scopeKey() && selected.some(entry => entry.status === 'pmBatchSaved')) await load();
    }
  }

  const previousContent = renderContent;
  renderContent = function () {
    if (view !== 'pmBatch') return previousContent();
    if (allowed()) return draw();
    $('#content').innerHTML = '<p class="notice">' + txt('accessNoRights') + '</p>';
  };
  const previousRender = render;
  render = function () {
    previousRender();
    if (localTest || !allowed()) return;
    const section = $('.side details[data-section="supervisor"] .nav-section-items');
    if (!section) return;
    const item = document.createElement('button');
    item.className = 'nav' + (view === 'pmBatch' ? ' active' : '');
    item.dataset.view = 'pmBatch';
    item.innerHTML = '▶ ' + txt('pmBatch');
    item.onclick = () => { view = 'pmBatch'; render(); };
    section.append(item);
    if (view === 'pmBatch') section.parentElement.open = true;
  };
})();
