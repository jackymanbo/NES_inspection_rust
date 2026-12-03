(() => {
    const datePart = (part,parts) => parts.find(p=>p.type===part).value;
    function day() {
        const parts=new Intl.DateTimeFormat('en-CA',{timeZone:data.calendar?.timezone||'Asia/Taipei',year:'numeric',month:'2-digit',day:'2-digit'}).formatToParts(new Date());
        return ['year','month','day'].map(part=>datePart(part,parts)).join('-');
    }
    function can(dept, resource, action='view') {
        switch(resource) {
            case 'daily': return (action==='view'&&!data.access_managed&&data.departments.some(d=>d.id===dept)) || data.daily_permissions?.[dept]?.[action]===true;
            case 'fire_daily': return (action==='view'||['admin','supervisor'].includes(profile?.role))&&data.fire_permissions?.[dept]?.[action]===true;
            case 'cadre': return data.cadre_permissions?.[dept]?.cadre?.[action]===true;
            case 'environment': return data.environment_permissions?.[dept]?.environment?.[action]===true;
            case 'scale': return data.scale_permissions?.[dept]?.[action]===true;
            case 'maintenance': return data.maintenance_permissions?.[dept]?.[action]===true;
            case 'crane_daily': case 'crane_monthly': return data.crane_permissions?.[dept]?.[resource]?.[action]===true;
            default: return false;
        }
    }
    function request(body) {
        const action=body.action==='calendar_get'?'calendar_status':body.action;
        const scoped=action==='fire_attachment_dashboard_list'?{dashboard_scoped:true}:{};
        return api({...body,...scoped,action,country_code:profile?.country_code});
    }
    function external(service,body) {
        const routes={'department-settings-api':'dashboard_plants','environment-weekly-api':'environment_weekly','scale-checklist-api':'scale_get'};
        const action=routes[service];
        return action?request({...body,action}):Promise.reject(Error('unsupported_dashboard_action'));
    }
    window.localDashboard={day,can,request,external};
})();
