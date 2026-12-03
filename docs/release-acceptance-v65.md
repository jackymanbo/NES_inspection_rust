# Windows v65：起重機歷史部門匯入預檢

- 測試包：`local-server/target/windows-test-v65/`。執行檔 SHA-256：`7ddc4be6573cb5541ddfad3cc8f18c3bd76f2987f62f893dcddb08746f094b4a`。`SHA256SUMS.txt` 列出封裝檔案指紋。
- 完整回歸 **32/32 通過，退出碼 0**。見 `acceptance/full-run/summary.json` 與 `acceptance/full-final.exit`。v63 → v65 更新與還原退出碼 0，驗過已簽單及照片、離線待傳只寫入一次，以及用舊版開啟還原備份。原始輸出在 `acceptance/full-final.stdout`。
- `preflight-legacy` 可比較起重機歷史紀錄部門與匯出目錄的設備部門。報告分開列出相同、不同、無法對照的筆數。缺任一來源表時顯示 `null`。預檢不寫入 SQLite。
- 封裝資源獨立驗收也通過。首頁的 95 個本機資源均在離線清單中，100 條快取路徑均由封裝執行檔提供並回傳正確的內容類型。見 `acceptance/packaged-shell.log`。這不等同瀏覽器實際斷線填報的驗收。

另用同一 v65 執行檔，把含全部合成表單與照片的 SQLite 資料備份、驗證並還原至新目錄，再以還原後的副本跑 `legacy-forms`（退出碼 0）。透過原 HTML 開啟已換部門的起重機歷史月檢、保留原簽核名稱及照片內容；授權 API 仍讓原部門讀取，並拒絕目前設備部門讀圖或覆寫舊日檢。見 `acceptance/restore-all-imported/summary.json`。

v65 另跑新驗收規則下的 `packaged-shell` 和 `baseline`，兩套退出碼均為 0。基線在 Chrome 對外 HTTP(S) 受阻下驗證原表單、離線關頁、照片補傳與簽核衝突；證據為 `acceptance/final-package-gates/summary.json`。後續完整驗收清單為 33 套，這兩套加驗不併入 v65 原 32 套。

另提供可複製的 `local-server/target/NES-Inspection-Windows-v65.zip`。ZIP 只含執行檔、啟動腳本、操作與移轉說明，以及雜湊清單；不含 SQLite、照片或測試日誌。已解壓到新目錄，核對全部封裝檔案 SHA-256，並讓解壓後的啟動腳本實際建立測試帳號、登入和重啟。ZIP SHA-256 見同目錄的 `.zip.sha256`。

同一 v65 執行檔另完整重跑新版清單，**33/33 通過，退出碼 0**。此輪包含封裝資源檢查、從整庫備份還原後的歷史匯入驗收，以及 Chrome 對外 HTTP(S) 受阻的基線。見 `acceptance/full-33/summary.json`、`acceptance/full-33.exit` 與各套日誌。本輪與原 32 套保留為兩次獨立證據。

本版仍只使用合成資料，未開放正式跨部門調撥。
