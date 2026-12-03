# 離線匯入舊站表單、設備目錄與帳號

`import-legacy-forms` 以離線方式寫入 QR18-03 設備日檢、QR18-04 年度保養、QR18-13 幹部日／月表、QR17-01 環境點檢、HR07-10／QR18-05 起重機日／月檢、QR705-01 磅秤、消防日常表、附件 2 與附件 3，以及廢料月單與共用報價。只對隔離的本機資料目錄執行。它不連線。它會先建立匯出中收錄的設備目錄、日檢與保養表單及指派。若有提供帳號、權限或管理設定，也會先匯入，再匯入歷史表單；設備日檢的內嵌 PNG／JPEG／WebP 照片存到主機 `photos/`。其他來源表會在 `not_imported_tables` 列出，**不會**被當成已匯入。

## 準備輸入

1. 先用此版 Windows 封裝啟動隔離資料目錄一次，再停止服務。這會建立或升級 schema 28。可先用 `backup` 將整組資料備份。
2. 為每一國準備一份 UTF-8 JSON，沿用舊站的 `country_code`、`exported_at`、`tables` 結構。舊站的一般 JSON 可提供 `departments`、`equipment_groups`、`equipments`、`inspection_forms`、`equipment_form_assignments`。舊站一般下載可含 `inspection_records` 和 `maintenance_records`，但不含磅秤與消防的三張來源資料表，須使用經授權取得的離線補充副本，或先用合成資料驗證，不要用空表代替未取得的資料。
3. 準備 `mapping.json`。歷史紀錄可引用此次或先前已匯入的帳號，不必另填對照。若引用既有本機帳號，請明列舊 ID 與本機登入代號。與匯出一起匯入的部門、群組、設備及表單會沿用原 UUID；同批或先前匯入的資料不必再手動填映射。若要連到已存在但非由這支工具匯入的項目，請在映射檔明列來源與本機 ID，並省略對應的舊目錄列；匯入不會合併或改寫既有目錄。先核對帳號、設備與表單是否為同一對象。可映射至已停用帳號。這種歷史連結只供辨識填報人或簽核人，不會啟用既有帳號或修改其權限。

   ```json
   {
     "country_code": "TW",
     "departments": { "舊部門 ID": "既有本機部門 ID" },
     "groups": { "舊群組 ID": "既有本機群組 ID" },
     "accounts": { "舊帳號 ID": "既有本機帳號代號" },
     "account_codes": { "另一本次新匯入帳號 ID": "legacy_qa" },
     "equipment": { "舊設備 ID": "既有本機設備 ID" },
     "forms": { "舊日檢或保養表 ID": "既有本機同種類表 ID" }
   }
   ```

## 先演練，再寫入

```powershell
.\inspection-local.exe import-legacy-forms check C:\Test\isolated C:\Migration\TW-supplement.json C:\Migration\mapping.json
.\inspection-local.exe import-legacy-forms apply C:\Test\isolated C:\Migration\TW-supplement.json C:\Migration\mapping.json
```

`check` 使用與 `apply` 相同的交易驗證流程，但最後回滾。檢查各表的 `new`、`already_imported` 及 `not_imported_tables`。`apply` 只有整批成功才寫入。重送相同的來源列與映射不會重複新增；若舊列內容或映射改變，或目的地已有同鍵紀錄，整批拒絕，既有資料不變。

重新啟動後，逐表抽查日期、磅秤讀值、消防簽核人、簽章、處置與確認時間。部門與帳號參照以映射轉換，消防原紀錄 ID、簽核欄位與時間字串保留。來源列與原 JSON 的 SHA-256 記在 `legacy_import_rows`。保留受控的原檔及映射，以便後續對帳。設備日檢保留原 ID、實際檢查日、填報時間、補登原因、簽核及每題當時的題目和答案；歷史題目另存為非現行版本。這些草稿只能在現行題目與歷史題目相符時沿用至新填報。舊站日檢和年度保養資料未獨立保存紀錄部門。本機匯入時以設備映射的部門保存歸屬，不從填報者或簽核者推測調撥前的部門。如果來源曾調撥且你無法確認舊單可見範圍，先在隔離資料目錄對帳，不要把匯入結果當成正式授權。它不從網路抓照片；不支援的照片表示法會整批拒絕。日檢與保養指派都會驗證設備及表單屬於同國，且表單種類相符；留存原指派人 ID 與時間作對帳。保養歷史保留項目版本、週期、排程、完成日期與確認資訊。先在年度保養看板選年份，再開啟保養紀錄查詢。舊版題目不同於現行題目時，舊紀錄可查閱，但不會算成現行項目已執行。QR158-03 換油使用同一批 `maintenance_records`，由表單及指派識別，不需要杜撰一張獨立舊表。

