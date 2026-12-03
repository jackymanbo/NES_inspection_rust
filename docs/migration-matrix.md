# 功能移轉矩陣

此索引用於 [完整移轉計畫](rust-sqlite-goal.md)。標為「待移植」的項目仍在交付範圍內；原系統可用、Rust 端存在同名 API、或測試版能正常開頁，都不等於通過。

| 範圍 | 來源與交付證據 | 目前狀態 |
| --- | --- | --- |
| 日常點檢、帳號與共用作業 | [共用作業清單](migration-common.md)：逐項對照原畫面、後端、SQL 與驗收案例 | 日檢連線送審已通過兩設備、同日同班、多題、表單改版後回讀；連線草稿可重新載入；後端已測退回後重新送審、相同請求回執及拒絕覆寫。日檢作答與草稿的裝置端佇列已接上；公司行事曆、逐日狀態、自動停用、部門／廠區設定及國別選單均通過本機隔離測試。日檢簽核離線衝突、設備／表單匯入、年度保養／換油及管理匯出亦有驗收證據。管理員批次正常填報也已完成離線自動續傳。各角色的剩餘覆蓋見共用分表。 |
| 專項表單 | [專項表單清單](migration-specialty.md)：逐表對照流程、權限、版本、離線、簽核、匯入匯出與保存 | 磅秤 QR705-01 的連線、離線補傳與列印 PDF 流程已用桌面 Chrome 驗證；幹部 QR18-13 的月表及單日填報、確認與範本版本已接到 Rust／SQLite；幹部表的單日與批次流程已接裝置端佇列；消防日常表與附件 2／3 已接本機連線填報、簽核與歷程；已驗消防日常表的離線草稿、附件 2 簽核衝突與三表 PDF；消防正常批次的指定日期補白、簽核與離線補傳已用桌面 Chrome 驗證。起重機日／月檢、兩個批次畫面、參考照片及兩張 Chrome PDF 已通過；已驗起重機離線草稿重開與補傳。環境 QR17-01 原畫面的範本、配置圖、跨月週進度、Chrome PDF 與離線批次／草稿衝突已驗證；以合成原版面驗證，未取得現場活頁簿。廢料月單／共用報價的原畫面、Excel 匯入匯出、明細編號及離線重開與衝突已在桌面 Chrome 驗證。原設備總覽、全表矩陣、廠區、消防及 EHS 看板已接本機；詳見下列看板驗證：總覽週／月／年及附件 2／3 已補驗，其他角色與期間組合未逐一驗證。 |
| SQLite 資料底座 | `local-server/src/migrations/001_catalog.sql`、`local-server/src/catalog.rs` | 已將國別、部門、設備、群組、指派、表單版本拆為關聯式目錄。測試版工作區改讀新目錄。日常紀錄與答案已由 `002_daily_records.sql` 接到設備與表單版本；`004_country_grants.sql` 接入國別及部門授權；專項亦有本機資料表、國別範圍及後端授權。逐角色及功能分支以共用與專項分表的實測範圍為準。 |
| 正式資料移轉相容性 | `docs/adr/0002-migrate-before-cutover.md`、`docs/adr/0006-account-migration.md` | 已有 [舊站 JSON 與照片預檢](legacy-export-preflight.md)，可識別畫面匯出未涵蓋的資料。[舊站離線匯入](legacy-form-import.md) 已寫入並驗證舊設備目錄、表單與指派、設備日檢（含歷史題目與內嵌照片）、年度保養、幹部日／月表、磅秤及消防三表。日檢／保養照片、起重機日／月檢與歷史照片、環境點檢及配置圖也可由本機副本匯入。廢料月單／共用報價及 QR158-03 換油（原 `maintenance_records`）也已用合成資料驗證。帳號、跨國授權、權限群組與國別選單也已用合成資料驗證。Schema 27 也驗證公司行事曆、自動停用歷史及廠區匯入；Schema 28 已支援舊操作與匯入工作紀錄的唯讀封存；管理員逐表 JSON／Excel 匯出已驗證；參考照片已支援獨立批次 ZIP 匯出。不接正式資料。 |
| Windows 測試包 | [封裝與啟動](../local-server/WINDOWS.md)、`local-server/package.ps1`、`local-server/start-local.ps1` | Release 執行檔內附前端，已從獨立暫存目錄啟動，通過廢料／Excel 及既有 Chrome 回歸。已用封裝執行檔演練 SQLite＋照片備份還原。另已用封裝啟動腳本驗證從其他工作目錄啟動、自訂測試資料目錄與埠、首次三個帳號登入及重啟不重新提問；舊站移轉以合成資料驗證。內網 HTTPS 與平板操作已有說明，未實際設定或使用實體設備。 |
| LINE 通知 | `backend/line-reminders-api.ts`、`line-reminders.sql`、`docs/adr/0005-defer-notification-integration.md` | 明定暫緩；保留來源，不遷移 webhook、不發送訊息。 |

