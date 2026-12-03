# Windows 本機測試版 v43：完整驗收與重匯照片對應

- 本機包：`equipment-inspection/local-server/target/windows-test-v43`，已比對複製後的執行檔 SHA-256。
- 執行檔 SHA-256：`29ece38008e82d1fb78fd1991b528bb914732c1dd7d74c1f1553a4a108029445`。
- `--only catalog` 最終退出碼 0（16.72 秒）；同執行檔的 `maintenance`、`legacy-forms` 各退出碼 0。Rust unit tests 13 項通過。

v42 使用題目名稱比對，會把兩個同名但標準不同的項目誤判為照片歧義而拒絕重匯。同一案例在 v43 依原站的四語內容比對名稱、標準、方法與週期；若整組文字改動，只有匯入前及匯入後的繁中項目名稱皆唯一時才沿用照片。相同完整內容對到兩個不同照片 ID，仍拒絕整批交易。明確清除照片不走推測配對。

以合成資料透過真實 Rust API 驗證三張照片保留正確對應：兩個同名項目交換順序、第三個項目重新翻譯；重匯相同內容不新增版次。Chrome 用項目照片管理實際載入三張圖。無法判定的批次拒絕，前一筆一併回滾；有權管理員可明確清除照片。未連正式資料庫。

證據在本機包 `acceptance/`：`v42-photo-regression/` 是舊版重現，`catalog-confirmed/` 是最後一次通過；`initial-targets/` 含其他兩套通過，也保留早期測試取用非必填欄位而失敗的目錄測試；`fixture-before/` 是初版缺必填設備名稱的結果。上述都不算已完成全套回歸。

## 完整回歸

2026-12-02 07:18:52 至 07:25:03（UTC+8），`verify-release.py` 完整跑 **20 套、退出碼 0**。原始 `full_suite_passed: true`、逐套日誌與腳本 SHA-256 在本機包 `acceptance/`。使用合成資料、暫存 SQLite／照片、loopback。上版另見 [v42](release-acceptance-v42.md)。
