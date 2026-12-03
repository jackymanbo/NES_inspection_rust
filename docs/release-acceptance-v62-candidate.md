# Windows v62 候選：調撥唯讀預檢與日檢寫入隔離

- 候選執行檔 SHA-256：`534edf67dbab850269d7e5ef6bd5daa0e050c748a154446a18e8b093e6a70944`；沿用 SQLite schema 32。
- 套件及原始證據：`local-server/target/windows-test-v62-candidate-1b66744d71734223963a92bfa655150b/`。指定套件 **3/3 通過（退出碼 0）**，見 `acceptance/targeted/summary.json`；Rust **14/14** 通過。
- `equipment_transfer_preview`：只有目前國別的不限定部門管理員可查詢。指定設備、同國且啟用的目標部門及預計生效日，可盤點原部門日檢草稿、待簽、退回、日期邊界、當年保養與換油、當月起重機日／月檢，以及指派張數。返回資料不含原單內容、照片或簽核人。測試驗證閏年、日期／國別／部門隔離及拒絕同部門；連續兩次預檢後，設備、指派、各類紀錄、稽核與回執均未被改動。
- 日檢 `record_save`：已觀察到同一帳號換部門後，用舊請求鍵可拿到原部門回執。候選版重查紀錄部門，並拒絕以新部門代填已有舊部門紀錄的日期／班別，或引用舊部門的草稿／退回照片。實測兩種舊單、同鍵重放、試圖用新鍵提交及既有照片；SQLite 和照片內容均不變。原部門未發生變更時仍可用同鍵取同一回執。

此候選沒有寫入或排程調撥，也沒有把其他部門的舊單轉給新部門。預檢以既有資料盤點，不能決定何時生效、如何路由退回補送，或如何處理同年度保養／換油與同月起重機月檢。v62 未列為完整驗收測試包。後續版本見 [v63 完整驗收](release-acceptance-v63-candidate.md)。

完整回歸 **29/30，退出碼 1**。唯一失敗為 `maintenance-history-ui`：Chrome 登入前 `Page.goto` 等候 `domcontentloaded` 逾時（30 秒），未執行該套的歷史資料斷言。原始證據：`acceptance/full-run/summary.json` 與 `maintenance-history-ui.log`。這次沒有瀏覽器網路紀錄可判定根因。
