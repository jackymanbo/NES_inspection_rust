# Windows 本機測試版 v44 候選：管理資料分頁匯出

- 候選包：`equipment-inspection/local-server/target/windows-test-v44-candidate-audit-60f9f9bc9ebc46069e77327e211f6add`。
- 執行檔 SHA-256：`92ee7ade81de60c1383fd4cc20374182601572432f8b95232fb55720f28ef1ee`。
- `--only legacy-forms` 最終退出碼 0（29.16 秒）；完整回歸 **18 通過、2 失敗**，原始退出碼 1。已通過全套的版本仍為 [v43](release-acceptance-v43.md)。

「資料匯出」選單一資料表後可選擇分頁，填起始列和每頁列數（1–500），下載 JSON 或 Excel。檔名包含起始列；JSON 與 Excel `export_info` 包含實際分頁資訊。API 以資料表既有順序回傳同國列、總列數和下一頁起點，拒絕負數、非整數、過大的每頁列數、全表匯出搭配分頁，以及非管理員。每次下載是獨立交易，期間有編修時，不能把多次分頁當成一致快照。原本不分頁的完整匯出保留。

Chrome 下載一張表的第一頁 JSON 與第二頁 Excel，重新開檔驗證兩頁各有正確紀錄、不混入前頁，以及跨國資料不出現。另驗分頁到結尾、超過末頁回空、讀取稽核表下一頁不會再往同一資料表新增一筆該頁稽核；依舊版規則由第一頁記錄匯出啟動。測試使用合成舊資料，沒有對外發送資料。

原始證據在候選包 `acceptance/`：`v43-paged-export-red/`（未拒絕無效分頁）、`v44-export-audit-red/`（早期候選包會因連續讀頁增加稽核總筆數）、`v44-export-audit-final/`（最終通過）。亦保留初始 Excel 檔斷言調整和一次 Chrome 首頁逾時的原始紀錄。

## 完整回歸結果

`acceptance/full-run/` 保存完整 20 套摘要與日誌。`scrap` 入口等待兩個 CSS 回應逾時，`baseline` 等待首頁載入逾時；未完成這兩套，不以其他通過結果代替。包含本功能的後續 [v45 候選](release-acceptance-v45.md)另跑完整回歸。
