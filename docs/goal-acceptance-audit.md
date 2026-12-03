# Rust／SQLite 本機移轉結案檢核

範圍以[原移轉計畫](rust-sqlite-goal.md)為準。判定依 v65 封裝與其原始驗收收據，不把後續單獨加驗算進原來的完整回歸。正式跨部門調撥尚未驗收，不能結案。

| 原計畫 | 目前可驗證的交付 | 未結案或不列入本機門檻 |
| --- | --- | --- |
| 0：來源與範圍 | [共用作業清單](migration-common.md)、[專項表單清單](migration-specialty.md)和[總矩陣](migration-matrix.md)對照來源、Rust 實作與作業驗收。 | 動態路由不能只用字串盤點當作驗收；以原介面及 API 的執行結果為準。 |
| 1：SQLite、權限及照片 | v65 空資料啟動、v63 更新、同日同班多設備、各國與部門授權、私有照片與簽核歷史有證據。見 `windows-launcher`、`catalog`、`access-groups`、`specialty-access`、`historical-department`、更新與還原收據 的驗收說明。 | 正式來源未提供的原始部門不能推測；日檢和年度保養舊匯出有此限制。 |
| 2：日常點檢與待補傳 | `daily-workflow`、`daily-history-ui`、`daily-bulk-history`、`baseline` 驗證草稿、照片、補登、簽核、重送、版本衝突及重開再同步。 | 正式調撥發生時，按原日期路由未完成的離線工作尚未實作。首次完全離線登入、未按儲存的內容不屬已建立的待補傳。 |
| 3：共用管理 | v65 的 `catalog`、`accounts`、`navigation`、`manufacturing`、`calendar`、`maintenance`、`legacy-forms` 驅動既有入口、管理匯入匯出及批次作業。 | 一般設備編輯和匯入仍明確拒絕變更既有設備部門。調撥唯讀預檢已驗，但不算寫入流程通過。 |
| 4：專項表單 | 幹部、起重機日／月與範本、環境、消防三表、磅秤、廢料及報價均有 v65 的原畫面或 API 流程，以及逐表權限及報表證據。各表的離線、簽核與列印分支見[專項表單清單](migration-specialty.md)。 | 調撥年度的保養／換油拆分，以及同月既有起重機月檢的接續未驗。不以 Chrome PDF 代替實體列印。 |
| 5：資料移轉與復原 | v65 `preflight`、`legacy-forms`、`legacy-maintenance-archive`、`backup` 驗證合成 JSON、交易演練／重跑、照片及歷史。`restore-all-imported` 再從還原後副本開啟原表和歷史照片。 | 正式來源的匯出格式、實際帳號及資料完整性未驗；工具不遷入舊密碼雜湊。正式資料相容性不列為本機合成驗收門檻。 |
| 6：Windows 交付 | [v65 測試包與驗收報告](release-acceptance-v65.md)對應執行檔 SHA-256、新版 33 套完整回歸與更新還原。封裝啟動腳本、備份及操作說明已交付。 | 尚未在真實廠內網、實體平板及印表機驗證。Chrome 封鎖外部 HTTP(S) 是瀏覽器行為測試，未更改 Windows 網路或限制 Rust 行程。 |
| LINE | 依 [ADR 0005](adr/0005-defer-notification-integration.md) 保留原始碼，不啟用通知或 LINE WORKS。 | 明定暫緩，不影響本機填報。 |

正式調撥規則已確認，實作順序與本機驗收門檻見[跨部門調撥：實作與驗收](equipment-transfer-implementation.md)。不可藉由改寫設備部門，把其他部門的既有單、照片或簽核一併移交。結案前需用隔離測資跨過生效日、年度與月份，驗證原部門的舊單與待辦及新部門的第一筆作業，並檢查重試及退回不會形成重複紀錄或擴大資料權限。
