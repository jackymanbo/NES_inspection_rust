# Windows v58 候選：設備日檢舊單與單筆簽核

- 候選執行檔 SHA-256：`15db0e8d489902834caf90364c2f06b71b826b21c5374588ec8755a4d9f680a2`。
- 套件與原始證據：`local-server/target/windows-test-v58-candidate-882b4f7355294c22b95b5cf6b8e937b2/`。
- Rust **14/14**、指定 Windows 回歸 **5/5** 通過，指定回歸含日檢畫面與流程、權限群組、舊表離線匯入及舊保養封存。
- `daily-history-ui`：只在隔離 SQLite 改設備現屬部門與設備代碼。v57 的舊部門歷史清單找不到舊單；v58 可用原設備代碼 `TEST-01` 找回舊單、看原照片並在原簽核頁核准。新部門即使持有現行設備，也看不到舊單或其簽核操作。`acceptance/daily-history-v57-negative/` 和 `acceptance/targeted/` 保留兩次原始結果。
- v57 → v58 實際套件升級（退出碼 0）：SQLite schema 30 → 31。既有簽核和照片不變，設備識別成功回填，新離線補傳只建一筆且保存識別；直接修改既有的設備識別被拒。備份還原後可用舊套件查看原單及照片。見 `acceptance/upgrade-v57-v58.log`。

完整回歸 **25/26（退出碼 1）**。`manufacturing` 在業務斷言之前等待 `/crane-monthly-readable.css` 逾時。瀏覽器使用新連線，沒有收到回應位元組；Rust 記錄同 socket、同路徑處理為 `200 write=true`。原始 Chrome 與 Rust 對帳見 `acceptance/manufacturing-stall-derived.jsonl`；根因未確認。

Schema 31 只保存作答時可見的設備代碼、名稱與組別 ID。早期日檢用升級當時的設備資料回填，不推造先前改名或調撥的歷史。批次簽核、退回補送、跨部門調撥生效及跨期續作不屬於本次已驗證行為。候選整套通過前不取代 v57。
