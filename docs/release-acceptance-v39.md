# Windows 本機測試版 v39：完整驗收與側欄調整

- v39 候選執行檔 SHA-256：`6f0f5864a9ee63dc4a4d7bc08ee972bf30c7d2cf806a85f9fbd97d3ace26223e`。
- 本機測試包：`equipment-inspection/local-server/target/windows-test-v39`。已比對該目錄的執行檔與完整驗收使用的候選包 SHA-256 相同。
- `--only navigation`：v38 退出碼 1，桌面看板沒有分隔控制項；v39 退出碼 0，15.58 秒。兩次的實際腳本雜湊、日誌及結果在本機包 `acceptance/sidebar-v38-before/` 和 `acceptance/sidebar-v39-check/`。

Chrome 驗證原側欄以滑鼠拖曳、方向鍵調寬、Home／End 到上下限、Enter／雙擊還原。手動設定在頁面切換及完全離線重新載入後仍保留。窄視窗隱藏分隔線但保留原導覽，列印媒體不顯示分隔線，無外部請求。未使用實體觸控裝置。此次未接回原站獨立捲動。

## 完整回歸

2026-12-02 06:20:36 至 06:26:26（UTC+8），`verify-release.py` 完整跑 **20 套、退出碼 0**，`full_suite_passed: true`。原始 `summary.json`、每套日誌、實際腳本的 SHA-256 和退出碼存於本機包 `acceptance/`。使用隔離的合成資料、暫存 SQLite／照片及 loopback，沒有動到正式系統。v38 結果獨立保留於 [v38 驗收](release-acceptance-v38.md)。
