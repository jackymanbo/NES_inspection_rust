# Windows 本機測試版 v38：完整驗收

**20 套全數通過，執行退出碼 0。** 這輪未自動重跑。驗收使用獨立套件、暫存 SQLite、合成照片與資料、loopback 及桌面 Chrome。未接正式資料庫。

- 紀錄期間：2026-12-02 05:52:41 UTC+8 至 2026-12-02 05:58:30 UTC+8。
- 本機測試包：`equipment-inspection\local-server\target\windows-test-v38`。從資料夾執行 `.\start-local.ps1`；操作、備份及更新見包內 `WINDOWS.md`。
- `inspection-local.exe` SHA-256：`32103914a43647680dedf1433906e3eb57a9bcd701a52fb41682cca13a5e401a`。已比對持久位置的執行檔與實際驗收的獨立套件逐位元相同。
- 原始證據已隨測試包放在 `acceptance`：有 `summary.json`、每套日誌、執行檔和驗收腳本的 SHA-256。
- 補充檢查：Rust 13 項測試通過；四支既有 Node 測試通過（XLS 匯入、換油表匯出、批次簽核與原 TypeScript 路徑的合格簽核契約）。Node 測試不代替瀏覽器或 SQLite 整合測試，也不算入 20 套。

| 套件 | 退出碼 | 秒 | 原始日誌 |
| --- | ---: | ---: | --- |
| `preflight` | 0 | 0.84 | `preflight.log` |
| `legacy-forms` | 0 | 28.65 | `legacy-forms.log` |
| `backup` | 0 | 19.26 | `backup.log` |
| `daily-workflow` | 0 | 22.58 | `daily-workflow.log` |
| `catalog` | 0 | 23.49 | `catalog.log` |
| `maintenance` | 0 | 18.98 | `maintenance.log` |
| `scrap` | 0 | 15.54 | `scrap.log` |
| `calendar` | 0 | 9.56 | `calendar.log` |
| `manufacturing` | 0 | 14.10 | `manufacturing.log` |
| `navigation` | 0 | 12.59 | `navigation.log` |
| `accounts` | 0 | 22.38 | `accounts.log` |
| `access-groups` | 0 | 16.61 | `access-groups.log` |
| `specialty-access` | 0 | 5.55 | `specialty-access.log` |
| `dashboards` | 0 | 14.97 | `dashboards.log` |
| `fire-batch` | 0 | 8.96 | `fire-batch.log` |
| `fire-attachment-offline` | 0 | 11.27 | `fire-attachment-offline.log` |
| `crane` | 0 | 17.79 | `crane.log` |
| `environment-api` | 0 | 9.19 | `environment-api.log` |
| `environment` | 0 | 11.77 | `environment.log` |
| `baseline` | 0 | 64.41 | `baseline.log` |

## 追加驗收：起重機離線日檢批次

同一 v38 執行檔另以擴充後 `smoke.py` 跑 `--only crane`，24.05 秒、退出碼 0。主管離線排入兩台設備同日批次，關頁重開仍有兩筆。操作員先在線寫入第一台草稿；復線後原草稿未被覆寫，另一台送件成功，衝突留在裝置待確認。重送成功筆的同鍵回執仍回原單，SQLite 稽核只有兩筆合法寫入。

證據在測試包 `acceptance/crane-offline-batch/`，不覆寫原 `crane.log`，也不算入原本 20 套。增加案例後的兩次失敗分別為測試瀏覽器內容管理及佇列混有前一情境的項目；原始日誌保留在 `acceptance/crane-offline-harness-reopen/` 和 `acceptance/crane-offline-harness-shared-queue/`。通過的重跑使用獨立主管瀏覽器工作階段，未修改 v38 執行檔。

## 追加驗收：現行設備調撥保護

同一 v38 執行檔以擴充後的 `--only catalog` 跑 16.00 秒、退出碼 0。設備已有點檢及兩類指派時，管理員仍不能在編輯器變更部門；直接儲存與設備對照匯入均回 `409 equipment_department_locked`。SQLite 的設備、指派及稽核未變，舊單仍限原部門查看。這是保護行為的通過，不代表已實作調撥。

原始證據在 `acceptance/catalog-transfer-protection/`。前一次新增檢查的調撥斷言通過，但測試嘗試用未綁定的 Escape 關閉設備編輯器而逾時，保留於 `acceptance/catalog-transfer-harness-dismiss/`；重跑按畫面上的關閉鈕。

## 追加驗收：九類表單統計與國別切換

同一 v38 執行檔以擴充後的 `--only dashboards` 跑 15.78 秒、退出碼 0。用非空合成資料比對九類表單在 2024 年 1 月 29 日至 2 月 4 日的跨月週、2 月及全年統計。跨月週與全年均核對部門列及合計列；2 月 2 日休假不計入台灣工作日。用同一操作員在台灣與墨西哥來回切換，確認看板部門與二月日檢統計由台灣 `1/20` 換到墨西哥 `2/21`，再回到台灣 `1/20`，未顯示前一國資料。瀏覽器未發出外部請求。

正式重跑證據在 `acceptance/dashboard-periods-country/`；僅追加期間驗收的獨立通過證據在 `acceptance/dashboard-periods/`。第一次國別測試以英文期待只有繁中欄位的部門名稱，收到缺譯提示後失敗；原記錄在 `acceptance/dashboard-country-fixture/`，正式重跑改用有資料的繁中欄位，產品與執行檔未變。這些加驗不覆寫原 `dashboards.log`，也不算入原 20 套。

## 適用範圍與保護措施

- 適用本機測試，不是正式切換許可。實體平板、實體印表機、真實舊站匯出及內網 HTTPS 尚未實測；包內有操作步驟。沒有連線正式 Supabase、沒有傳送 LINE 訊息，也沒有實作 LINE WORKS。
- 移轉工具保留舊歷史及照片，真實匯出缺件及原憑證相容性沒有推定。首次啟用移入帳號需由管理員重設密碼。
- 設備有舊紀錄時的跨部門調撥仍有資料查看權風險，現版維持保護性拒絕。詳見 [C04 與差異](migration-common.md#設備調撥的原站差異)。

## 重跑

在 `equipment-inspection/local-server/` 用已有 Playwright 與桌面 Chrome 的環境執行 `python -u verify-release.py <套件內執行檔> <新證據目錄>`。指定 `--only` 只驗指定套件；不會被標成全套通過。