### 起重機換部門前的歷史資料

候選版離線匯入改以來源紀錄的部門保存歷史日檢與月檢。現行月檢範本仍只能對應設備目前部門。隔離測試驗證預檢回滾、重跑不重複、原部門讀到原單與月檢照片、新部門不能讀圖或覆寫舊日檢；跨國映射與不符設備目前部門的現行範本仍拒絕。這是匯入與歷史讀取修正，不是開放正式調撥。

候選執行檔 SHA-256：`0d8912c78aa0dfbf54b9f956cda79728de93e829c52a2e386abef93bea56bf78`。指定回歸 3/3，退出碼 0。證據：`local-server/target/windows-test-crane-import-history-1875e5759da44cfcac0987a505880b2c/acceptance/targeted/summary.json`。

舊站 JSON 預檢另提供 `crane_department_comparison`，列出歷史與設備部門相同、不同、無法對照的筆數。缺來源表回 `null`。已驗不輸出識別碼或寫入 SQLite，且原離線匯入測試仍通過。此候選的指定回歸 2/2，原始證據：`local-server/target/windows-test-crane-preflight-bd14b88fc2fe405398052dd0e5c69744/acceptance/targeted/summary.json`。

## 重跑盤點與階段驗證

- [Windows v65 完整驗收](release-acceptance-v65.md)：新版清單 33 套全通過，含起重機匯入部門比對預檢、v63 更新與還原、另驗封裝離線資源。測試包：`local-server/target/windows-test-v65`。
- [Windows v64 完整驗收](release-acceptance-v64.md)：32 套全通過，包含曾換部門的起重機舊單與照片匯入、Windows 啟動腳本、v63 更新及還原。測試包：`local-server/target/windows-test-v64`。
- [Windows v63 完整驗收](release-acceptance-v63-candidate.md)：31 套全通過。驗證原設備編輯器的唯讀調撥預檢、v60 版離線待傳接續及備份還原。測試包：`local-server/target/windows-test-v63`。正式調撥仍鎖定。
- [Windows v62 候選](release-acceptance-v62-candidate.md)：整套 29/30，保養歷史在 Chrome 登入前逾時。
- [Windows v60 完整驗收](release-acceptance-v60-candidate.md)：28 套全通過；QR18-04／QR158-03 的唯讀歷史、參考照片，以及 SQLite schema 32 升級與還原。測試包：`local-server/target/windows-test-v60`。
- [Windows v59 完整驗收](release-acceptance-v59-candidate.md)：27 套全通過；日檢沿用舊識別查閱、看相片、單筆與批次簽核，切換 SQLite schema 31。交付包：`local-server/target/windows-test-v59`。
- [Windows v57 完整驗收](release-acceptance-v57-candidate.md)：25 套全通過；起重機原 HTML 可找舊日／月檢及原照片，不依賴現行設備清單。交付包：`local-server/target/windows-test-v57`。
- [Windows v56 完整驗收](release-acceptance-v56-candidate.md)：24 套全通過；補上起重機日／月檢歷史唯讀 API 與照片隔離。交付包：`local-server/target/windows-test-v56`。
- [Windows v53 完整驗收](release-acceptance-v53.md)：22 套全通過；實際驗證 schema 29 → 30 升級與還原。日檢、保養和換油保存部門歸屬；仍不開放調撥。本機包在 `local-server/target/windows-test-v53`。
- [Windows v52 完整驗收](release-acceptance-v52.md)：22 套全通過；舊保養計畫與紀錄可唯讀封存，並驗 schema 28 → 29 更新與退回。本機包在 `local-server/target/windows-test-v52`。
- [Windows v50 候選](release-acceptance-v50.md)：匯入、起重機及登入指定流程通過；整套 20/21，基線在 Chrome 靜態資源等待逾時。
- [Windows v48 完整驗收](release-acceptance-v48.md)：20 套全通過；恢復副語言字級的即時與離線呈現。本機包在 `local-server/target/windows-test-v48`。
- [Windows v47 完整驗收](release-acceptance-v47.md)：20 套全通過；補回帳號編輯器新增部門，另驗 v46→v47 更新與還原。本機包在 `local-server/target/windows-test-v47`。
- [Windows v46 完整驗收](release-acceptance-v46.md)：20 套全通過；補回版面配色、追加消防／環境／磅秤權限正反例。本機包在 `local-server/target/windows-test-v46`。
- [Windows v45 完整驗收](release-acceptance-v45.md)：20 套全通過，包含單表分頁匯出與本機 SQLite 資料庫狀態。本機包在 `local-server/target/windows-test-v45`。
- [Windows v43 完整驗收](release-acceptance-v43.md)：20 套全通過，修正表單重匯的參考照片對應。本機包在 `local-server/target/windows-test-v43`。
- [Windows v42 完整驗收](release-acceptance-v42.md)：20 套全通過；另驗跨部門唯讀，以及停服務後由 v41 更新、原帳號補傳與舊版從備份回復。
- [Windows v41 完整驗收](release-acceptance-v41.md)：20 套全數通過，涵蓋原主管導覽順序與日檢補登的一鍵操作；本機包在 `local-server/target/windows-test-v41`。
- [Windows v40 完整驗收](release-acceptance-v40.md)：20 套全數通過，恢復桌面左右欄獨立捲動；本機包在 `local-server/target/windows-test-v40`。
- [Windows v39 完整驗收](release-acceptance-v39.md)：20 套全數通過，恢復桌面側欄調寬；同 SHA-256 的本機包保存在 `local-server/target/windows-test-v39`。
- [Windows v38 完整驗收](release-acceptance-v38.md)：20 套全數通過，並已複製同 SHA 的測試包及原始證據至本機持久位置。

