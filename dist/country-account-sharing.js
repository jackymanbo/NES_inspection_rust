/* Cross-country account grants and supervisor-only QR18-03 quick fill. */
(() => {
  const locales = ['zh', 'en', 'es', 'vi'];
  const labels = {
    shareCountries: ['國別授權', 'Country access', 'Acceso por país', 'Quyền truy cập quốc gia'],
    countryAccessTitle: ['跨國登入授權', 'Cross-country sign-in access', 'Acceso entre países', 'Quyền đăng nhập nhiều quốc gia'],
    countryAccessHelp: ['同一帳號可使用相同帳密登入多個國家。請勾選可進入的國家並指定部門；未勾選的國家仍無法查看資料。', 'Use the same account and password across selected countries. Choose a department for each; unchecked countries remain inaccessible.', 'Use la misma cuenta y contraseña en los países seleccionados. Elija un departamento para cada uno; los demás seguirán restringidos.', 'Dùng cùng tài khoản và mật khẩu ở các quốc gia được chọn. Chọn bộ phận cho từng quốc gia; các quốc gia chưa chọn vẫn bị hạn chế.'],
    countryAccessHome: ['原所屬國家與部門會保留，不能取消。', 'The home country and department are retained and cannot be removed.', 'El país y departamento de origen se conservan.', 'Quốc gia và bộ phận gốc được giữ lại.'],
    countryAccessNoDepartment: ['此國目前沒有可用部門', 'No active departments in this country', 'No hay departamentos activos', 'Không có bộ phận đang hoạt động'],
    countryAccessNeedDepartment: ['請為已勾選的國家選擇部門。', 'Select a department for each enabled country.', 'Seleccione un departamento para cada país habilitado.', 'Chọn bộ phận cho mỗi quốc gia được bật.'],
    countryAccessSaved: ['跨國登入授權已更新。', 'Country access updated.', 'Se actualizó el acceso por país.', 'Đã cập nhật quyền truy cập quốc gia.'],
    countryAccessFailed: ['國別授權未儲存，請確認部門後重試。', 'Country access was not saved. Check the departments and retry.', 'No se guardó el acceso. Revise los departamentos e inténtelo de nuevo.', 'Chưa lưu quyền truy cập. Kiểm tra bộ phận rồi thử lại.']
  };
  for (const [key, values] of Object.entries(labels)) {
    translations[key] = Object.fromEntries(locales.map((locale, i) => [locale, values[i]]));
  }
  const countryNames = { TW: ['台灣', 'Taiwan', 'Taiwán', 'Đài Loan'], VM: ['越南', 'Vietnam', 'Vietnam', 'Việt Nam'], MX: ['墨西哥', 'Mexico', 'México', 'Mexico'] };
  const countryName = code => countryNames[code]?.[locales.indexOf(primary)] || code;

  async function openCountryAccess(accountId) {
    try {
      const result = await api({ action: 'admin_account_country_access_get', id: accountId });
      const grants = new Map((result.grants || []).map(grant => [grant.country_code, grant.department_id]));
      const countryCodes = ['TW', 'VM', 'MX'];
      const body = `<p>${txt('countryAccessHelp')}</p><p class="muted">${txt('countryAccessHome')}</p><div class="country-access-grid">${countryCodes.map(code => {
        const departments = (result.departments || []).filter(item => item.country_code === code);
        const home = result.account.home_country === code;
        const foreignReadOnly=localTest&&!result.manageable_countries?.includes(code);
        const selected = grants.get(code) || (home ? result.account.department_id : '');
        const countryRole = (result.grants || []).find(grant => grant.country_code === code)?.role || (home ? result.account.role : 'operator');
        const enabled = home || grants.has(code);
        const countryLabel = `${countryName(code)} · ${code}`;
        return `<section class="country-access-row"><label class="country-access-check"><input type="checkbox" data-access-country="${code}" ${enabled ? 'checked' : ''} ${home || foreignReadOnly || !departments.length ? 'disabled' : ''}> <strong>${esc(countryLabel)}</strong></label><select class="select" data-access-department="${code}" ${!enabled || home || foreignReadOnly || !departments.length ? 'disabled' : ''}>${departments.length ? departments.map(department => `<option value="${esc(department.id)}" ${department.id === selected ? 'selected' : ''}>${esc(localName(department.name_zh))}</option>`).join('') : `<option value="">${esc(t('countryAccessNoDepartment'))}</option>`}</select><label class="country-access-role">${txt('role')}<select class="select" data-access-role="${code}" ${!enabled || home || foreignReadOnly ? 'disabled' : ''}>${['operator','supervisor'].map(role => `<option value="${role}" ${role === countryRole ? 'selected' : ''}>${txt(role)}</option>`).join('')}</select></label></section>`;
      }).join('')}</div><p id="countryAccessStatus" role="status"></p>`;
      const modal = dialog('countryAccessDialog', `${t('countryAccessTitle')} · ${esc(result.account.account_code || '')}`, body, button('close', 'id="countryAccessCancel"') + button('save', 'id="countryAccessSave"', 'primary'));
      modal.querySelectorAll('[data-access-country]').forEach(toggle => {
        toggle.onchange = () => {
          const select = modal.querySelector(`[data-access-department="${toggle.dataset.accessCountry}"]`);
          if (select) select.disabled = !toggle.checked;
          const role = modal.querySelector(`[data-access-role="${toggle.dataset.accessCountry}"]`);
          if (role) role.disabled = !toggle.checked;
        };
      });
      modal.querySelector('#countryAccessCancel').onclick = () => modal.remove();
      modal.querySelector('#countryAccessSave').onclick = async event => {
        const save = event.currentTarget, status = modal.querySelector('#countryAccessStatus');
        const selected = countryCodes.filter(code => (!localTest||result.manageable_countries?.includes(code))&&modal.querySelector(`[data-access-country="${code}"]`)?.checked).map(code => ({ country_code: code, department_id: modal.querySelector(`[data-access-department="${code}"]`)?.value || '', role: modal.querySelector(`[data-access-role="${code}"]`)?.value || 'operator' }));
        if (selected.some(grant => !grant.department_id)) { status.textContent = t('countryAccessNeedDepartment'); return; }
        save.disabled = true;
        try {
          await api({ action: 'admin_account_country_access_set', id: accountId, grants: selected, ...(localTest?{revision:result.account.revision}:{}) });
          modal.remove();
          toast('countryAccessSaved');
        } catch {
          status.textContent = t('countryAccessFailed');
          save.disabled = false;
        }
      };
    } catch {
      toast('error');
    }
  }

  if(localTest){window.openLocalCountryAccess=openCountryAccess;return;}
  const originalRenderSettings = renderSettings;
  renderSettings = async function () {
    await originalRenderSettings();
    if (profile?.role !== 'admin' || !['settings', 'accounts'].includes(view)) return;
    try {
      const result = await api({ action: 'admin_accounts' });
      const byId = new Map((result.accounts || []).map(account => [account.id, account]));
      for (const editButton of $$('[data-account]')) {
        const account = byId.get(editButton.dataset.account);
        if (!account || account.role === 'admin' || editButton.parentElement.querySelector('[data-country-access]')) continue;
        editButton.insertAdjacentHTML('afterend', button('shareCountries', `data-country-access="${esc(account.id)}"`));
      }
      $$('[data-country-access]').forEach(buttonElement => buttonElement.onclick = () => openCountryAccess(buttonElement.dataset.countryAccess));
      const notice = $('#content .notice');
      if (notice && !$('#countryAccessNote')) notice.insertAdjacentHTML('afterend', `<p class="notice" id="countryAccessNote">${txt('countryAccessHelp')}</p>`);
    } catch {
      // Keep the existing account-management view available if sharing details cannot load.
    }
  };

  const originalRenderCheck = renderCheck;
  renderCheck = function () {
    originalRenderCheck();
    const quick = $('#quickPass');
    if (!canManage()) { quick?.remove(); return; }
    if (quick) {
      const managerQuick = quick.cloneNode(true);
      quick.replaceWith(managerQuick);
      managerQuick.onclick = () => {
        check.quickComplete = true;
        check.answers.forEach(answer => { answer.value = 'normal'; });
        $$('#check [data-answer]').forEach(choice => {
          choice.classList.toggle('selected', choice.dataset.value === 'normal');
          choice.setAttribute('aria-pressed', String(choice.dataset.value === 'normal'));
        });
      };
    }
    $$('#check [data-answer]').forEach(choice => {
      const original = choice.onclick;
      choice.onclick = event => { check.quickComplete = false; original?.(event); };
    });
  };

  const originalSaveCheck = saveCheck;
  saveCheck = async function (draft) {
    const originalApi = api;
    api = payload => originalApi(payload.action === 'record_save'
      ? { ...payload, quick_complete: !draft && check?.quickComplete === true }
      : payload);
    try { return await originalSaveCheck(draft); }
    finally { api = originalApi; }
  };
})();
