# Windows v56：起重機歷史日／月檢查詢

- 候選執行檔 SHA-256：`bca096ad39e24bd5db82162587e949876c920be6373e211dcf08e724d4e2044f`。
- 交付包：`local-server/target/windows-test-v56`。完整 Windows 回歸 **24/24 通過（退出碼 0）**，見交付包 `acceptance/full-run/summary.json`；本次沒有重現瀏覽器偶發資源逾時。
- 套件與原始證據：`local-server/target/windows-test-v56-candidate-6f8103d825cf4c589004add5efd39271/`。沿用 SQLite schema 30。
- `crane_month` 的 `history_only: true` 會驗紀錄的部門權限，只回傳歷史日／月檢快照，不會附現行範本。不帶這個參數的既有查詢維持原行為。
- Rust **14/14 通過**。加上新斷言後，修改前可重現原部門查詢遭拒（`403`）；修正後通過。
- Windows 三套指定回歸 `crane`、`specialty-access`、`historical-department` 通過（退出碼 0；`acceptance/targeted/summary.json`）。新增的 `crane-historical-department` 套件透過 Windows 執行檔 HTTP API 另行通過（退出碼 0；`acceptance/crane-history/summary.json`）。

HTTP 測試先用 API 上傳照片、設定範本、寫入起重機日檢及月檢，再在隔離資料庫模擬設備換部門。舊部門取得原紀錄、照片及原範本快照，新部門取得現行範本但看不到舊單；其他國別沒有結果。既有寫入路徑沒有開放調撥或舊期間改單。此版尚未把歷史查詢接到畫面，也未驗證同月轉移的規則。

在 `equipment-inspection/local-server` 重跑套件驗證：

```powershell
python verify-release.py `
  target/windows-test-v56-candidate-6f8103d825cf4c589004add5efd39271/inspection-local.exe `
  <新的證據目錄> --only crane-historical-department
```