- [早期 Windows 封裝驗收紀錄](release-acceptance-2026-12-02.md)：包含測試包 SHA-256、原始日誌目錄、原生退出碼及仍待補驗項目。

- 在 `equipment-inspection/` 執行 `python tools/inventory_actions.py`，可列出原 HTML 實際引用的本地腳本與可直接辨認的動作字串，供人工追蹤。動態組合的動作、別名及函式內間接使用的 PostgreSQL 呼叫不在這份清單的保證範圍內。
- 在 `local-server/` 執行 `cargo +stable-x86_64-pc-windows-msvc test --locked`：檢查舊目錄升級、重跑不重複、舊紀錄與照片引用保留、不一致國別被拒絕、壞目錄升級會回滾。
- 在 `local-server/` 建置後，以有 Playwright 的 Python 執行 `smoke.py`：Chrome 驗證兩台設備同日同班各自送單、多題答案、改版後保留歷史題目、照片、權限拒絕、簽核及重啟回讀。同一套測試亦驗證原表單的離線補傳、衝突與權限情境；詳細範圍見各功能列。以 `smoke.py --fire-batch` 可獨立重跑消防正常批次，核對指定日期、既有備註、異常排除、離線未寫入及連線後只有一筆草稿和稽核。`smoke.py --crane` 獨立重跑起重機日／月檢、審核、兩個批次畫面、照片歷史與權限、兩張 PDF 及離線草稿；會模擬一次照片中繼資料失敗並檢查本機無殘檔。`smoke.py --environment-api` 驗證配置圖權限、歷史查圖、本機位元組與失敗清理，不等同操作介面驗收。`smoke.py --scrap` 驗證真實工作簿的匯入與匯出、下載的金額與淨重、版面及離線。`smoke.py --environment` 則驗證原畫面匯入合成版面、上傳配置圖、跨月週進度、Chrome PDF、離線核准補傳及日單衝突保留。

## 日常點檢：已驗證與下一個接點

原後端依設備查日檢指派、比對表單版本，再以伺服器的表單項目建立歷史答案。Rust 現在也依伺服器的指派與表單版本儲存多題答案，歷史題目取自送件時的快照。驗收用兩台設備同日同班各送一筆，並確認第二台的表單更新後，歷史仍保留送件時的兩道題目。`003_daily_lifecycle.sql` 已加入草稿、退回後重送與請求回執。Rust 測試證明草稿只回給作答本人、不能被簽核，退回後可另送一筆並保留舊紀錄，已核准紀錄拒絕後續不同內容。Chrome 驗證草稿重新載入，以及服務已保存送件與照片、瀏覽器卻沒收到回應時，重新按送出依原請求 ID 回執，只留下同一筆及一份照片。日檢已接本機 Service Worker 與 IndexedDB：已登入且工作區曾完成快取的瀏覽器，可離線儲存草稿與照片、關閉分頁再續填，重新連線自動補傳。Chrome 用兩個獨立瀏覽器環境驗證：主管先核准時，未送達的異常內容保留在待確認清單，主機只保留已核准版本。跨日未收到回執時，保留原日期並提示人工確認，不改日期自動補寫。日檢離線簽核已另在 `--daily-workflow` 驗證衝突。其他表單的離線證據見專項分表。未按儲存的輸入不屬已排入佇列的資料；實體平板及實際內網 HTTPS 未驗。

## 日檢授權底座

