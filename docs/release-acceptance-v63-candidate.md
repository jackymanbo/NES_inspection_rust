# Windows v63：原設備畫面的調撥預檢

- 執行檔 SHA-256：`f431db3467510a5946458b1d405d7e398acb0d520b75477be71a745d675a8d34`。SQLite schema 仍為 32。
- Windows 測試包：`local-server/target/windows-test-v63/`。完整回歸與更新演練通過後，已核對複製後的執行檔和回歸收據雜湊。原始套件與證據保留在 `local-server/target/windows-test-v63-candidate-a9bf48f3e44b4f4a9b310e1c42d8bb1e/`。
- 設備編輯器提供四語的唯讀預檢。只有符合國別及管理權限的帳號能查詢。目標清單只包含同國啟用的其他部門。改日期、改部門、收起面板或離開編輯器會清除舊結果。一般編輯仍不能變更設備部門。
- 指定回歸 **4/4，退出碼 0**（`acceptance/targeted/summary.json`）。桌面 Chrome 驗證鍵盤展開、兩個日期的盤點結果及清除行為。測試比對 API 動作與 SQLite 前後內容，未發生調撥寫入。`equipment-transfer-preview-ui.netlog.json` 和 `catalog.netlog.json` 均已保留。
- Rust 單元測試 **14/14**。既有 MSVC 工具鏈的 `cargo fmt --check` 通過。

## 完整回歸與更新

- Windows 完整回歸 **31/31，退出碼 0**（`acceptance/full-run/summary.json`）。v62 登入前逾時的 `maintenance-history-ui` 在這一輪通過。共保留 22 份個別 Chrome NetLog。
- v60 → v63 更新與還原，**退出碼 0**（`acceptance/upgrade-v60-v63.log`）。SQLite schema 仍為 32。實測既有簽核歷史與照片內容不變、舊版離線待傳在新版只寫入一筆，並用舊執行檔開啟已還原的備份。
- 首頁診斷另跑 **40/40，退出碼 0**（`acceptance/shell-fresh-blocked/` 與 `shell-fresh-blocked.log`）。桌面 Chrome 每輪使用新 context、停用 Service Worker，均在門檻內進到登入畫面。未重現逾時，不代表根因已修。
- Node 來源檢查另跑 **4/4，退出碼 0**（`acceptance/node-source-checks.log`）。舊批次簽核測試原先未載入畫面共用的 `dailyRecordEquipment` 而停止。修正測試載入方式，檢查 180 筆的預覽設備代碼，保留成功、首筆錯誤和工作階段過期的原斷言。沒有更動測試包執行檔。

正式調撥未啟用。預檢不移交舊單、照片或簽核，也不針對跨期作業作出歸屬決定。
