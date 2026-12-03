(() => {
    const words={
        changeLocalPassword:['變更我的密碼','Change my password','Cambiar mi contraseña','Đổi mật khẩu của tôi'],
        currentLocalPassword:['目前密碼','Current password','Contraseña actual','Mật khẩu hiện tại'],
        temporaryLocalPassword:['首次登入或重設後，必須先變更暫時密碼才能使用系統。','Change the temporary password before using the system.','Cambie la contraseña temporal antes de usar el sistema.','Đổi mật khẩu tạm thời trước khi dùng hệ thống.'],
        localPasswordInvalid:['目前密碼不正確，或新密碼未符合要求。','The current password is incorrect, or the new password does not meet the requirements.','La contraseña actual no es correcta o la nueva no cumple los requisitos.','Mật khẩu hiện tại sai hoặc mật khẩu mới không đạt yêu cầu.'],
        localPasswordSaved:['新密碼已儲存，請重新登入。','New password saved. Sign in again.','Contraseña nueva guardada. Inicie sesión de nuevo.','Đã lưu mật khẩu mới. Vui lòng đăng nhập lại.'],
        localCountryAdmin:['不限部門（國別管理員）','No department restriction (country administrator)','Sin restricción de departamento (administrador de país)','Không giới hạn bộ phận (quản trị viên quốc gia)'],
        localAccountConflict:['帳號已被更新，請重新載入後再修改。','This account has changed. Reload before editing.','Esta cuenta cambió. Recargue antes de editar.','Tài khoản đã thay đổi. Hãy tải lại trước khi sửa.'],
        localAddAccountDepartment:['新增部門','Add department','Añadir departamento','Thêm bộ phận'],
        localDepartmentName:['部門名稱（必填）','Department name (required)','Nombre del departamento (obligatorio)','Tên bộ phận (bắt buộc)'],
        localDepartmentCreated:['部門已新增並選取；帳號尚未儲存。','Department created and selected. The account has not been saved.','Departamento creado y seleccionado. La cuenta aún no se guardó.','Đã thêm và chọn bộ phận. Tài khoản chưa được lưu.'],
        localDuplicateDepartment:['部門已存在。請選取現有部門；停用部門請至部門設定啟用。','This department already exists. Select it, or enable it in department settings if inactive.','Este departamento ya existe. Selecciónelo o actívelo en la configuración si está inactivo.','Bộ phận đã tồn tại. Hãy chọn hoặc bật lại trong cài đặt nếu đã tắt.'],
        localDepartmentNameInvalid:['請輸入有效的部門名稱（最多 100 字，不含 < 或 >）。','Enter a valid department name (up to 100 characters, without < or >).','Ingrese un nombre válido (hasta 100 caracteres, sin < ni >).','Nhập tên hợp lệ (tối đa 100 ký tự, không có < hoặc >).'],
        localDuplicateAccount:['此帳號已存在。','This account already exists.','Esta cuenta ya existe.','Tài khoản này đã tồn tại.'],
        passwordRule:['新密碼至少 15 個字元、最多 72 個 UTF-8 位元組。','Use at least 15 characters and at most 72 UTF-8 bytes.','Use al menos 15 caracteres y como máximo 72 bytes UTF-8.','Dùng ít nhất 15 ký tự và tối đa 72 byte UTF-8.']
    };
    for(const [key,values] of Object.entries(words))translations[key]=Object.fromEntries(['zh','en','es','vi'].map((l,i)=>[l,values[i]]));
    window.validLocalPassword=value=>[...value].length>=15&&new TextEncoder().encode(value).length<=72&&!value.includes('\0');
    window.openOwnLocalPasswordChange=(token)=>{
        const m=dialog('localPasswordChange',t('changeLocalPassword'),`<form id="localPasswordForm" method="post" action="/api" aria-label="${esc(t('changeLocalPassword'))}">${token?`<p class="notice">${txt('temporaryLocalPassword')}</p>`:''}<p>${txt('passwordRule')}</p><label>${txt('currentLocalPassword')}<input class="select" name="current_password" type="password" autocomplete="current-password" required></label><label>${txt('newPassword')}<input class="select" name="new_password" type="password" autocomplete="new-password" required></label><p role="status" id="localPasswordStatus"></p><button class="btn primary" type="submit">${txt('save')}</button></form>`);
        const form=m.querySelector('form'),status=m.querySelector('[role=status]'),submit=form.querySelector('button');
        if(token)m.querySelector('.x').onclick=()=>{m.remove();showLogin();};
        form.onsubmit=async e=>{
            e.preventDefault();
            const fields=new FormData(form),body={action:'change_password',current_password:fields.get('current_password'),new_password:fields.get('new_password')};
            if(!window.validLocalPassword(body.new_password)||body.new_password===body.current_password){status.textContent=t('localPasswordInvalid');return;}
            submit.disabled=true;
            try{
                if(token){
                    const r=await fetch('/api',{method:'POST',headers:{'Content-Type':'application/json',Authorization:'Bearer '+token},body:JSON.stringify(body)});
                    if(!r.ok)throw Error((await r.json()).error);
                }else await api(body);
                m.remove();logout();showLogin();toast('localPasswordSaved');
            }catch(err){status.textContent=t(err.message==='invalid_password'?'localPasswordInvalid':err.message==='session_expired'?'passwordSignInAgain':'error');}
            finally {submit.disabled=false;}
        };
    };
    window.localAccountEditor=(row,depts)=>{
        const own=row?.id===profile.account_id;
        const owner=profile.account_id,country=profile.country_code;
        const active=()=>m.isConnected&&view==='accounts'&&profile?.account_id===owner&&profile?.country_code===country;
        const createDepartment=own?'':`<details id="accountAddDepartment"><summary id="accountAddDepartmentTitle">${txt('localAddAccountDepartment')}</summary><form id="accountDepartmentForm" method="post" action="/api" aria-labelledby="accountAddDepartmentTitle"><label for="newAccountDepartmentName">${txt('localDepartmentName')}</label><input id="newAccountDepartmentName" class="select" name="department_name" maxlength="100" required aria-describedby="accountDepartmentStatus"> ${button('localAddAccountDepartment','type="submit" id="saveAccountDepartment"')}<p id="accountDepartmentStatus" role="status"></p></form></details>`;
        const inactiveDepartment=row?.department_id&&!depts.some(d=>d.id===row.department_id);
        const m=dialog('accountEditor',t(row?'edit':'newAccount'),`<form id="localAccountForm" method="post" action="/api" aria-label="${esc(t(row?'edit':'newAccount'))}"><div class="editor-fields">${row?'':`<label>${txt('account')}<input id="accountCode" name="account_code" class="select" autocomplete="username" spellcheck="false" autocorrect="off" autocapitalize="none" required pattern="[A-Za-z0-9_\\-]{3,40}"></label>`}<label>${txt('fullName')}<input id="accountName" name="full_name" class="select" maxlength="100" autocomplete="name" value="${esc(row?.full_name||'')}"></label>${row?'':`<label>${txt('newPassword')}<input name="password" type="password" id="accountPassword" class="select" autocomplete="new-password" required aria-describedby="newAccountRule"></label><p id="newAccountRule">${txt('passwordRule')}</p>`}<label>${txt('department')}<select id="accountDept" name="department_id" class="select" ${own?'disabled':''}><option value="">${esc(t('localCountryAdmin'))}</option>${inactiveDepartment?`<option value="${esc(row.department_id)}" selected>${esc(row.departments?.name_zh||row.department_id)}</option>`:''}${depts.map(d=>`<option value="${esc(d.id)}" ${d.id===row?.department_id?'selected':''}>${esc(localName(d.name_zh))}</option>`).join('')}</select></label><label>${txt('role')}<select name="role" id="accountRole" class="select" ${own?'disabled':''}>${['operator','supervisor','admin'].map(role=>`<option value="${role}" ${row?.role===role?'selected':''}>${txt(role)}</option>`).join('')}</select></label>${row?`<label><input name="is_active" type="checkbox" ${row.is_active?'checked':''} ${own?'disabled':''}> ${txt('active')}</label>`:''}</div><p id="localAccountStatus" role="status"></p><button class="btn primary" id="saveAccount" type="submit">${txt('save')}</button></form>${createDepartment}`);
        const form=m.querySelector('#localAccountForm'),status=m.querySelector('#localAccountStatus'),submit=m.querySelector('#saveAccount');
        const role=form.elements.namedItem('role'),dept=form.elements.namedItem('department_id');
        function syncDepartment(){const admin=role.value==='admin';dept.required=!admin;dept.options[0].textContent=t(admin?'localCountryAdmin':'unassigned');}
        syncDepartment();role.onchange=syncDepartment;
        const departmentForm=m.querySelector('#accountDepartmentForm');
        const departmentSubmit=m.querySelector('#saveAccountDepartment');
        if(departmentForm){
            const name=departmentForm.elements.namedItem('department_name'), message=m.querySelector('#accountDepartmentStatus');
            name.oninput=()=>{name.removeAttribute('aria-invalid');message.textContent='';};
            departmentForm.onsubmit=async e=>{
                e.preventDefault();if(!active()||submit.disabled||departmentSubmit.disabled)return;
                const zh=name.value.trim();
                if(!zh||/[<>]/.test(zh)){name.setAttribute('aria-invalid','true');message.textContent=t('localDepartmentNameInvalid');name.focus();return;}
                submit.disabled=departmentSubmit.disabled=true;message.textContent=t('loading');
                try{
                    const result=await api({action:'manufacturing_department_create',country_code:country,names:{zh}});
                    if(!active())return;
                    const saved=result.department;
                    if(!saved?.id||!saved.name_zh||saved.id!==result.id)throw Error('invalid_department_response');
                    dept.add(new Option(localName(saved.name_zh),saved.id, false,true));
                    name.value='';message.textContent=t('localDepartmentCreated');
                }catch(err){
                    if(!active())return;
                    const key={duplicate_department:'localDuplicateDepartment',invalid_name:'localDepartmentNameInvalid'}[err.message];
                    if(key){name.setAttribute('aria-invalid','true');name.focus();}
                    message.textContent=t(key||'error');
                }finally{submit.disabled=departmentSubmit.disabled=false;}
            };
        }
        form.onsubmit=async e=>{
            e.preventDefault();if(!active()||submit.disabled)return;
            const f=new FormData(form),body={action:row?'admin_account_update':'admin_account_create',full_name:f.get('full_name')};
            if(row)Object.assign(body,{id:row.id,revision:row.revision});
            if(!own){if(!row||role.value!==row.role)body.role=role.value;if(!row||dept.value!==(row.department_id||''))body.department_id=dept.value;if(row)body.is_active=f.has('is_active');}
            if(!row){body.account_code=f.get('account_code');body.password=f.get('password');if(!window.validLocalPassword(body.password)){status.textContent=t('passwordRule');return;}}
            submit.disabled=true;if(departmentSubmit)departmentSubmit.disabled=true;
            try{await api(body);if(!active())return;m.remove();if(own){logout();showLogin();toast('passwordSignInAgain');}else {void renderSettings();toast('saved');}}
            catch(err){if(active())status.textContent=t(err.message==='record_changed'?'localAccountConflict':err.message==='duplicate_account'?'localDuplicateAccount':err.message==='invalid_password'?'passwordRule':'error');}
            finally{submit.disabled=false;if(departmentSubmit)departmentSubmit.disabled=false;}
        };
    };
})();
