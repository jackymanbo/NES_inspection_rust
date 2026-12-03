# Windows v64：保留起重機舊單部門的離線匯入

- 測試包：`local-server/target/windows-test-v64/`。執行檔 SHA-256：`0d8912c78aa0dfbf54b9f956cda79728de93e829c52a2e386abef93bea56bf78`。`SHA256SUMS.txt` 列出發佈檔案指紋。
- Windows 完整回歸 **32/32 通過，退出碼 0**。同一輪包含 Windows 啟動腳本、舊站資料匯入、原 HTML 表單、離線、權限及備份。見測試包內 `acceptance/full-run/summary.json`。
- v63 → v64 更新與還原 **退出碼 0**。SQLite schema 維持 32。隔離演練保留已簽紀錄及照片，離線待傳只寫入一次，舊執行檔能開啟從備份還原的資料。見 `acceptance/upgrade-v63.log`。
- 起重機歷史日檢及月檢的歸屬以來源紀錄為準，不用設備目前部門覆寫。匯入後，原部門仍可查舊單及其照片，新部門不能讀取或覆寫；跨國映射及部門不符的現行月檢範本仍拒絕匯入。

封裝資源另有獨立 HTTP 驗收（退出碼 0，`acceptance/packaged-shell.log`）：首頁引用的 95 個本機資源全在離線清單中，100 條快取路徑均由同一執行檔提供，回應的內容類型正確。此檢查不取代瀏覽器離線填報測試。

桌面 Chrome 對外 HTTP 和 HTTPS 受阻時，仍能透過 loopback 完成日檢基線（含磅秤、幹部和消防）、保養與換油、起重機、環境、消防附件 3 的離線送簽，以及廢料／報價。修正測試代理與 PowerShell 參數後，6/6 均為退出碼 0。見 `acceptance/browser-loopback-retest/summary.json`。原始阻擋配置誤攔本機、另外五套未收到有效旗標的結果保留於 `acceptance/browser-loopback-only/`，不計為產品失敗或通過。此驗證未更改 Windows 網路設定，也不等於限制 Rust 行程連線。

v64 只驗證合成資料及本機 Windows。正式調撥仍鎖定，LINE WORKS 未啟用。JSON 預檢的起重機部門比較欄位屬另一個候選，不在 v64 執行檔內。
