# 共用作業 Rust／SQLite 移轉矩陣

本表是[整體移轉計畫](rust-sqlite-goal.md)的共用作業分表。舊版證據以 `eef0c1a` 所在工作樹的 [dist/index.html](../dist/index.html) 載入清單、前端呼叫、TypeScript 處理器與 SQL 為準。本表原為靜態盤點；已驗證的後續進度另標於各列及[總移轉矩陣](migration-matrix.md)。**部分**表示本機程式碼已有一段流程或資料結構；**缺**表示未找到對應的本機操作路徑。兩者都不是驗收通過。盤點與後續驗證均未連線正式環境。

## 共用管理與權限

| ID／流程 | 舊版來源、權限與副作用 | Rust／SQLite 現況 | 驗收條件 |
| --- | --- | --- | --- |
| C01 登入、帳號與國別共用 | [accounts.js](../dist/accounts.js)、[countries.js](../dist/countries.js)、[country-account-sharing.js](../dist/country-account-sharing.js) → [backend.ts](../backend/backend.ts) 的 `login`、`session`、`admin_account_*`。管理員管帳號與國別授權；共用維持主國別角色及部門，授權國別各有角色和部門。`validAccountSession` 以啟用狀態及 `auth_version` 驗證；重設由 [account-security.ts](../backend/account-security.ts) 與 [account-passwords.sql](../account-passwords.sql) 處理。 | **本機帳號管理已移植並驗證**。SQLite schema 19 接上原帳號、重設密碼及跨國共用畫面。新建／重設後的暫時密碼必須先變更；受限 token 不能讀工作區或照片。各國角色及部門獨立，更新授權、停用或換密碼會撤銷舊工作階段。Windows Release 已用合成帳號測國別切換、直接 API、修訂衝突、停用復原、重啟及密碼不出現在稽核；舊帳密雜湊相容與正式歷史資料匯入仍未驗。v47 補回帳號編輯器內新增與選取同國部門，成功不會提前儲存帳號，也不會自動啟用同名的停用部門，見 [v47 驗收](release-acceptance-v47.md)。 | 用同一帳號切換兩個有授權的國別，拒絕第三國。停用或重設後，舊 token 無效。依 [ADR 0006](adr/0006-account-migration.md) 僅以合成匯出驗證雜湊相容或安全重設，移轉後重登。 |
| C02 權限群組、跨部門簽核與工作區 | [access-management.js](../dist/access-management.js)、[access-enforcement.js](../dist/access-enforcement.js) → [access-control.ts](../backend/access-control.ts) 的 `loadAccess`、`authorizeAccess`、`accessAdministration` 及 [access-control.sql](../access-control.sql)；[backend.ts](../backend/backend.ts) 的 `workspace` 搭配 [country-scope.ts](../backend/country-scope.ts)。區分本部門、群組授權及全國別主管；相關資源的 `view` 是群組動作先決條件。跨部門能看或簽核，不等於能填寫或編輯。 | **原權限群組管理已移植；逐表授權驗收仍為部分**。SQLite schema 20 按國別、部門、資源、動作合併啟用群組；工作區、日檢紀錄與照片先篩選。已用 Release／Chrome 驗證原編輯器、跨部門查看與簽核、無代填或回寫、群組停用立即影響在線請求、舊版次與成員阻擋刪除。專項共用後端權限判定；QR18-13 已補驗唯讀、只編修及編修＋核准。另有跨部門、國別的專項群組實際 API 驗收（含照片與撤權），見專項分表；v46 追加環境／三張消防表的跨部門編修與僅核准分離，並驗證磅秤編修與撤權，見 [v46 專項授權追加驗收](release-acceptance-v46.md#專項授權追加驗收)；不以 API 驗證代稱逐表畫面已走完所有角色。 | 用管理員、現場、受管主管與跨部門僅簽核主管做正反例。比對頁面、直接 API、附件與匯出；越權無資料、無寫入。兩人同時修改群組時，舊版次不得覆蓋。 |
| C03 部門、廠別與導覽 | [department-settings.js](../dist/department-settings.js) → 獨立 [department-settings-api.ts](../backend/department-settings-api.ts) 與 [department-settings.sql](../department-settings.sql)，含部門新增／啟停、廠別及部門映射。該端點允許已登入者讀所選國的啟用廠別，管理員才能讀停用廠別或寫設定。 [navigation-settings.js](../dist/navigation-settings.js) → [navigation-settings.ts](../backend/navigation-settings.ts) 的 `navigation_save` 與 [navigation-settings.sql](../navigation-settings.sql)。導覽設定不等於授權。 | **設定已移植並通過隔離測試**。SQLite schema 17–18 接上原部門／廠區與選單編輯器，保存四語、國別、廠區對應、排序、顯示、修訂和稽核；日檢操作不再顯示停用部門，歷史仍保留。廠區讀取受國別與可見部門限制，選單只整理本來就有權看到的按鈕。v46 恢復獨立版面配色：五組預設、自訂區域、瀏覽器離線保存及重設，不改帳號權限或列印樣式，見 [v46 驗收](release-acceptance-v46.md)。總表廠區矩陣已在 `--dashboards` 以合成廠區驗證。消防及各專項的剩餘角色／KPI 組合見總矩陣。 | 用兩國及各自廠別驗證新增、啟停、映射與導覽重開後一致。拒絕錯國部門 ID、過期修訂及非管理員寫入。將廠別讀取綁到有效國別授權是本機驗收要求，不宣稱舊端點已有該檢查。 |
| C04 設備登錄、停用與指派 | [equipment-registration.js](../dist/equipment-registration.js)、[management.js](../dist/management.js)、[assignments.js](../dist/assignments.js) → [management-features.ts](../backend/management-features.ts) 的 `equipment_save`、`equipment_set_active`、封存與還原；[backend.ts](../backend/backend.ts) 的 `assignment_save`、`assignment_remove`。管理員或有權主管操作；設備狀態比較 `expected_archived_at`，指派原本每設備每種類一張（[assignment-schema.sql](../assignment-schema.sql)）。 | **部分**。[001_catalog.sql](../local-server/src/migrations/001_catalog.sql) 有跨國關聯限制，但鍵為 `(equipment_id,kind)`，已表達每設備每種類唯一；SQLite schema 13 接上原設備登錄、停用／還原、表單指派／取消指派與 QR18-02 Excel。Windows Release 套件已驗雙類型指派、舊指派拒寫及混合批次回滾。既有設備跨部門搬移目前鎖定，避免改變歷史紀錄歸屬。 | 同設備可各配一張日常及保養表。換同種類表後只有一張生效，舊紀錄可查且維持原表版本。封存阻止新填報但保留歷史；並行切換及錯國指派無副作用。 |
| C05 表單設定與參考照片 | [app.js](../dist/app.js)、[item-photo-management.js](../dist/item-photo-management.js) → [backend.ts](../backend/backend.ts) 的 `form_save`、`form_delete`、`reference_photo_upload/get`。日常／保養種類、四語欄位、題目順序、保養排程、版本檢查與照片歸屬均需保留。[inspection-features.ts](../backend/inspection-features.ts) 的 `preservePhotos` 對應舊項目，歧義報錯。 | **部分**。通用表單已有原 HTML 建立、四語編輯、舊版拒寫及退役；退役移除現行指派但保留歷史版本。已驗日常送件的題目在改版和退役後仍留原始快照。通用參考照片已用本機檔案儲存，SQLite schema 14 保存國別、表單與上傳者。Chrome 已驗原項目照片管理、預覽、歷史快照、錯國／跨部門／錯表拒絕與 SQL 失敗時清理檔案；後續的 `legacy-forms`、`backup` 已驗舊照片關聯、離線匯入、與資料庫成套備份及獨立目錄還原。日檢作答照片已改為工作區只送 `has_photo`；明細、草稿及簽核時才按單張授權載入。v43 已修正重匯對照：同名不同標準、改序與翻譯有可判定的對應時保留照片；真實歧義整批拒絕，並驗明確移除。見 [v43 指定驗收](release-acceptance-v43.md)。 | 製作多題四語表，改名、重排、替換版本及明確移除照片。無歧義重匯須保留參考圖，歧義不得錯掛。拒絕無權者讀圖；備份還原後原單可開圖，符合 [ADR 0004](adr/0004-local-photo-files.md)。 |

## 日常點檢、重送與週期作業

| ID／流程 | 舊版來源、權限與副作用 | Rust／SQLite 現況 | 驗收條件 |
| --- | --- | --- | --- |
| C06 一般日常、草稿、補登與退回再送 | [app.js](../dist/app.js)、[inspection-extras.js](../dist/inspection-extras.js) → [backend.ts](../backend/backend.ts) 的 `record_save` → [access-rpc-scope.sql](../access-rpc-scope.sql) 的 `save_inspection_submission`。依設備與指派驗權，以服務端題目建立答案快照；異常需備註。一般送件限台北當日；管理員或有權主管才能補登過去日期且須填原因。依設備、日、班阻擋第二筆有效送件；草稿及退回不算有效送件，重送同 `submission_key` 回原紀錄。 | **部分**。[daily.rs](../local-server/src/daily.rs) 與遷移已驗多設備同日同班、草稿、退回另送、異常與照片及歷史題目快照。SQLite schema 15 已接補登入口。Chrome 已驗過去指定日／夜班、理由、實際寫入時間、待簽核、越權與同日同班防重。 | 兩設備同日同班各成功；同設備同班兩個新請求只有一筆有效送件。續填草稿、退回修正後再送，原件可查；拒絕錯表版、未指派表、異常無備註、無理由或越權補登。查回原答案快照、簽核及照片。 |
| C07 逐筆／合格批次簽核 | [app.js](../dist/app.js)、[bulk-approval.js](../dist/bulk-approval.js) → [management-features.ts](../backend/management-features.ts) 的 `record_approve`、[qualified-approval-body.sql](../qualified-approval-body.sql)。管理員或有 `daily.approve` 的主管只簽非草稿待審件；需簽核人姓名、意見、確認。`normal_only` 須所有答案正常，提交時比較答案快照。 | **部分**。測試主管可核准／退回待審件；已接原合格批次及逐筆原生對話框，簽核人、說明、確認、權限、服務端答案快照比對與交易稽核均實作；已驗異常排除、預覽後變更拒絕與離線簽核衝突。`access-groups` 後續已驗跨部門僅簽核、不給代填與未授權照片拒絕；其餘表單的角色組合由各專項套件驗證。 | 合格件才可批次核准。異常、草稿、已簽件及預覽後異動不得被覆寫。逐筆核准及退回均核對簽核人、意見、時間與稽核。對照 [test-qualified-approval.cjs](../test-qualified-approval.cjs) 與 [test-bulk-approval-ui.cjs](../test-bulk-approval-ui.cjs)。 |
| C08 管理員批次填報正常 | [normal-date-range.js](../dist/normal-date-range.js)、[admin-daily-normal.js](../dist/admin-daily-normal.js) → [admin-daily-normal.ts](../backend/admin-daily-normal.ts) → [admin-daily-normal.sql](../admin-daily-normal.sql)。逐設備／日／班新增全正常待審件，保留批次 UUID 與稽核；不同於 C06，任何既有紀錄（含草稿、退回）都阻止新增。 | **已接並測試**。管理員原批次畫面與逐設備／日／班 `admin_daily_normal` 已接 SQLite：預覽後出現草稿仍略過、正常送出後待簽、交易收據和批次稽核。Chrome 模擬主機已寫入但回應遺失；離線關頁重開後，留在看板恢復網路即自動沿用原鍵補送。另一筆從離線預覽開始，換帳號不會補傳，原管理員重登才完成。兩個批次只新增實際送達的兩筆稽核，沒有覆寫介入的草稿。 | 預覽後新增一筆草稿，批次只能跳過該格。驗證錯班、過期表版、無授權遭拒，並逐格顯示成功、跳過或失敗；重試同鍵不重新增。 |
| C09 離線及重試 | [offline-sync.js](../dist/offline-sync.js)、[offline-worker.js](../dist/offline-worker.js) 的本機快取與佇列，共用列涵蓋 `record_save`、`record_approve`、`admin_daily_normal`、`maintenance_save`；其餘表單見 `writes` 清單及獨立請求分類。[offline-sync.sql](../offline-sync.sql) 定義部分動作的交易收據；一般日常另使用 `submission_key`。過期佇列保留，依原帳號、國別處理。 | **部分**。本機 `local-offline.js` 已驗日檢與多項專項的關頁重開、回執及版本衝突；保養已接上本機佇列，已驗換油斷線關頁、重開、復線補傳，以及另一個瀏覽器先確認後保留過期變更；日檢逐筆／合格批次判定已共用本機簽核佇列，Chrome 已驗較晚的離線決定不會覆蓋先完成的簽核；管理員正常批次由原批次頁持久化待傳狀態；啟動、復線、回到瀏覽器或定時會自動續傳原帳號與國別的批次，也可手動重試。跨日且主機未曾收件時不會自動改成補登。 | 斷線後關頁重開仍看得到待補傳。模擬主機已提交但回應遺失，重送回同一 ID、同一結果且不多一份照片或稽核。換帳號／國別不混用。兩瀏覽器造成簽核衝突時保留兩邊資料，依 [ADR 0003](adr/0003-offline-approval-conflicts.md) 提示人工處理。 |
| C10 公司行事曆與自動停用 | [company-calendar.js](../dist/company-calendar.js) → [company-calendar.ts](../backend/company-calendar.ts)、[company-calendar.sql](../company-calendar.sql)、[company-calendar-schedule.sql](../company-calendar-schedule.sql)。管理員設定國別時區、週末、休假／補班與生效日。`run_calendar_auto_stops` 依資格推算停用，不覆寫任何班別的既有點檢（含草稿、退回），排除天車／起重機。 | **已移植並通過隔離測試**。SQLite schema 16 保存國別、例外日期、有效／已撤銷的註記及設定稽核。Rust 以內建 IANA 時區資料排程；服務開著即可執行，不需瀏覽器登入。逐日看板已區分自動停用註記與不入庫的灰色預設 X。Windows Release／Chrome 已驗無人登入仍產生獨立註記，補班更正後撤銷，及國別與非管理員拒絕。 | 凍結時鐘測休假、補班、跨時區及生效日期；未指派、封存、天車、已有紀錄均不推算。重跑不新增重複停用；比對手動填報後的有效停用狀態及看板。 |
| C11 預防保養與週期批次 | [maintenance-source.js](../dist/maintenance-source.js)、[maintenance-visual.js](../dist/maintenance-visual.js)、[maintenance-batch.js](../dist/maintenance-batch.js) → [management-features.ts](../backend/management-features.ts) 的 `maintenance_save` 和 [management-schema.sql](../management-schema.sql)。年度、項目、週期、計畫起迄、完成日、執行人及備註；逐張草稿或確認。確認後不得覆寫，跨部門僅簽核者只能原樣確認。批次以已存排程替換符合的預設週期，只處理範圍內可作業項目，已完成或已確認略過，換油排除。 | **部分**。本機 Rust `maintenance_save` 與 SQLite schema 12 已新增，工作區依保養查看權限載入紀錄。Rust 測試已驗指派、停用設備、原表版本快照、日期、舊版草稿、唯讀簽核與交易回執；原年度與批次 HTML 已接通，Windows Release 套件的 Chrome 測試已驗現場草稿、管理員確認、批次略過已完成、換油排除。已用原表結構合成真實 XLSX 驗證保養月份與週期符號匯入；Chrome 已額外核對跨年週／月／季／年週期、單選儲存及重開不重複；實際廠區樣本未驗。 | 種入每週、每月、每季、每年及臨時項目；比對跨月／跨年候選、未指派及已做項目。批次保留未選列，重試不重複；拒絕未來完成日與過期草稿，僅簽核者不能改內容。 |
| C12 換油表 | [oil-replacement.js](../dist/oil-replacement.js)、[oil-form-labels.js](../dist/oil-form-labels.js) 用保養類表單衍生專用畫面，項目編輯呼叫 `form_save`；列印由瀏覽器完成。與 C11 的一般保養批次分流。 | **部分**。原 QR158-03 頁面、記錄與項目編輯已接 SQLite；Windows Release 套件的 Chrome 測試已驗斷線補傳及衝突保留、確認、項目改名和新增、重載、舊版快照、列印模式與 PDF。換油專用編輯已驗現場人員無權且舊版拒絕覆寫；通用表單管理已另由 `catalog` 驗證；實體列印仍待外部驗證。 | 以 [test-oil-form.cjs](../test-oil-form.cjs) 做辨識與顯示的回歸基線。從原入口查設定、編輯後重啟查回、列印核對欄位；確認同表不會混入一般保養批次。 |

## 匯入、匯出與看板

| ID／流程 | 舊版來源、權限與副作用 | Rust／SQLite 現況 | 驗收條件 |
| --- | --- | --- | --- |
| C13 表單、設備對照與連接匯入歸屬 | [import-workbooks.js](../dist/import-workbooks.js)、[daily-import.js](../dist/daily-import.js)、[daily-import-ui.js](../dist/daily-import-ui.js)、[app.js](../dist/app.js) → [backend.ts](../backend/backend.ts) 的 `forms_import`、`equipment_mapping_import`。管理員／有權主管分批匯入，驗部門，表單依名稱與內容比對，保留來源欄位；設備對照能建立部門／群組並記 `import_jobs`。舊設備匯入可逐列成功或失敗，舊表單也是逐張寫入。[connected-import-attribution.sql](../connected-import-attribution.sql) 另區分非帳號來源的指派，這不證明有可移植的本機匯入器。 | **部分**。原設備設定已驗 CSV 匯入與 QR18-02 Excel 欄位；管理員可在設備匯入新增部門，混合有效／錯誤列整批回滾。通用表單 `forms_import` 已驗重匯保留 ID 與版次、錯誤整批回滾；原日常／預防保養 Excel 預覽已接到單一交易，驗過四語、月欄符號及預覽後版次衝突整批回滾。驗收使用合成原表樣式 XLSX，未使用正式廠區檔案；舊來源指派與稽核另以 `legacy-forms` 及封存案例驗證；未取得正式資料。原批次留下本機 `equipment_import_complete` 稽核，見總矩陣。 | 用 [test-import-workbooks.cjs](../test-import-workbooks.cjs) 與 [下載範本](../dist/downloads/) 做格式回歸。合法匯入重開能指派、作業且重匯不重建；錯誤列顯示可定位的原因。要求混合有效／無效匯入不留下部分業務資料，是整體計畫的加強條件，不是舊行為。若來源是 `connected_import`，不得偽造操作者。 |
| C14 歷史、現場看板與跨表單報表 | [app.js](../dist/app.js) 的 `renderBoard`、`renderHistory`、`recordDetail`、`downloadForms`；[dashboard-total.js](../dist/dashboard-total.js)、[ehs-dashboard.js](../dist/ehs-dashboard.js) 聚合日常、休假與廠別映射，並讀各專項結果。資料來源含 [backend.ts](../backend/backend.ts) 的 `workspace`、`dashboard` 及設定與專項端點。部分統計、CSV 及列印可留前端，但其輸入資料必須在服務端限權。 | **部分**。已驗多設備日檢、歷史明細、版本及授權照片。桌面 Chrome 已核對總看板週／月／年數字、廠別矩陣、EHS 起重機下鑽和消防附件 2／3；舊「點檢項目表單匯出」已接回本機：以服務端限權資料預覽，驗過項目勾選、範圍及週期、日檢與換油 Excel、A4 橫向 PDF，並以受權主管與操作員驗證。另用非空合成資料核對全表九分類的跨月週、二月與全年 KPI、四語切換及 QR18-13 歷史版本；同帳號來回切換台灣與墨西哥，部門及非空日檢數字同步更換。見 [v38 看板加驗](release-acceptance-v38.md#追加驗收九類表單統計與國別切換)。其他角色與專項組合尚未逐項驗完。 | 用可手算的兩國兩廠資料驗證日期、部門、班別、缺件、補班、退回、停止及異常分類。核對 KPI、下鑽明細、CSV 與列印；國別切換時不得顯示前一國快取結果。各專項有資料才驗證其聚合，不以空白或零當作完成。 |
| C15 管理匯出、稽核與照片備份 | [admin-improvements.js](../dist/admin-improvements.js) → [admin-tools.ts](../backend/admin-tools.ts) 的 `admin_export_tables`、`admin_export`，以及 [backend.ts](../backend/backend.ts) 的 `admin_reference_photo_export_list/urls`。管理員按允許表與分頁匯出；帳號欄位白名單不含密碼。管理匯出及參考照片匯出不等同完整可還原備份。 | **部分**。Windows 版已有同批 SQLite 與本機照片備份／還原。舊操作稽核與匯入紀錄已支援離線封存及同國管理員 API 查詢。本機「資料匯出」已支援單表／全部 JSON 與 Excel，分國別並驗證角色、照片只有索引、憑證不匯出。 v45 已補上單表選擇起始列／每頁列數的分頁匯出，實際下載 JSON、Excel 並核對樣本與後續頁面。見 [v45 完整驗收](release-acceptance-v45.md)；同版補回國別 SQLite 資料庫狀態。同國管理員可依部門匯出參考照片及 Excel／JSON 索引；遺失或無法驗證的檔案不會產生部分 ZIP。 | 比對分頁筆數、國別、操作者與內容，無敏感憑證；以同批資料庫與檔案還原到空目錄，比對 ID、照片雜湊與原單關聯。缺檔、孤兒、損毀等須產生可查報告。 |

## 證據界線與待確認項

- 本機證據入口：[main.rs](../local-server/src/main.rs)、[catalog.rs](../local-server/src/catalog.rs)、[schema.sql](../local-server/src/schema.sql)、[smoke.py](../local-server/smoke.py)。既有冒煙腳本覆蓋現場送件、拒絕現場簽核、主管核准、拒絕再次簽核、重啟開圖及外連檢查。實際套件與退出碼見[總矩陣](migration-matrix.md)及封裝驗收紀錄；腳本內尚未執行的斷言不算通過。
- 矩陣中的跨表單資料是看板與權限的依賴，不代替幹部、起重機、環境、消防、磅秤、廢料與報價各自的表單驗收。實際舊部署的 SQL 套用順序、外部端點與真實匯出相容性未驗證。原始舊照片、文件與授權備份是否齊全，不從原始碼推定。
- 對精細權限，以各動作的查詢、角色檢查、資源權限及 SQL 一起判定。不能由隱藏按鈕推論 API 有防護，也不能把一般送件、管理員批次填報及保養批次套用成同一套重複規則。
- [ADR 0005](adr/0005-defer-notification-integration.md) 暫緩 LINE 舊 webhook、推播及未決的 LINE WORKS 整合；缺 LINE 設定不應阻擋上述作業。整份矩陣只提出隔離本機及合成資料驗收，不涉及正式連線、切換或部署。

### 設備調撥的原站差異

原 `backend/management-features.ts` 的 `equipment_save` 允許有權者變更現有設備的部門。原日檢授權會聯結設備的目前部門；直接搬移可能讓新部門取得舊單及照片，或讓原部門失去查閱權。本機目前會回 `equipment_department_locked`，不會默默搬移或遺失資料。此項不可視為已移植。 [v38 追加驗收](release-acceptance-v38.md#追加驗收現行設備調撥保護)確認直接編輯和設備匯入都不會繞過保護；拒絕後設備、指派、既有點檢可見範圍及稽核均不變。若需要恢復調撥，建議由新部門承接移轉後的新作業，舊單與照片保留在原部門，另外保存生效日與稽核。牽涉舊資料查看權，需先確認規則，不直接沿用原站聯結結果。

#### 調撥待決策的實作與驗收界線

以下是保留舊部門查閱權的**待確認方案**，不是已上線規則。現版仍會拒絕調撥。

| 受影響資料 | 現行行為與應補的驗收 |
| --- | --- |
| 日檢、退回、補登、簽核、作答照片 | v54 候選已將 API 的歷史清單、單筆簽核、作答照片和指定紀錄的參考照片切換至紀錄部門，並驗原部門可操作、新部門不能靠舊單 ID 取圖。v58 候選已驗原部門在現行清單沒有該設備時，仍可從既有歷史與簽核頁按舊設備識別查單、開照片及進行單筆簽核。設備識別從 schema 31 起按單保存；升級前只可用升級時的識別回填，不會推造曾改名的歷史。 v59 候選亦驗證舊單的一鍵簽核使用紀錄部門與舊識別，排除已封存設備；仍不涉及跨部門退回補送。離線補傳、補登與退回重送需要依檢查日期與既有單據決定部門，不能以重送當下的部門取代。 |
| 年度保養與換油 | v54 候選已讓工作區所列的舊保養單、舊單編輯權及指定紀錄的參考照片依 `owning_department_id` 判斷；新建仍取目前設備部門。 v60 候選已在 QR18-04 與 QR158-03 接上各自的唯讀歷史查詢與參考照片，沿用紀錄所屬部門與 SQLite schema 32 的設備識別。同一年度可能跨調撥日；不可把既有年度草稿原樣交給新部門，也不能用年份直接決定整單屬於哪個部門。應另外驗調撥年顯示、舊單續作及新單建立，避免跨部門覆寫或重複計入看板。 |
| 起重機日／月檢與參考照片 | `crane_records` 已有 `department_id`，但設備選取與權限仍受目前部門影響；現有月檢唯一鍵是國別／設備／種類／期間。同一個月可能在調撥日兩側皆有作業，不能因新增一張單覆寫舊單。實作前須明確定義同月已填時如何銜接；v55 候選已把指定舊月檢的照片權限切換至該月檢的部門，仍強制照片屬於該單快照。現行範本照片維持設備部門授權。 v56 候選可用 `crane_month` 的 `history_only: true` 以設備、種類及月份查原部門的舊日／月檢，不附當前範本；原有填報入口與調撥鎖不變。 v57 候選另接上原 HTML 頁的唯讀歷史查詢，桌面 Chrome 已驗原部門在現行設備清單沒有該台設備時仍可開舊日／月檢及月檢照片。 |
| 現行指派、匯入、報表與稽核 | 調撥應有獨立操作與生效日，不能藉一般編輯或批次 CSV 繞過授權。驗同國、兩部門、送出後同鍵重跑、併發時舊資料未覆寫、歷史與現行報表各自正確，以及設備停用／調撥的順序。既有移轉資料的權限預設仍為匯入時已知部門，不推造未提供的調撥歷史。 |

Schema 30 為 `records` 和 `maintenance_records` 保存 `owning_department_id`。既有紀錄以升級時的設備部門回填，不把它當成原站調撥史。v54 候選未加入調撥 API，也未開放一般編輯或設備批次匯入變更既有設備部門。起重機範本與照片仍綁設備；待確認調撥規則後，需驗新作業、歷史畫面、補登、退回重送、離線及跨期作業。

[v63 已把唯讀預檢接到原設備編輯器，通過 Windows 完整回歸](release-acceptance-v63-candidate.md)。它仍不開放正式調撥。

v62 候選已有不寫資料的調撥預檢，可盤點生效日、同月與同年度的既有作業；另防止新部門取用舊日檢回執、草稿或退回件照片。見 [v62 驗收](release-acceptance-v62-candidate.md)。

建議先定案「舊紀錄留原部門、新部門自生效日承接新工作」的原則，再以同年度保養／換油和同月起重機測資確認跨期銜接方式。不為了通過驗收放寬任何舊資料或照片的可見範圍。

##### 調撥驗收用例（待規則確認）

使用同一國別的甲、乙兩部門、一台設備，分別以只能操作甲或乙的帳號驗證。建議以 `2027-02-15` 為合成生效日，涵蓋 `2027-02-14` 日班、夜班，以及 `2027-02-15` 第一筆新作業。下表是預定驗收結果，並非現行行為。

| 情境 | 驗收時比對的結果 |
| --- | --- |
| 生效日與設備目錄 | `02-14` 尚在甲，`02-15` 的新作業進乙。重啟服務不重複生效；舊設備代碼與表單快照不改。用合成時鐘驗證切日，不用測試主機當天日期。切日要明訂使用既有填報日或國別行事曆時區；目前兩者不是同一規則。 |
| 待簽、退回、離線及補登 | 甲有已簽、待簽、退回與含照片待補傳各一筆。確定日檢進度、原檔案 SHA-256、操作者和稽核都留在甲；乙不可猜 ID 讀圖或覆寫。用兩個分開的 Chrome 設定檔模擬補送與簽核競爭，同一筆生效日前作業只能產生一個有效結果。 |
| 保養／換油跨期 | 同一年度留下生效日前已確認、跨日排程與尚未執行項目。分開驗甲的原單、乙可執行的項目及年表總數。確認如何判定跨日排程的作業日；不能只搬整張年度單或讓兩部門各算一次。 |
| 起重機跨期 | 同月既有月檢留甲完成，乙不可另填同月第二張；對照當月尚未開單的另一台設備。下一個月由乙新增，原月照片只隨原月快照授權。 |
| 新舊指派與安全退出 | 設備群組不可跨部門殘留。確認乙的對應群組與現行指派如何處理。提交後重試應取得同一結果，過期版本、他國、錯部門、來源已變更及停用衝突不得留下部分寫入。備份還原後比對設備、歷史歸屬、指派及調撥稽核。 |

唯讀預檢另補上月份上界回歸。`9999-12-31` 通過日期驗證，但 v63 要求 SQLite 算出下個月，得到 `NULL`，因而漏算該月起重機單。修正後用同月日期範圍查詢。隔離測資中，既有 v63 的 API 測試退出碼為 1；新候選指定回歸 5/5、退出碼 0，包含 Chrome 預檢、起重機日／月檢及日檢歷史保護。同一候選後續完成原 31 套完整回歸（31/31、退出碼 0，`acceptance/full-run/summary.json`）。Windows 啟動腳本另有獨立通過證據，並未把兩次結果併為一輪。此候選未取代 v63，正式調撥及紀錄歸屬均未變更。

原始證據：`local-server/target/windows-test-transfer-month-4accf30c49174f0188496b40d297d1e2/acceptance/` 下的 `v63-regression.log` 和 `targeted/summary.json`。新執行檔 SHA-256：`a509a7d4f5a5487bb6288761b87f1bb0d1628dbad4051d78249347bd15abeb5c`。
