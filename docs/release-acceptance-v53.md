# Windows v53 測試版：保存紀錄部門歸屬

- 測試包：`local-server/target/windows-test-v53`。
- 執行檔 SHA-256：`4dd99c79f48754d8d8f4435ad781e99cdbe8495a5771ec3d13f41075c82d9021`。
- **v52 → v53 實際套件升級通過（退出碼 0）**：SQLite schema 29 → 30。原日檢簽核、照片位元組、預防保養與換油原單不變；升級後新增的日檢、保養、換油均保存部門。舊版離線日檢重新登入後補傳，同一請求不多建單或照片。獨立目錄還原 schema 29 備份後，舊執行檔仍能打開原單與照片，原保養及換油也仍在。見 `acceptance/upgrade-v52-v53.log`。
- SQLite 拒絕跨國歸屬的新增，以及清空或改寫既有紀錄部門、改設備或國別。既有紀錄的部門以升級當時的設備部門回填，不推造原站的調撥歷史。
- Windows 整套回歸 **22/22 通過（退出碼 0）**，見 `acceptance/full-run/summary.json`。`catalog.log` 驗證一般設備編輯及設備匯入仍拒絕跨部門改動，且無副作用。Chrome NetLog 保留在同 SHA-256 的候選包 `local-server/target/windows-test-v53-candidate-e3209399e35d44119369fa24027aae57/acceptance/full-run/`。本次沒有重現 v50／v51 的偶發資源逾時，不代表根因已修。
- Rust 單元測試 **13/13 通過（退出碼 0）**，見 `acceptance/rust-tests.log`。

本版不變更日檢、保養、照片與簽核的查閱權限。設備編輯及匯入仍禁止跨部門調撥。原部門歷史資料與同年度、同月跨部門作業的規則，見[共用作業清單](migration-common.md#設備調撥的原站差異)。

## 重跑 v52 → v53

在 `equipment-inspection/local-server` 使用已安裝 Playwright 的 Python 及桌面 Chrome。把兩個參數指向不同版的封裝執行檔：

```powershell
python test-windows-upgrade.py `
  target/windows-test-v52/inspection-local.exe `
  target/windows-test-v53/inspection-local.exe --expect-department-upgrade
```

測試只用暫存資料與本機埠。正式 Supabase、正式資料、實體平板及印表機未驗；未啟用 LINE 或 LINE WORKS 通知。
