WITH form_departments(form_id, department_id) AS (
  SELECT a.form_id, e.department_id FROM assignments a JOIN equipment e ON e.id=a.equipment_id AND e.country_id=a.country_id WHERE a.country_id=?1
  UNION SELECT v.form_id, d.id FROM form_versions v JOIN forms f ON f.id=v.form_id JOIN departments d ON d.country_id=f.country_id AND json_extract(d.body,'$.name_zh')=json_extract(v.body,'$.department') WHERE f.country_id=?1
  UNION SELECT r.form_id,r.owning_department_id FROM records r WHERE r.country_id=?1
  UNION SELECT r.form_id,r.owning_department_id FROM maintenance_records r WHERE r.country_id=?1
), refs(id, department_id) AS (
  SELECT p.id, d.department_id FROM form_reference_photos p JOIN form_departments d ON d.form_id=p.form_id WHERE p.country_id=?1
  UNION ALL SELECT p.id,e.department_id FROM crane_photos p JOIN equipment e ON e.id=p.equipment_id AND e.country_id=p.country_id WHERE p.country_id=?1
  UNION ALL SELECT id,department_id FROM environment_photos WHERE country_id=?1
  UNION ALL SELECT CASE WHEN i.type='object' THEN json_extract(i.value,'$.reference_photo_id') END,d.department_id FROM form_versions v JOIN form_departments d ON d.form_id=v.form_id JOIN json_each(v.body,'$.items') i
  UNION ALL SELECT json_extract(a.item,'$.reference_photo_id'),r.owning_department_id FROM records r JOIN record_answers a ON a.record_id=r.id WHERE r.country_id=?1
  UNION ALL SELECT CASE WHEN i.type='object' THEN json_extract(i.value,'$.item.reference_photo_id') END,r.owning_department_id FROM maintenance_records r JOIN json_each(r.payload,'$.rows') i WHERE r.country_id=?1
  UNION ALL SELECT json_extract(payload,'$.map_photo_id'),department_id FROM environment_templates WHERE country_id=?1
  UNION ALL SELECT json_extract(payload,'$.map_photo_id'),department_id FROM environment_records WHERE country_id=?1
  UNION ALL SELECT CASE WHEN i.type='object' THEN json_extract(i.value,'$.reference_photo_id') END,e.department_id FROM crane_templates t JOIN equipment e ON e.id=t.equipment_id AND e.country_id=t.country_id JOIN json_each(t.items) i WHERE t.country_id=?1
  UNION ALL SELECT CASE WHEN i.type='object' THEN json_extract(i.value,'$.reference_photo_id') END,r.department_id FROM crane_records r JOIN json_each(r.payload,'$.template_snapshot') i WHERE r.country_id=?1 AND r.kind='monthly'
), links AS (SELECT DISTINCT id, department_id FROM refs WHERE typeof(id)='text'),
assets(kind,id,mime,original_name,created_at,size_bytes,sha256) AS (
  SELECT 'form',id,mime,NULL,created_at,NULL,NULL FROM form_reference_photos WHERE country_id=?1
  UNION ALL SELECT 'crane',id,mime,NULL,NULL,NULL,NULL FROM crane_photos WHERE country_id=?1
  UNION ALL SELECT 'environment',id,mime,NULL,NULL,NULL,NULL FROM environment_photos WHERE country_id=?1
  UNION ALL SELECT 'legacy-form',id,mime,original_name,created_at,size_bytes,sha256 FROM legacy_form_photo_objects WHERE country_id=?1
)
SELECT a.*, (SELECT json_group_array(department_id) FROM (SELECT department_id FROM links WHERE id=a.id ORDER BY department_id))
FROM assets a
WHERE ?2='' OR (?2='__unassigned__' AND NOT EXISTS(SELECT 1 FROM links WHERE id=a.id)) OR EXISTS(SELECT 1 FROM links WHERE id=a.id AND department_id=?2)
ORDER BY kind,id LIMIT ?3;