Windows 測試版由資料庫授權決定登入者可選的國別及可讀寫部門；同一國別的其他部門也不共用日檢紀錄與照片。舊測試帳號升級後保留既有操作範圍。登入工作階段遇到停用帳號或認證版本改變會失效。授權管理、部分專項權限及合成帳號移轉已於後續驗證。正式帳號未匯入；完全離線時無法即時撤回已下載的資料。後續各表單應共用這層授權，不在各模組重複用前端欄位決定權限。

## 公司行事曆：schema 16

- 原行事曆畫面管理國別、時區、休假／補班及生效日。Windows 執行檔使用隨程式附帶的 IANA 時區資料，不靠瀏覽器時區。主機程式需維持執行；停止期間不排程，重新執行後於當地中午起補算到期日期。
- 舊測試資料沒有可驗證的設備建立與指派時間，故以升級時間為保守起點，各國以當地升級日為初始生效日，不回推更早的停用。新設備、新指派及換表各有自己的起點，同一表重送指派不重設。離線匯入須有來源時間證據才可補齊舊時間。
- 自動註記不寫成人工點檢或簽核。補班更正保留撤銷歷程；任何班別的人工紀錄（含草稿、退回）優先。沒有有效紀錄時的灰色預設 X 只用於顯示，並不代表有日曆註記。
- `cargo test --locked` 涵蓋當地中午、夏令時間、資格與班別及撤銷；獨立 Windows Release 的 `smoke.py --calendar` 與 `smoke.py --daily-workflow` 已從暫存 SQLite 和 Chrome 驗證。

## 部門、廠區、選單：schema 17–18

- 部門啟停採交易；錯國、重複 ID 或舊狀態不會部分寫入，也不刪除設備、表單、帳號關聯、檢查歷史或照片。預設廠區沿用來源的台灣八筆、越南兩筆；只對安裝時已存在的同國同名部門建立映射，不產生虛構部門，也不自行改動管理員後來的映射。實際資料以後續離線匯入為準。
- 廠區與選單設定管理限該國不受部門限制的管理員；選單文字、分組、順序與顯示不授予資料權限，保留「設備看板」與「選單設定」可見。舊雲端 SQL、API 與畫面可設定鍵數不同，本機以 `navigation_defaults.json` 作為供前後端使用的鍵清單。
- `smoke.py --manufacturing` 驗證原畫面、兩國部門新增、原子啟停、保留草稿、廠區跨國拒絕與部門篩選、版本衝突、重啟與稽核。`smoke.py --navigation` 驗證改名、分組／順序／隱藏、操作權限不變、國別獨立、版本衝突與重啟。兩者採暫存 SQLite 並檢查 Chrome 無對外請求。

## 帳號與國別共用：schema 19

- 管理員只能管理目前國別的主帳號。跨國新增／變更限同時能管理的國別，不改主國別授權，並保留不在管理範圍的既有授權。停用不刪帳號或既有檢查歷程。帳號修訂與憑證版本一併更新，避免舊頁覆蓋及舊登入繼續使用。
- 新帳號與管理員重設後，先用僅限變更密碼的工作階段，再重新登入。一般使用者可從頁首自行變更密碼。既有已建立的測試帳號在升級時不被強制變更；新密碼規則不代表舊雲端密碼匯入已驗證。
- `smoke.py --accounts` 使用獨立 Windows Release、暫存 SQLite 與 Chrome：驗證原帳號新增、跨國授權、非管理員及第三國拒絕、暫時工作階段拒絕讀取、密碼重設、啟停、修訂衝突、重新啟動、稽核無明文及無對外請求。

## 權限群組：schema 20

- 原群組與帳號指派畫面由國別管理員管理。受群組管理的主管只獲得已啟用群組的合併授權，按部門與表單逐項判定；新增、編輯、刪除或簽核不能略過查看權限。群組停用後，下一個線上請求重新判定；完全斷線時，無法遠端撤回裝置已下載的副本。
- 既有測試帳號在未啟用群組管理前維持原本授權。跨國授權撤銷時會清除該國群組關聯；變更角色或主部門也會清除原關聯，不能在日後切回角色時自動取得舊權限。資料保留帳號指派修訂，避免新的授權被舊畫面覆蓋。
- Windows Release 的 `smoke.py --access-groups` 在三個合成部門驗證群組查看與簽核、不給代填、跨部門照片不越權、未授權秤表、消防資料與摘要不回傳、停用與稽核。逐一專項、匯出與新整合看板仍需補群組角色驗收。

### 原整合看板與復原演練

