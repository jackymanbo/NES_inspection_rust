# Windows 本機測試版 v51 候選：舊保養預檢與網路診斷

- 候選包：`local-server/target/windows-test-v51-candidate-e9bcfa55e0624a14be80a5331ae27eba`。
- SHA-256：`f3cd9720561a89b4cae0247e09d795517a5a7304b08e91a46ca87f04953f13a4`。
- `preflight` 指定驗證退出 **0**，見 `acceptance/preflight-green/`；同一測試在 v50 退出 **1**（漏報 `preventive_maintenance_records`），見 `acceptance/preflight-v50-red/`。新增測試確認舊計畫及其紀錄分別計數，錯國資料拒絕，預檢不建立 SQLite。沒有實際舊欄位定義或資料副本，不宣稱兩張舊表已轉為現行保養表。
- 首次完整回歸 **20/21**、總退出碼 **1**。`backup` 也使用基線 Chrome 啟動器，先寫入原本只給 `baseline` 的追蹤檔；`baseline` 因拒絕覆寫檔案，在瀏覽器啟動前停止。這是測試工具的檔案分派問題，不是另一次網頁逾時。已將 `NES_TEST_CHROME_NETLOG` 限定傳給 `baseline`；重跑 `acceptance/full-run-scoped/` 仍是 **20/21**、總退出碼 **1**，這次 `baseline` 63.91 秒通過，`backup` 在重啟服務後重開頁面等待 30 秒逾時，未到還原斷言。兩次原始收據皆保留。

瀏覽器可透過 `NES_TEST_CHROME_NETLOG` 捕捉基線，Rust 的 `NES_TEST_HTTP_TRACE=1` 只在明確開啟時輸出 loopback 連線埠、路由種類、回應狀態與主機送出時間，不記錄內容、憑證、查詢字串或檔案路徑。附加的 [`inspect-shell-netlog.py`](../tools/inspect-shell-netlog.py) 只輸出本機 GET 的事件摘要，能按瀏覽器來源埠對照 Rust 收送記錄。用 v50 診斷建置連續執行三次基線皆通過，已確認成功資源可跨兩份追蹤對帳；仍未捕捉到失敗當下的雙方紀錄，不能據此宣稱逾時已修復。

- `trace-opt-in.txt`：預設不產生追蹤；開啟後 `/app.js` 的回應原始位元組相同，合成查詢字串未入誌。
- `rust-tests.log`：13 項 Rust 測試通過；`fmt --check` 也通過。
- `upgrade-v48-v51.log`：隔離 v48 → v51 更新及舊版復原演練退出 **0**，確認已簽日檢、原照片、備份與一次離線補送保持正確。沒有取代或開啟正式資料庫。

後續 `backup-transport` 三次完整通過，第四次開頁成功、但另一次 `backup` CLI 執行逾時（20 秒）；與頁面未收到靜態資源是不同症狀，不合併為同一根因。測試工具現在支援 `verify-release.py --chrome-netlog`，讓 `backup`、`baseline` 分開錄製自身追蹤。
