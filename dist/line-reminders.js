(() => {
  const endpoint = 'https://dpenlftkwzqwhgpvutwk.supabase.co/functions/v1/line-reminders-api';
  const localeKeys = ['zh', 'en', 'es', 'vi'];
  const copy = {
    title: ['LINE 廠區提醒設定', 'LINE Plant Reminder Settings', 'Avisos LINE por planta', 'Cài đặt nhắc theo nhà máy'],
    help: ['為台灣與越南各廠區綁定 LINE 群組，設定每日、每週及每月未完成提醒。時間依廠區當地時區。', 'Assign a LINE group to each Taiwan or Vietnam plant and configure daily, weekly, and monthly reminders for incomplete checks. Times use each plant’s local timezone.', 'Asigne un grupo LINE a cada planta y configure avisos diarios, semanales y mensuales según la zona horaria local.', 'Gán nhóm LINE cho từng nhà máy và cài nhắc hằng ngày, hằng tuần, hằng tháng theo múi giờ địa phương.'],
    setup: ['首次設定步驟', 'Initial setup', 'Configuración inicial', 'Thiết lập ban đầu'],
    steps: ['1. 在 LINE Developers 開啟「允許 Bot 加入群組」。2. 將 LINE 官方帳號加入各廠區群組。3. 將下方網址填入 Messaging API 的 Webhook URL 並啟用。4. 在 Supabase Edge Function Secrets 設定 LINE_CHANNEL_SECRET 與 LINE_CHANNEL_ACCESS_TOKEN。5. 在群組傳送任一訊息，系統才會取得群組供下方選取。', '1. Enable “Allow bot to join group chats” in LINE Developers. 2. Add the LINE Official Account to each plant group. 3. Set and enable the Messaging API Webhook URL shown below. 4. Add LINE_CHANNEL_SECRET and LINE_CHANNEL_ACCESS_TOKEN to Supabase Edge Function Secrets. 5. Send a message in each group so it appears in the selector.', '1. Permita que el bot se una a grupos. 2. Añada la cuenta oficial LINE a cada grupo. 3. Configure y active el webhook. 4. Añada los secretos LINE en Supabase. 5. Envíe un mensaje para que el grupo aparezca.', '1. Bật cho phép Bot tham gia nhóm. 2. Thêm tài khoản LINE chính thức vào nhóm. 3. Cài và bật webhook. 4. Thêm khóa LINE vào Supabase. 5. Gửi tin nhắn trong nhóm để nhóm xuất hiện.'],
    webhook: ['LINE Webhook 網址', 'LINE webhook URL', 'URL del webhook LINE', 'URL webhook LINE'],
    credentials: ['金鑰狀態', 'Credential status', 'Estado de credenciales', 'Trạng thái khóa'],
    ready: ['已設定', 'Configured', 'Configurado', 'Đã cấu hình'],
    missing: ['尚未設定', 'Not configured', 'Sin configurar', 'Chưa cấu hình'],
    tw: ['台灣', 'Taiwan', 'Taiwán', 'Đài Loan'],
    vm: ['越南', 'Vietnam', 'Vietnam', 'Việt Nam'],
    group: ['LINE 群組', 'LINE group', 'Grupo LINE', 'Nhóm LINE'],
    groupId: ['群組 ID（可手動貼上）', 'Group ID (paste manually)', 'ID del grupo', 'ID nhóm'],
    departments: ['此廠區負責的部門／組別（請確認範圍）', 'Departments assigned to this plant (confirm the scope)', 'Departamentos de esta planta (confirme el alcance)', 'Bộ phận thuộc nhà máy (hãy xác nhận phạm vi)'],
    enabled: ['啟用此廠提醒', 'Enable reminders for this plant', 'Activar avisos de esta planta', 'Bật nhắc cho nhà máy này'],
    daily: ['每日提醒', 'Daily reminder', 'Aviso diario', 'Nhắc hằng ngày'],
    weekly: ['每週提醒', 'Weekly reminder', 'Aviso semanal', 'Nhắc hằng tuần'],
    monthly: ['每月提醒', 'Monthly reminder', 'Aviso mensual', 'Nhắc hằng tháng'],
    weekday: ['提醒星期', 'Reminder weekday', 'Día del aviso', 'Thứ nhắc'],
    monthday: ['每月提醒日（檢查上個月）', 'Day of month (checks the previous month)', 'Día del mes (revisa el mes anterior)', 'Ngày nhắc (kiểm tra tháng trước)'],
    suggest: ['依廠區說明建議勾選（請人工確認）', 'Suggest departments from plant scope (review before saving)', 'Sugerir departamentos según la planta (revise)', 'Gợi ý bộ phận theo nhà máy (hãy kiểm tra)'],
    save: ['儲存台灣／越南廠區設定', 'Save Taiwan / Vietnam plant settings', 'Guardar configuración de plantas', 'Lưu cài đặt nhà máy'],
    saved: ['設定已儲存。', 'Settings saved.', 'Configuración guardada.', 'Đã lưu cài đặt.'],
    refresh: ['重新讀取', 'Refresh', 'Actualizar', 'Tải lại'],
    emptyGroups: ['尚未收到群組。請確認 Bot 已加入群組、Webhook 已啟用，並在群組傳送訊息。', 'No groups received yet. Confirm the bot is in the group, the webhook is enabled, and a message was sent.', 'Aún no se recibieron grupos. Revise el bot, webhook y envíe un mensaje.', 'Chưa nhận được nhóm. Kiểm tra bot, webhook và gửi tin nhắn.'],
    hint: ['廠區提醒預設關閉。只有已綁定群組、勾選部門並由管理員啟用後，才會依設定推播；尚未完成的週期才會通知。LINE 群組用量可能按收件成員計算。', 'Reminders are off by default. They run only after an administrator maps a group, selects departments, and enables the plant. Only incomplete cycles are sent. LINE usage may be counted per recipient.', 'Los avisos están desactivados por defecto; solo se envían tras asignar grupo, departamentos y activar la planta. LINE puede contar por destinatario.', 'Nhắc tắt theo mặc định; chỉ gửi sau khi quản trị viên gán nhóm, bộ phận và bật nhà máy. LINE có thể tính theo từng người nhận.'],
    departmentsNeeded: ['請至少選一個部門，再啟用廠區提醒。', 'Select at least one department before enabling reminders.', 'Seleccione al menos un departamento antes de activar avisos.', 'Chọn ít nhất một bộ phận trước khi bật nhắc.'],
    groupNeeded: ['請先選擇或輸入 LINE 群組 ID。', 'Select a group or enter its LINE group ID first.', 'Seleccione un grupo o ingrese su ID.', 'Hãy chọn nhóm hoặc nhập ID nhóm LINE.'],
    error: ['讀取或儲存失敗，請確認管理員權限與連線。', 'Load or save failed. Check administrator access and connection.', 'No se pudo cargar o guardar. Revise permisos y conexión.', 'Tải hoặc lưu thất bại. Kiểm tra quyền quản trị và kết nối.'],
    duplicate: ['這個 LINE 群組已分配給其他廠區，請使用不同群組。', 'This LINE group is already assigned to another plant.', 'Este grupo LINE ya está asignado a otra planta.', 'Nhóm LINE này đã được gán cho nhà máy khác.'],
    days: [['星期日', 'Sunday', 'domingo', 'Chủ nhật'], ['星期一', 'Monday', 'lunes', 'Thứ hai'], ['星期二', 'Tuesday', 'martes', 'Thứ ba'], ['星期三', 'Wednesday', 'miércoles', 'Thứ tư'], ['星期四', 'Thursday', 'jueves', 'Thứ năm'], ['星期五', 'Friday', 'viernes', 'Thứ sáu'], ['星期六', 'Saturday', 'sábado', 'Thứ bảy']]
  };
  const locale = () => Math.max(0, localeKeys.indexOf(primary));
  const tr = key => copy[key]?.[locale()] ?? key;
  for (const [key, values] of Object.entries(copy)) {
    if (key === 'days') continue;
    translations['line_' + key] = Object.fromEntries(localeKeys.map((lang, i) => [lang, values[i]]));
  }
  translations.lineReminders = Object.fromEntries(localeKeys.map((lang, i) => [lang, copy.title[i]]));

  const scopeTests = {
    TW: { A: /螺帽成型/, B: /螺絲|沖壓|焊接|搓牙|彈簧|線材成型/, D: /光篩|光學全檢|攻牙|清洗防銹|清洗防鏽/, I: /浴缸/, E: /包裝/, G: /車修|擠頭折彎/, J: /螺帽成型/, F: /精密車修/ },
    VM: { B: /辦公室|包裝|車床|車修|office|packaging|lathe/i, C: /螺帽|螺絲|攻牙|搓牙|塗膠|清洗|nut|screw|tapping|thread|coating|clean/i }
  };
  let country = 'TW', server = null, draft = [], generation = 0, busy = false;
  const request = async body => {
    const token = localStorage.getItem('inspection_token');
    if (!token) throw new Error('auth');
    const response = await fetch(endpoint, { method: 'POST', headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + token }, body: JSON.stringify({ ...body, country_code: country }) });
    const result = await response.json();
    if (!response.ok) throw new Error(result.error || 'request_failed');
    return result;
  };
  const suggestion = plant => (server.departments || []).filter(d => scopeTests[country]?.[plant.plant_code]?.test(d.name_zh || '')).map(d => d.id);
  const escHtml = value => esc(String(value ?? ''));
  const nameFor = row => multilingual({ zh: row.name_zh, en: row.name_en || row.name_zh, es: row.name_es || row.name_zh, vi: row.name_vi || row.name_zh });
  const groupOptions = plant => {
    const groups = server.groups || [];
    const opts = groups.map(g => `<option value="${escHtml(g.line_group_id)}" ${g.line_group_id === plant.line_group_id ? 'selected' : ''}>${escHtml(g.group_name || 'LINE 群組')} · ${escHtml(g.line_group_id)}</option>`).join('');
    return `<option value="">${tr('emptyGroups')}</option>${opts}`;
  };
  function plantCard(plant) {
    const selected = new Set(plant.department_ids || []);
    const departments = (server.departments || []).map(d => `<label class="line-dept-option"><input type="checkbox" data-dept="${escHtml(d.id)}" ${selected.has(d.id) ? 'checked' : ''}><span>${escHtml(nameFor(d))}</span></label>`).join('');
    const dayOptions = copy.days.map((d, i) => `<option value="${i}" ${Number(plant.weekly_weekday) === i ? 'selected' : ''}>${escHtml(d[locale()])}</option>`).join('');
    return `<article class="line-plant-card" data-plant="${escHtml(plant.plant_code)}">
      <header class="line-plant-head"><div class="line-plant-badge">${escHtml(plant.plant_code)}</div><div><h2>${escHtml(plant.plant_name)}</h2><p>${escHtml(plant.plant_scope)} · ${escHtml(plant.timezone)}</p></div><label class="line-enable"><input type="checkbox" data-field="enabled" ${plant.enabled ? 'checked' : ''}>${tr('enabled')}</label></header>
      <div class="line-group-fields"><label>${tr('group')}<select class="select" data-field="group_select">${groupOptions(plant)}</select></label><label>${tr('groupId')}<input class="select" data-field="line_group_id" value="${escHtml(plant.line_group_id || '')}" maxlength="90" placeholder="C…"></label></div>
      <fieldset class="line-departments"><legend>${tr('departments')}</legend><div class="line-dept-list">${departments || '<span class="muted">—</span>'}</div><button type="button" class="btn secondary line-suggest">${tr('suggest')}</button></fieldset>
      <div class="line-cadences">
        <label class="line-cadence"><span><input type="checkbox" data-field="daily_enabled" ${plant.daily_enabled ? 'checked' : ''}> ${tr('daily')}</span><input type="time" class="select" data-field="daily_time" value="${escHtml(String(plant.daily_time).slice(0, 5))}"></label>
        <label class="line-cadence"><span><input type="checkbox" data-field="weekly_enabled" ${plant.weekly_enabled ? 'checked' : ''}> ${tr('weekly')}</span><select class="select" data-field="weekly_weekday">${dayOptions}</select><input type="time" class="select" data-field="weekly_time" value="${escHtml(String(plant.weekly_time).slice(0, 5))}"></label>
        <label class="line-cadence"><span><input type="checkbox" data-field="monthly_enabled" ${plant.monthly_enabled ? 'checked' : ''}> ${tr('monthly')}</span><small>${tr('monthday')}</small><input type="number" min="1" max="28" class="select" data-field="monthly_day" value="${Number(plant.monthly_day || 1)}"><input type="time" class="select" data-field="monthly_time" value="${escHtml(String(plant.monthly_time).slice(0, 5))}"></label>
      </div>
    </article>`;
  }
  function capture() {
    document.querySelectorAll('.line-plant-card').forEach(card => {
      const plant = draft.find(x => x.plant_code === card.dataset.plant);
      if (!plant) return;
      card.querySelectorAll('[data-field]').forEach(input => {
        const key = input.dataset.field;
        if (key === 'group_select') return;
        plant[key] = input.type === 'checkbox' ? input.checked : ['weekly_weekday', 'monthly_day'].includes(key) ? Number(input.value) : input.value;
      });
      plant.department_ids = Array.from(card.querySelectorAll('[data-dept]:checked')).map(input => input.dataset.dept);
      plant.departments_confirmed = true;
    });
  }
  function draw() {
    if (!server || view !== 'lineReminders') return;
    const setupSteps = tr('steps').split(/(?=\d\. )/).map(step => `<li>${escHtml(step.replace(/^\d\. /, ''))}</li>`).join('');
    $('#content').innerHTML = `<section class="line-reminders"><p class="notice">${tr('help')}</p>
      <div class="line-setup"><h2>${tr('setup')}</h2><ol>${setupSteps}</ol>
        <label>${tr('webhook')}<input class="select" readonly value="${escHtml(server.webhookUrl)}"></label>
        <div class="line-secret-status"><span>LINE_CHANNEL_SECRET <b class="${server.secrets.channelSecret ? 'configured' : 'unconfigured'}">${server.secrets.channelSecret ? tr('ready') : tr('missing')}</b></span><span>LINE_CHANNEL_ACCESS_TOKEN <b class="${server.secrets.channelAccessToken ? 'configured' : 'unconfigured'}">${server.secrets.channelAccessToken ? tr('ready') : tr('missing')}</b></span></div>
        <p>${tr('hint')}</p></div>
      <div class="line-country-tabs"><button type="button" class="btn ${country === 'TW' ? 'primary' : 'secondary'}" data-country="TW">${tr('tw')}</button><button type="button" class="btn ${country === 'VM' ? 'primary' : 'secondary'}" data-country="VM">${tr('vm')}</button><button type="button" class="btn secondary" id="line-reload">${tr('refresh')}</button></div>
      <p id="line-status" role="status" aria-live="polite"></p><div class="line-plant-grid">${draft.map(plantCard).join('')}</div><button type="button" class="btn primary" id="line-save">${tr('save')}</button></section>`;
    document.querySelectorAll('[data-country]').forEach(button => button.onclick = () => { if (button.dataset.country === country) return; capture(); country = button.dataset.country; load(); });
    $('#line-reload').onclick = load;
    document.querySelectorAll('.line-plant-card').forEach(card => {
      const plant = draft.find(x => x.plant_code === card.dataset.plant);
      card.querySelectorAll('[data-field]').forEach(input => input.onchange = () => {
        const key = input.dataset.field;
        if (key === 'group_select') { plant.line_group_id = input.value; card.querySelector('[data-field="line_group_id"]').value = input.value; return; }
        plant[key] = input.type === 'checkbox' ? input.checked : ['weekly_weekday', 'monthly_day'].includes(key) ? Number(input.value) : input.value;
      });
      card.querySelector('[data-field="line_group_id"]').oninput = event => { plant.line_group_id = event.target.value.trim(); };
      card.querySelectorAll('[data-dept]').forEach(input => input.onchange = () => { plant.department_ids = Array.from(card.querySelectorAll('[data-dept]:checked')).map(x => x.dataset.dept); plant.departments_confirmed = true; });
      card.querySelector('.line-suggest').onclick = () => { plant.department_ids = suggestion(plant); plant.departments_confirmed = true; draw(); };
    });
    $('#line-save').onclick = save;
  }
  async function load() {
    const current = ++generation;
    server = null;
    $('#content').innerHTML = `<p class="line-loading" role="status">${txt('loading')}</p>`;
    try {
      const response = await request({ action: 'get' });
      if (current !== generation || view !== 'lineReminders') return;
      server = response;
      draft = (response.settings || []).map(plant => ({ ...plant, department_ids: plant.department_ids || [] }));
      draw();
    } catch (error) {
      if (current !== generation || view !== 'lineReminders') return;
      $('#content').innerHTML = `<p class="notice" role="alert">${tr('error')}</p><button type="button" class="btn secondary" id="line-retry">${tr('refresh')}</button>`;
      $('#line-retry').onclick = load;
    }
  }
  async function save() {
    if (busy) return;
    capture();
    const status = $('#line-status');
    const invalid = draft.find(plant => plant.enabled && (!plant.line_group_id || !plant.department_ids.length));
    if (invalid) { status.textContent = invalid.line_group_id ? tr('departmentsNeeded') : tr('groupNeeded'); return; }
    busy = true;
    const button = $('#line-save'); button.disabled = true;
    try {
      const settings = draft.map(plant => ({ plant_code: plant.plant_code, line_group_id: plant.line_group_id || '', department_ids: plant.department_ids, departments_confirmed: true, enabled: plant.enabled,
        daily_enabled: plant.daily_enabled, daily_time: String(plant.daily_time).slice(0, 5), weekly_enabled: plant.weekly_enabled, weekly_weekday: Number(plant.weekly_weekday), weekly_time: String(plant.weekly_time).slice(0, 5),
        monthly_enabled: plant.monthly_enabled, monthly_day: Number(plant.monthly_day), monthly_time: String(plant.monthly_time).slice(0, 5) }));
      await request({ action: 'save', settings });
      status.textContent = tr('saved');
      await load();
      $('#line-status').textContent = tr('saved');
    } catch (error) {
      status.textContent = error.message === 'group_already_assigned' ? tr('duplicate') : tr('error');
    } finally { busy = false; if ($('#line-save')) $('#line-save').disabled = false; }
  }

  const originalContent = renderContent;
  renderContent = function() { if (view === 'lineReminders') { load(); return; } return originalContent(); };
  const originalRender = render;
  render = function() {
    originalRender();
    if (profile?.role !== 'admin') return;
    const anchor = document.querySelector('.side [data-view="database"]');
    if (!anchor || document.querySelector('.side [data-view="lineReminders"]')) return;
    const item = document.createElement('button');
    item.className = 'nav' + (view === 'lineReminders' ? ' active' : '');
    item.dataset.view = 'lineReminders';
    item.textContent = txt('line_title');
    item.onclick = () => { view = 'lineReminders'; render(); };
    anchor.before(item);
  };
})();