- Windows Release `smoke.py --dashboards`：以合成二月資料確認設備總覽應做 20、已做 1、核准 0、待簽 1；全表矩陣、六張廠區矩陣、消防日常與 EHS 起重機唯讀下鑽及補休 KPI 通過；無外網請求，無權限的廠區與資料不顯示。此階段尚未驗週／年及附件下鑽；見下方後續驗收。
- 同一看板 Release：預設 smoke 與 `--access-groups`、`--fire-batch`、`--crane`、`--environment` 各自退出碼 0。
- 獨立 Windows Release `smoke.py --backup`：服務運作時拒絕備份、拒絕缺正式關聯的照片、拒絕覆寫目的目錄及還原遭改寫的備份。從新資料目錄重新啟動，以既有主管密碼登入並打開原紀錄和原照片，另比對簽核人、簽核時間及照片位元組。退出碼 0；未用真實舊站資料。
- 加入資料目錄鎖後，另一份獨立 Windows Release 的 `--backup`、`--dashboards`、`--daily-workflow`、`--catalog`、`--maintenance`、`--scrap`、`--calendar`、`--manufacturing`、`--navigation`、`--accounts` 與預設 smoke 皆為退出碼 0。驗收包含拒絕把備份直接當作服務資料目錄。`cargo fmt --check` 與 `cargo test --locked`（13 個測試）通過。
- 加入 `preflight-legacy` 後重建獨立 Release，`python test-legacy-preflight.py <封裝目錄>/inspection-local.exe` 退出碼 0。測到 JSON 指紋、照片雜湊、缺檔／大小不符、路徑逸出、跨國列與重複 ID；沒有寫入 SQLite。這不是匯入演練。
- Schema 21 獨立 Release `test-legacy-forms.py`：使用合成舊資料驗證 從 v20 升級、運作中拒絕匯入、演練不留資料、最後一列跨國或重複時整批回滾、重跑不重複、內容或同鍵衝突不覆寫。重啟 Chrome 可在原 QR705-01 及消防日常、附件 2、附件 3 四頁查到資料；API 對回讀值、簽核人、簽章、時間及 ID 逐欄比對。未取得真實 Supabase 匯出，未寫入真實資料。
- 同一 schema 21 Release 的 `--fire-batch`、`--dashboards`、`--access-groups` 通過；`--backup` 第一次在 Chrome 初次登入導航超時（未到備份斷言），同版單獨重跑退出碼 0。以新版封裝執行 `test-legacy-preflight.py` 也通過。
- 下一組匯入證據：舊日檢 `backend/backend.ts` 的 `record_save` 把題目快照和可能內嵌的照片存進各答案；`photo-backfill-schema.sql` 與 `backend/management-features.ts` 定義補登與簽核欄位。不能用目前最新版表單替代舊答案快照，也不能把只有外部索引的照片預檢當成已搬移內嵌照片。
- Schema 22 獨立 Windows Release `test-legacy-forms.py`：同一批匯入三筆合成 QR18-03 歷史紀錄（已核准、退回、草稿），保留原 ID、檢查與填報兩種時間、補登及簽核欄位、舊版題目和原始照片位元組；現行表單版本未改。實際 Chrome 歷史明細可看到舊題目、簽核人和照片，API 比對回傳快照。另驗試跑不寫入、重跑不重複、壞照片與鍵衝突整批回滾，及重用中斷前已驗證寫好的照片檔。未接真實來源或外部物件儲存。
- 同版 `--daily-workflow`、`--backup`、`--access-groups`、預設 Chrome smoke 各自退出碼 0；Rust 13 項測試、`cargo fmt --check`、`git diff --check` 通過。
- Schema 23 Windows Release 的 `test-legacy-forms.py`：同批匯入部門、設備群組、設備、日檢／保養表單及各自指派，接回歷史日檢與年度保養；無須手動補映射這批目錄的 ID。確認異種類指派整批回滾，保留設備與日檢指派生效時間及來源指派人；重跑不重複。桌面 Chrome 能開新起的日檢現行題目、讀歷史日檢及 QR18-04 保養歷史；年度看板不把不同名稱的舊項目誤算成現行項目完成。API 比對保養日期、確認資訊和原題目。合成樣本，未連正式舊站。`--catalog`、`--maintenance`、`--backup`、`--daily-workflow` 皆通過。已知原保養紀錄清單的篩選改動會跳回年度看板；目前先在年度看板選年份再進歷史查詢。
- Schema 24 Windows Release 的 `test-legacy-forms.py` 驗證外部參考照片：同一物件可供兩張表單讀取，僅有歷史紀錄的照片不能從現行表單端猜 ID 讀取，跨部門讀取也會拒絕。在 Chrome 的日檢歷史畫面實際看到照片。另驗缺檔、錯誤檔頭、目錄逸出時整批中止，重跑可恢復已驗證的檔案；備份會拒絕缺檔及等長但遭改寫的照片。`test-legacy-preflight.py` 仍通過。未引用的物件明列暫緩，不對起重機或環境配置圖宣稱已寫入。
- 同版原生參考照片、設備與共用匯入、備份還原、權限回歸皆退出碼 0。再加入 QR18-13 後重包，`test-legacy-forms.py` 驗證幹部月範本與單日歷史快照、版本、主管、確認時間、修正符號 Φ、備註；舊題與現行題可在同一月份原畫面正確顯示。缺快照時整批回滾以免重寫歷史意義。新包的預檢與前面表單及照片驗證也通過。
- Schema 25 Windows Release：`test-legacy-forms.py` 比對 QR17-01 國別預設、部門範本、原版面、歷史結果／簽核與圖檔，以及 HR07-10／QR18-05 日／月檢、原設備及月檢快照、歷史照片和確認欄位。Chrome 實際打開環境範本歷史及起重機日／月頁面；驗證現行及歷史照片各自授權、編修現行範本仍可保留照片、未授權的部門／照片不得查看。以不符的起重機期別與其他部門版面確認回滾。原舊環境紀錄若只存版面鍵，僅固定本次匯出對應版面，不能還原未提供的更早版本。未使用正式資料。
- Schema 26 Windows Release：`test-legacy-forms.py` 驗證廢料原編號與淨重、主部門／合併封存、台幣與美元的共用報價各自讀回，試跑、資料缺表／編號不符回滾，以及保留已領過但無存活明細的發號上限。原編號 0007 仍在，來源計數到 0099，新增後為 0100；修改共用報價未改寫封存原單。原 QR158-03 畫面實際打開匯入的已確認換油與備註，資料從舊 `maintenance_records` 讀入，並非獨立資料表。原廢料／報價及 Excel、年度保養／換油、備份還原專項退出碼 0；預檢與 Rust 13 項測試通過。未使用正式資料。

