# Windows 本機測試版 v52：舊保養唯讀封存

- 測試包：`local-server/target/windows-test-v52`。
- SHA-256：`8967c6b5fe5da34f2eda69babe6e4c61411cb8d18ee9f6f2ce69ec02847816b8`。
- 特定升級與封存驗證退出 **0**（`acceptance/legacy-maintenance-upgrade-confirmed.log`）：由 v51 實際建立 schema 28、匯入既有稽核，再用 v52 升級至 schema 29。舊稽核不變；兩張舊保養表完成預演不寫入、原值回讀、父子與國別限制、失敗不殘留、重跑不重複、管理員限權匯出、獨立備份還原。現行年度保養／換油工作區不新增任何紀錄。
- 完整 Windows 回歸 **22/22 通過**，總執行及各套退出碼皆 **0**，含新的 `legacy-maintenance-archive`。正式舊站資料未取得，尚未實際切換。日誌在 `acceptance/full-run/`，複製後已確認執行檔 SHA-256 一致；本次開啟隔離 Rust HTTP 診斷，兩份 Chrome 網路追蹤保留於候選包 `local-server/target/windows-test-v52-candidate-7b7076053ee1414180a34b7310adef44/acceptance/full-run/`，未宣稱偶發逾時已修復。

此版對不知道用途的舊欄位保留來源 JSON，不推測其業務含意，不製造本機人員、設備或部門關聯。內嵌照片的來源需先分離，工具拒絕有內嵌圖或憑證的資料，不會默默丟棄。說明見 [舊站表單離線匯入](legacy-form-import.md#封存舊版獨立預防保養計畫與紀錄)。

## 追加驗證

- `acceptance/legacy-maintenance-ui.log`：以同一支 v52 從 v51 升級，再還原到空資料目錄。Chrome 以原資料匯出介面分別下載兩張舊保養表，逐欄比對 JSON，退出 **0**。這是比完整回歸中的 API 套件多一段 UI 的獨立加驗，不混算。
- `acceptance/upgrade-v48-v52.log`：一般日檢資料由 schema 28 升級至 29，含已簽單、原照片、尚未補傳的離線單、備份驗證與用舊執行檔退回。退出 **0**，已簽歷史不變，離線單只補寫一次。
- `acceptance/rust-tests.log`：13 項 Rust 測試與格式檢查通過。
- `tools/audit-local-shell.py --restart` 在隔離的同一埠重啟 15 次，沿用同一個 Chrome 頁面且不啟用 Service Worker。1,440 個同來源請求無未完成紀錄；這次沒有重現偶發頁面逾時，不證明根因已消失。原始追蹤保留在 `%TEMP%/nes-v52-shell-restart` 開頭的實驗目錄。
