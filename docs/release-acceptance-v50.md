# Windows 本機測試版 v50 候選：起重機表單預設選取

- 候選包：`local-server/target/windows-test-v50-candidate-e7cc8d1c2e9b4f958fcaa0d4b05f493e`。
- 執行檔 SHA-256：`0df4bfc93277529e7458c9ae3737e9ab38ca9f596968e26c9f6a1b9516d119fc`。
- 指定 `legacy-forms`、`login-language` 各自退出 **0**（29.68、6.91 秒），見 `acceptance/crane-and-import/`。同次 `crane` 因新測試忘了設定隔離管理員密碼而終止，腳本已補正；未把這次當成三套通過。
- 補正後，同一測試在 v49 確認預設選到 `000-no-crane`（`acceptance/crane-default-v49-red/`）；在 v50 已走完預設與手動選取的所有新斷言，後段重開 Chrome 工作階段時 `/form-languages.js` 未收到回應，完整 `crane` 該次仍退出 **1**（`acceptance/crane-default-green/`）。該次逾時根因尚未確認。
- 完整 Windows 回歸 **20/21 通過**，總退出碼 **1**。`crane`（22.79 秒）、`legacy-forms`（28.68 秒）、`login-language`（6.69 秒）在完整回歸中各自退出 **0**；`baseline` 重新開啟幹部主管的 Chrome 頁面時，`/crane-monthly-readable.css` 有請求事件而無回應事件，後續斷言未完成。見 `acceptance/full-run/`。目前最新全套通過版仍是 v48。

原本不論部門是否有可操作的起重機，一律優先取自己的部門或清單第一個部門；管理員因此可能看到空白表，已匯入的歷史也不會顯示。首次進入時，若自己的部門沒有符合條件的設備，v50 才從**已有查看權的部門**預選一個有設備的部門。明確選取空部門後會保留該選擇，切換日檢／月檢或重新整理不會替使用者改選。過期的非同步讀取也不能覆寫切換後的狀態。

## 其他驗證

- v48 → v50 停服務更新與舊版退回演練均通過；實際驗 SQLite schema 28、已簽歷史、照片位元組、重新登入後只補寫一次，以及獨立備份還原。退出碼 **0**，見 `acceptance/upgrade-v48-v50.log`。
- Rust 13 項測試及 `fmt --check` 通過，見 `acceptance/rust-tests.log`。
- 新增 [`tools/audit-local-shell.py`](../tools/audit-local-shell.py) 以隔離 loopback 主機與 Chrome 記錄首頁／快取階段。16 個新瀏覽器環境均成功取得 Service Worker 控制；3,152 個同來源請求均回 200，這一輪未重現另一次 `crane` 的靜態資源逾時。原始瀏覽器網路紀錄保留於 `%TEMP%/nes-v50-shell-audit-ea11d22a07f54bc2a47bb50d7229f831`；不能據此確認根因或宣稱逾時已修復。

可用 `NES_TEST_CHROME_NETLOG` 指向新的證據檔，對隔離 `smoke.py` 基線保留瀏覽器網路追蹤。新的 `baseline` 診斷執行與原始 21 套證據分開；不能用個別成功把原回歸改記為全套通過。

後續以相同 v50 SHA、開啟 Chrome 網路追蹤單跑 `baseline`，67.24 秒、退出碼 **0**；原始結果在 `acceptance/baseline-diagnostics/run/`。不覆寫原 20/21 的判定。