- Schema 26 後續 Windows Release：`test-legacy-forms.py` 驗證同批新建停用帳號、跨國授權及管理式群組，錯誤政策、未匯入帳號或含憑證欄位整批拒絕。Chrome 連實際服務驗證暫時密碼限換密碼、舊權杖失效、台灣可看指定部門日檢但不可代填、越南是指定部門操作員、不得進入墨西哥，以及舊 UUID 正確對回歷史簽核人。原帳號管理與權限群組的 `--accounts`、`--access-groups` 均通過。
- 同一整合測試驗證舊版選單的分組、翻譯、顯示、舊版本與修改時間，補齊本機選單，原 Chrome 設定頁讀回並成功儲存；非法隱藏必備入口整批回滾。重跑匯入不覆寫升過版本的選單，也不重新停用已換密碼的帳號。使用合成資料與暫存 SQLite。

- Schema 27 Windows Release：`test-legacy-forms.py` 驗證從 v26 升級、公司行事曆三表成套匯入、休假／補班在原 Chrome 管理頁讀回、看板資料只包含未撤銷的舊標記，SQLite 保留撤銷時間與原因。缺表、重複標記或與人工點檢衝突時整批拒絕。Rust 測試驗證匯出截止時間前不補造歷史，但仍處理截止後才到期的週末標記；原 `--calendar` 與離線預檢均通過。
- 同版驗證製造廠區：匯入未改動的台灣預設 A 廠與另一筆停用廠區，保留部門順序、翻譯、狀態與版本。主管只能查到自己部門的廠區關聯；原管理頁讀回並成功更新。重跑不還原本機修改；同代號衝突或重複部門無部分寫入。原 `--manufacturing` 通過。

- Schema 28 Windows Release：離線匯入 `audit_logs`、`import_jobs`，從本機 Chrome 透過管理員 API 逐頁比對來源 ID、權限、歸屬和原始結果。來源帳號未映射時不假造本機帳號；稽核內嵌照片僅保留省略計數。測試拒絕帶憑證的多表批次且不部分寫入、拒絕重複來源 ID、其他角色或國別讀不到，並驗證備份還原。此階段先驗封存 API。

- Schema 28 管理匯出 Windows Release：`test-legacy-forms.py` 驗證同國管理員快照、跨國資料和主管拒絕路徑、所有表 SQL 與列數，並從 Chrome 下載單表 JSON 與整本 Excel。測試直接解析下載檔，檢查歷史資料、憑證和照片位元組排除、關聯表完整，並核對 `=2+2` 在 Excel 是純文字而不是公式。匯出查詢採同一筆 SQLite 交易，成功產生快照後留下本機稽核。檔案僅供報表；備份與還原仍走獨立命令。

- Schema 28 參考照片 Windows Release：`test-legacy-forms.py` 從原 Chrome 資料匯出頁下載部門 ZIP，拆檔逐一比對六張本機／舊站參考照片、歷史與配置圖引用、Excel 索引、部門與 SHA-256。檢查越南查不到台灣照片、主管拒絕，且同大小但雜湊改變時不下載不完整 ZIP。作答照片仍獨立由備份涵蓋。

