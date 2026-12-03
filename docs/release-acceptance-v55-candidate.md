# Windows v55 候選：起重機舊月檢照片隔離

- 候選執行檔 SHA-256：`2350b4c772971c6e4fc4792a811f4475c4292e03d6ad1f0ed62e78c3625a852d`。
- 套件與原始證據：`local-server/target/windows-test-v55-candidate-3638ab0f41654864810ec4272fc4b31d/`。沿用 SQLite schema 30，不取代最後全套通過的 v53。
- Rust **14/14 通過**。使用實際上傳的 PNG、範本與已保存的月檢快照，分開設備現屬部門和月檢部門。原部門可開自己的舊單快照（含設備後來被封存），新部門、第三部門、錯設備與錯國皆被拒。新舊部門的現行範本權限沒有一起開放。
- Windows 指定回歸 **4/4 通過（退出碼 0）**：`crane`、`specialty-access`、`historical-department`、`legacy-forms`，見 `acceptance/targeted/summary.json`。

## 完整回歸與失敗對帳

整套 **22/23，退出碼 1**。`manufacturing` 在登入前因 `/fire-print.css` 導覽逾時而未跑到業務斷言。`acceptance/manufacturing-stall-derived.jsonl` 是 `manufacturing.netlog.json` 與 `manufacturing.log` 的對帳：Chrome 使用新連線，送 578 bytes，等約 30 秒沒在同一 socket 記到回應位元組；Rust 有同埠同路徑處理紀錄，`status=200 write=true`。`write=true` 只代表 `tiny_http::Request::respond` 回 `Ok`，不是 TCP 交付。已確認問題位置在瀏覽器收到回應之前，但未確認根因。不要把單獨通過的指定測試與整套合併計分。

此變更只處理指定舊紀錄的照片。正在使用的範本若仍引用同一張圖，使用者仍可依當前範本權限取圖，但不能冒用舊單 ID 取圖。未新增調撥功能，也不代表調撥後的起重機月表清單、簽核或同月接續已驗證。
