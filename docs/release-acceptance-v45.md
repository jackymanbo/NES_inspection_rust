# Windows 本機測試版 v45：SQLite 資料庫狀態

- 測試包：`equipment-inspection/local-server/target/windows-test-v45`。
- 執行檔 SHA-256：`bc53fe926b430397314a7afb7875452ba75982ae95629ad4eec7c9ee0adb7ae1`。
- `--only legacy-forms --only navigation` 均退出碼 **0**（33.33 秒、16.18 秒）。原始證據在 `acceptance/v45-status-green/`，v44 缺少端點的比較在 `acceptance/v44-status-red/`。完整回歸 **20/20 全通過**，每套及總執行退出碼皆為 **0**。原始紀錄及 SHA-256 在 `acceptance/full-run/summary.json` 與同目錄日誌。候選包測完後複製為測試包，已核對執行檔雜湊一致。

原站「資料庫連線」改成本機「資料庫狀態」。管理員可看到實際 SQLite schema 版本、查詢時間、目前國別，以及含主要表單的 15 個資料表筆數。這是讀取摘要，不是完整性掃描；不回傳資料庫路徑、憑證或外部連結。

已驗證主管直接呼叫會被拒絕，並逐表比對狀態與實際匯出。Chrome 驗證台灣日檢筆數為 `3`、切到越南為 `0`，並確認切回後顯示台灣狀態（合成資料）；未向外部發送請求。