- 同版擴充 `smoke.py --dashboards`：核對跨月週（應做 4、已做 1）、二月（20／1）及閏年全年（261／1），都排除合成休假日；消防附件 2／3 點二月最後一週可開啟正確的已確認表單、日期及簽章，沒有編修權限，返回看板仍在二月。受限看板與明細不回傳另一部門；兼容舊國別摘要不帶姓名、簽章、備註等私密內容。Chrome 無對外請求。

- Schema 28 點檢項目報表 Windows Release：`test-legacy-forms.py` 驗證原本的表單預覽／Excel／列印入口，選擇設備、確認列、無效月份拒絕、跨年月份、按月過濾及 QR158-03 表號；實際打開兩個下載的工作簿。Chrome `page.pdf` 驗證 A4 橫向；測試曾查到其他表單的 A3 全域設定干擾，本機報表列印時暫時套用 A4，離開會清除。授權主管只讀到指定部門的日檢，無保養資料；操作員沒有入口。單元測試補驗本機工作簿的國別使用 VM 而非硬編碼 TW。沒有實體列印。

## 原 HTML 與本機入口的差異

| 原入口／程式 | 本機對照與判定 |
| --- | --- |
| `inspection-extras.js` | `local-daily-workflow.js`、`local-reference.js`、`item-photo-management.js` 與 `app.js` 承接補登、作答照片、歷史明細、簽核與表單照片功能。證據見日檢 `daily-workflow`、`catalog`、`baseline`。不代表原額外呈現逐欄相同。 |
| `admin-improvements.js` | `admin-export.js`、`admin_export.rs`、`photo_export.rs` 負責資料匯出與參考照片下載；`legacy-forms` 實測下載結果。v47 恢復帳號編輯器新增部門並沿用國別部門設定權限，見 [v47](release-acceptance-v47.md)；v48 修正副語言字級，已實測選單、幹部表、消防表及離線重開，見 [v48](release-acceptance-v48.md)。設備匯入的本機 `catalog_audit` 有逐筆更動及同一交易內的 `equipment_import_complete`（檔名與筆數），舊 `import_jobs` 另唯讀封存。本機不偽造舊介面的逐列失敗工作紀錄：無效批次整批回滾。 |
| `countries.js`、`access-enforcement.js` | `local-accounts.js`、`local-offline.js`、`access-helpers.js` 與 Rust 後端承接國別選擇、工作區裝載及授權。以 `accounts`、`access-groups` 和各表驗證為準。舊畫面上的按鈕裁減／提示位置並非同一支程式，不以 UI 隱藏代替服務端拒絕。 |
| `assignments.js` 中的 `database_status` | v45 已將原資料庫狀態頁改為本機 SQLite：受限於同國管理員，顯示結構版本與表單筆數，不載入雲端管理或舊 SQL 的連結。見 [v45 完整驗收](release-acceptance-v45.md)。 |
| `offline-sync.js` | 本機由 `local-offline.js` 和 `local-worker.js` 取代。日檢、簽核、保養、各專項的已驗分支見共用／專項分表。管理員批次正常填報維持獨立批次進度，使用同鍵回執並在原帳號、國別自動續傳。 |
| `sidebar-width.js`、`sidebar-width.css` | v39 已接回原側欄調寬功能並納入離線快取。原版 v38 的同一測試在找不到分隔控制項時失敗；v39 的 `--only navigation` 以滑鼠和鍵盤改寬，驗證離線重新載入保留、窄視窗仍能導覽及不印出分隔線。見 [v39 側欄驗收](release-acceptance-v39.md)。 |
| `independent-scroll.js`、`independent-scroll.css` | v40 由 `local-pane-scroll.js` 與 `local-pane-scroll.css` 承接桌面分欄捲動，保留本機待補傳欄位與窄視窗、列印的原流向。滑鼠、鍵盤、同頁重繪保留與切頁歸零已用 Chrome 驗證；見 [v40 分欄驗收](release-acceptance-v40.md)。 |
| `power-check-position.js`、`supervisor-menu-polish.js` | v41 接回一鍵全數正常工具列的位置、樣式與離線資源；Rust 預設選單採原主管作業順序，保留本機獨立設備管理與管理員既有排序，不新增未授權入口。標示已驗英／西文說明、管理員改序後重啟保留，以及補登的鍵盤操作。見 [v41 加驗](release-acceptance-v41.md)。 |
| `preventive_maintenance_plans`／`maintenance_list` | `backend/backend.ts` 的舊 `maintenance_list` 會讀該表；原 HTML 載入的 `dist/` 腳本只在 `offline-sync.js` 將它分類為可快取讀取，未找到實際呼叫端。現行年度及 QR158-03 換油使用 `maintenance_records`，已完成匯入演練；`preventive_maintenance_plans` 與其子表 `preventive_maintenance_records` 均納入補充預檢。v52 以合成資料驗證兩張舊表可唯讀封存在 SQLite、檢查父子國別關聯、重跑、匯出及還原。不另造現行保養工單；正式來源欄位及資料副本未取得，仍待正式對帳。 |
| `line-reminders.js` | 明定暫緩，未打包、未移動既有原始碼、不發訊息。 |

