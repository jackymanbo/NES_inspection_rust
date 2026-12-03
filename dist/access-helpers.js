function accessCan(dept,resource,action='view'){
 if(localTest&&resource==='daily'&&action==='approve')return !!data.daily_permissions?.[dept]?.approve;
 if(localTest&&resource==='maintenance')return !!data.maintenance_permissions?.[dept]?.[action];
 if(profile?.role==='admin')return true;
 if(!data.access?.managed)return dept===profile?.department_id;
 return data.access.grants.some(g=>g.department_id===dept&&g.resource===resource&&g.actions.includes(action));
}
function accessAny(resource,action='view'){if(localTest&&resource==='maintenance')return Object.values(data.maintenance_permissions||{}).some(p=>p[action]);return profile?.role==='admin'||(!data.access?.managed?!!profile:data.access.grants.some(g=>g.resource===resource&&g.actions.includes(action)));}
function accessDepartment(id,resource){return profile?.role==='admin'||(data.access?.managed?accessCan(id,resource):id===profile?.department_id);}
function accessFormEditable(f){const resource=f.kind==='maintenance'?'maintenance_settings':'daily_settings';return profile?.role==='admin'||data.departments.some(d=>d.name_zh===f.department&&(localTest?catalogCan(d.id,resource,'edit'):accessCan(d.id,resource,'edit')));}