## 匯入帳號及權限

1. 準備不含密碼、密碼雜湊、權杖或登入工作階段的 `operator_accounts`。帳號只在原屬國提供一次。代號與本機帳號撞名（不分大小寫）時，請用 `account_codes` 設定新代號，或只用 `accounts` 連結歷史並省略該帳號列。
2. 若有跨國授權，先匯入帳號的原屬國，再將 `operator_account_country_access` 按授權目的國匯入。各國的 `access_groups`、`account_access_policies`、`access_group_members` 隨該國匯入；群組成員須能對應同國群組及原管理式政策。匯入不會把群組或國別授權追加到既有本機帳號。缺少明確舊政策的新主管，初始沒有群組授權。
3. 比對原帳號啟停狀態與各國角色、部門、群組。所有新匯入帳號一律先停用；來源啟停狀態保存在匯入明細。只在確認權限後，由原屬國的本機管理員為需要開通者設定暫時密碼並啟用。首次登入只能換密碼，完成後要重新登入。原先停用的帳號維持停用。

相同來源重跑不會覆蓋現有密碼、啟停狀態或權限。若還需要補入尚未匯入的授權，必須先停用該匯入帳號；工具不會覆寫已在本機修改的權限政策。

## 匯入選單設定

每國可提供一筆 `navigation_settings`，保留舊選單名稱、顯示、順序、群組、版本與修改時間。舊設定未收錄的本機選單會補上預設項目；有空間時增補工安群組。如已達八組上限，新項目中原屬缺少群組者放到「現場作業」。來源若隱藏「設備看板」或「選單設定」，匯入會拒絕；兩項在本機必須可見。選單顯示不授予任何資料權限。目的國已有本機設定時不會被覆寫；相同來源重跑也不會復原之後的本機修改。

## 匯入公司行事曆與自動停用紀錄

每國必須同時提供一筆 `company_calendars`、`company_calendar_days` 與 `calendar_auto_stops` 兩個陣列。確認來源確實沒有資料時才用空陣列；不能把缺表當成空表。停止本機服務後先跑 `check`。可同批匯入日檢與設備目錄；若設備已存在，請提供映射或先匯入目錄。已有本機編輯、行事曆日期或自動停用紀錄的目的國不會被覆寫。

匯入保留休假、補班、時區、生效日、舊版本，以及自動停用的原截止時間、建立時間、撤銷原因和時間。撤銷的停用仍留在 SQLite 歷史，但不顯示為看板停用。未撤銷的舊標記若和當天人工點檢矛盾，整批拒絕。用 `exported_at` 作為匯出快照截止點：本機排程只補算截止點之後才到期的標記，不用目前的設備指派補造舊歷史。

## 匯入製造廠區

以國別提供 `manufacturing_plants` 補充表。先匯入或對應該國部門。匯入保留廠區代號、多語名稱、範圍、部門順序、啟停及版本。若來源代號與本機安裝預設相同，且該預設沒有被修改或匯入過，工具保留本機廠區 ID、套用來源資料，並在匯入明細保留來源 UUID。其他同代號廠區不會被覆寫。來源沒有列出的本機廠區不會被刪除。

## 封存舊操作稽核與匯入紀錄

匯出有收錄 `audit_logs`、`import_jobs` 時，離線匯入會把這兩張表存為唯讀舊站封存。保留來源 ID、原時間、來源帳號、操作內容、原檔名及列處理結果。有映射或已匯入的帳號另記本機登入代號；缺少對應時只留來源 ID，不替它指定本機操作者。封存不會重做舊操作，不會重跑舊匯入，也不會混入本機即時稽核。

送入工具前，先移除憑證及仍可使用的簽名網址。偵測到常見憑證欄位或簽名網址時工具會拒絕整批；這項檢查不能代替來源檔的人工檢核。若封存快照含 `data:image/`，只將該值替換為 `null`，並保留省略張數；真正的表單照片仍走既有照片匯入，不把稽核快照當作照片庫。封存隨 SQLite 備份與還原。管理員可透過同國的 `admin_legacy_history` 本機 API 逐頁讀取（`table` 是上述其一，`after` 用前頁 `next_cursor`）；管理員也可從「資料匯出」選擇這兩張表下載。

## 封存舊版獨立預防保養計畫與紀錄