### 管理員批次正常填報：離線自動續傳

Windows Release SHA-256 `56aaeca871d5031dcba82d9a46ae4b23fcbfc0a630d1981671ddecfe149ca4a9`，指定 `--only daily-workflow` 原生退出碼 **0**。Chrome 驗證離線預覽、待傳時不能結束批次、重新開頁並留在看板復線、同鍵取得回執、其他帳號不代傳，以及原管理員重登續傳。不改寫介入的草稿，也不重複寫入。原始紀錄：`%TEMP%\nes-batch-resume-v2-evidence-4957aafd38084e1fa4e4af0b1201a745` 的 `summary.json`、`daily-workflow.log`。全套回歸另行紀錄。

同版全套回歸：**18／19 通過，整套退出碼 1**。`fire-batch` 在登入前 Chrome `Page.goto` 逾時，未到功能斷言；整套終止後，同 SHA 指定加驗 `fire-batch`，退出碼 **0**。兩份原始證據分別為 `%TEMP%\nes-acceptance-v33-09d944bdeb10418595e844f9ae3f5078` 與 `%TEMP%\nes-v33-fire-batch-recheck-f213969c654543d096b4924033c4c970`。各套原生退出碼、命令、日誌檔名及執行檔 SHA 見各自的 `summary.json`；不把指定重驗當成整套通過。Rust `cargo fmt --check`、`cargo test --locked`（13 項）與異動的三支 JavaScript 語法檢查均通過。

### 日檢作答照片按單讀取

`workspace` 只回傳 `has_photo`，不讀檔、不回傳照片位元組或存放路徑。歷史及單日點檢打開後才逐張呼叫 `record_answer_photo`，簽核者展開照片區才讀取；後端重查國別、部門、群組以及草稿歸屬。單張檔案遺失時照片端點回 404，工作區及其他紀錄仍可讀取。既有作答照片與表單參考照片仍是不同的資料與權限。

已開啟的本人草稿／退回件照片以帳號、國別、紀錄及題序分開暫存，供關頁後離線重開。未開過或瀏覽器沒有快取時，不保證能離線預覽。送件可引用主機上的原檔；只准同帳號、國別、設備、表單版次、日期、班別及題序的本人草稿／退回件。缺檔或錯誤引用會拒絕提交，不自動清掉照片。正式歷史照片不走此離線快取。

`daily-workflow` 及 `access-groups` 在新版 Windows Release（SHA-256 `4c6f91392c0769079a2753901ae899c05b21d7c6f67c7cdb72083a2ff1ec7095`）已通過：原草稿有照片、不同帳號不可讀草稿、離線關頁重開仍能預覽、補傳及退回再送時三筆紀錄共享同一原檔、錯日期引用遭拒、主管展開照片區可讀、跨國／跨部門拒絕、撤權即停止讀取，以及單張檔案遺失不影響工作區。證據：`%TEMP%\nes-daily-photo-v37-targets-8b05888115af413fbbc6e38ec7c6c075`。

上一版 v36 整套 20 套為 19 通過、1 失敗。`fire-attachment-offline` 首次登入前，Chrome 等待 `/form-report.css` 回應逾時，未到離線功能斷言。診斷中首頁與其他已列靜態資源回傳 200，僅該路徑未收到回應；尚未證明原因。原始證據保留在 `%TEMP%\nes-v36-full-64baa9c140bd445ea676f7ebbd79e9e0`，不視為完整通過。

進一步驗證：同一 v37 封裝 `backup` 與 `baseline` 通過。`legacy-forms` 首跑失敗在舊斷言要求工作區含照片原始字串；新版測試分別比對工作區 `has_photo` 與單張端點回傳的原始位元組，不省略任一照片。另修正同表不同題連續選擇照片時的非同步回呼守衛。v38（SHA-256 `32103914a43647680dedf1433906e3eb57a9bcd701a52fb41682cca13a5e401a`）重新封裝，20 套完整回歸原始證據 `%TEMP%\nes-daily-photo-v38-full-40c8ef0c8a8a44f4bfa7c40b03f5b24c`，全套已通過，見 [Windows v38 完整驗收](release-acceptance-v38.md)。
