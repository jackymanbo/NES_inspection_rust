# Windows 本機測試版 v49 候選：登入中切換語言

- 候選包：`local-server/target/windows-test-v49-candidate-c61eb7890ae24c4085adefc6a5063cde`。
- 執行檔 SHA-256：`da091075e035b33d6d3110d541a29eadd2e9ab7e7138dcc745f54ca906bb7e58`。
- `test-login-language.py` 在 v49 退出碼 **0**（`acceptance/login-race.log`）；同腳本在 v48 因語言切換把待回應中的登入按鈕重建為可再提交，退出碼 **1**（`acceptance/login-language-v48-red/`）。四個原專案 Node 測試退出碼皆 **0**（`acceptance/node-legacy-tests.log`）。完整回歸 **20/21 通過**，總退出碼 **1**；`legacy-forms` 未找到已匯入的起重機歷史，其他套件（含新登入競態測試）皆退出 **0**。原始證據在 `acceptance/full-run/`。v48 仍是這次測試後最新全套通過版。

登入尚在等待主機時，切換語言會更新頁面，但不會重建正在等候的登入視窗。登入成功會關閉同一視窗；失敗會依目前語言顯示錯誤、保留重試欄位；使用者先關閉視窗時，晚到的授權不會使該瀏覽器登入。

Chrome 測試實際暫留 loopback Rust 服務的三次登入回應：錯密碼後可重試、正確密碼後能立即操作工作區、關閉視窗後收到成功回應也不接收權杖。新增測試納入 `verify-release.py` 的常態完整驗收。

`legacy-forms.log` 顯示匯入紀錄先經同一套測試的 API 比對確認存在，但開啟起重機頁後 UI 預設選到沒有起重機的部門，沒有嘗試讀取歷史。v50 補上預設選取規則，另有固定空部門排第一的測試重現，不把本次失敗當作隨機重跑結果。