提供同一國別的 `preventive_maintenance_plans` 和 `preventive_maintenance_records`。工具保留舊表 JSON、來源 ID，以及紀錄對計畫的 `plan_id`。可一起提供，也可先匯入計畫；紀錄找不到同國計畫時整批不寫。舊設備、部門來源 ID 原樣保留，不自動配對到現行設備或建立工單。先用 `check` 演練，再用 `apply` 寫入；同一副本重跑不重複寫入。

這兩張表是唯讀封存，不會混入現行年度保養與換油。整國管理員可從「資料匯出」選擇個別資料表；封存也會納入 SQLite 備份與還原。若來源含憑證、簽名網址或內嵌照片，工具拒絕，不會靜默捨棄照片。正式來源尚未取得，請保留原資料與照片副本，不要把封存當成正式切換驗收。

## 匯入舊站的外部表單參考照片

日檢、保養、起重機月檢與環境配置圖共用 `inspection_reference_photos` 索引。準備經授權的照片副本，保留索引中的 `object_path` 相對路徑。輸入 JSON 可與表單、紀錄同批提供，也可在它們已匯入後單獨提供索引。須先匯入原上傳帳號，或將其連結至 `mapping.json` 中的既有本機帳號。先預檢並演練：

```powershell
.\inspection-local.exe preflight-legacy C:\Migration\TW.json C:\Migration\photo-objects
.\inspection-local.exe import-legacy-forms check C:\Test\isolated C:\Migration\TW.json C:\Migration\mapping.json C:\Migration\photo-objects
.\inspection-local.exe import-legacy-forms apply C:\Test\isolated C:\Migration\TW.json C:\Migration\mapping.json C:\Migration\photo-objects
```

已被支援表單的範本或歷史紀錄引用的照片，會驗證路徑、大小與檔頭，再寫入私有 `photos/`。原照片 ID 不變，同一照片可由多張有權限的表單引用。索引未收錄的表單照片會列在 `missing_form_photo_ids`；有索引且應匯入、但照片檔缺失或不符時，整批中止。`deferred_not_linked_to_form` 是目前未被任何已支援範本或已匯入歷史紀錄引用的索引筆數，尚未匯入。不要因這些筆數被列出，就把相應的照片副本刪除。

## 匯入幹部月範本與日紀錄

舊匯出的 `cadre_month_templates` 是部門按月設定，`cadre_daily_records` 是單日紀錄。可一起提供，也可在同一部門已對應後分批匯入。單日紀錄需有自己的 `template_snapshot`；缺少快照或答案數量不符時，整批中止，不以現行題目代替。匯入會保留確認時間、主管姓名、修正後結果及各題備註。

## 匯入環境配置圖與起重機日／月檢

- 環境點檢可讀 `environment_defaults`、`environment_sources`、`environment_templates`、`environment_records`。匯入需同時提供檢查紀錄引用的版面，或先匯入版面；不能用別部門的版面補空。舊站只記版面鍵時，本機會保存此次授權匯出的對應版面，不宣稱它是比匯出更早且未提供的版本。圖片 ID 維持不變，現行圖與歷史圖分開驗證權限。
- 起重機可讀 `crane_monthly_templates` 與 `crane_inspection_records`（日檢、月檢同表）。歷史月檢需有自身快照；日檢保留原六項及處置。現行月檢範本的部門必須與設備目前部門相符。匯入歷史日檢或月檢時，工具依來源紀錄的 `department_id` 保存歸屬，即使它與設備目前部門不同。設備與歷史部門都必須能對應到同一來源國別。匯入不會變更設備目前部門，也不會把舊單或照片授權給新部門。舊檢查人、領班、主管、簽核日期與設備快照會保留。

## 匯入廢料月單、報價與原編號

- `scrap_months` 除主部門月單外，也保留舊合併部門的原始封存單據。合併關係來自 `scrap_department_merges`；不會把封存單據重新變成可操作的現行單據。
- 有明細的月單請提供相應的 `scrap_detail_numbers`、`scrap_detail_counters`，或先匯入這些資料。編號與明細鍵必須相符。後續新增編號會高於已使用最大號及舊計數器，不會重用已刪除的號碼。
- 共用報價以國別、月份、幣別重組 `scrap_quote_versions`、`scrap_shared_quotes`、`scrap_quote_sheets`。這三張補充表須一起提供，已確認沒有資料時才使用 `[]`。同一月份不同幣別各自保留價格、表頭及版本；`scrap_quote_scopes` 回報的是月份與幣別組數，不是原始列數。一般舊站匯出的 `scrap_months` 不包含上述補充表。
