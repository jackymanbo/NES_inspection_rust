# Windows v60：預防保養與換油歷史畫面

- 候選執行檔 SHA-256：`265b95ed349fed4fa69693247e18d034c2f974324821a9f56b623cc5dedc817f`。
- 套件與證據：`local-server/target/windows-test-v60-candidate-b045f0e9b23145bebcaa600461e19eff/`。正式測試包：`local-server/target/windows-test-v60`。修正測資後的完整 Windows 回歸 **28/28 通過（退出碼 0）**，見 `acceptance/full-run/summary.json`。
- 預防保養 QR18-04、換油 QR158-03 各有「歷史紀錄（唯讀）」。SQLite schema 32 保存每筆的舊設備識別，並用已存的表單版本判別種類，不依現行設備或現行範本。現行年度表與換油月格不再把其他部門的舊單算進去。
- 用同一執行檔實測 Chrome：模擬設備換部門並改名後，原部門仍可依年度查閱兩種舊單、原設備代碼及兩張參考照片；新部門無法查閱，畫面無儲存和確認按鈕。有效表單的單獨結果在 `acceptance/history-valid-form/summary.json`（退出碼 0）。初次指定組在缺少週期欄位的油品測資發生畫面錯誤（退出碼 1，`acceptance/targeted/summary.json`）；其他四套 `maintenance`、`specialty-access`、`legacy-forms`、`legacy-maintenance-archive` 各自通過。不合併成一輪全通過。
- Rust **14/14 通過**。實際 Windows 套件 v59 → v60（schema 31 → 32）升級通過：舊保養和換油內容不變，舊單識別可回填，新單保存識別且不可改寫；亦驗證離線補傳與舊版備份還原。見 `acceptance/upgrade-v59-v60.log`。

只在隔離資料模擬設備部門差異。此版沒有開放調撥，未定義同年度保養／換油的跨期接續，也沒有開放歷史畫面編輯或確認。
