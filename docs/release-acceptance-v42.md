# Windows 本機測試版 v42：完整驗收與唯讀專項表單

- 本機包：`equipment-inspection/local-server/target/windows-test-v42`。已比對複製後的執行檔 SHA-256。
- 執行檔 SHA-256：`65655e11b9d5ce55b5cdd867ed93d498186506fbbea24654c531d02ab17657ff`。
- `--only specialty-access --only crane --only dashboards` 均退出碼 0；另將合成月檢補上歷史題目快照後，`--only specialty-access` 再驗表單及私有照片，11.53 秒、退出碼 0。

用受群組管理的跨部門主管在 Chrome 打開磅秤、廢料、環境點檢與設定、起重機日／月檢。可見選項只限授權部門，已填資料可讀，不能編修。修正前，唯讀起重機介面仍標示「輸入檢點」並允許開空白日；現在有紀錄顯示「查看點檢紀錄」，可查原作答及月檢照片，沒有紀錄則不會提供填報入口。撤權並重新整理後，六個入口消失。直接 API 的拒絕、照片授權與另一國別的存取不變，沒有修改授權邏輯。

證據在本機包 `acceptance/`：`specialty-ui-old/` 是 v41 重現；`specialty-ui-v42/` 是三套指定驗收；`specialty-ui-v42-snapshot/` 是具照片快照的最終指定測試。`specialty-ui-first/` 保留較早把「可查看」誤當「不得開啟」的測試結果。不以這組跨部門唯讀畫面代稱所有角色和表單組合都已測完。

## 完整回歸

2026-12-02 06:49:19 至 06:55:13（UTC+8），`verify-release.py` 完整跑 **20 套、退出碼 0**。原始摘要 `full_suite_passed: true` 與每套日誌和腳本雜湊在本機包 `acceptance/` 根目錄。使用暫存 SQLite／照片、合成資料與 loopback。上版另見 [v41](release-acceptance-v41.md)。

## 加驗：年度保養與消防三表

同一 v42 執行檔、擴充後的 `--only specialty-access` 退出碼 0，12.20 秒。不算入前述 20 套。Chrome 以唯讀主管開啟授權部門的年度保養原單（保養人、備註）與消防日常、附件 2、附件 3 的既存草稿，均無新增／儲存／簽核入口。消防清單無未授權部門與另一國的資料；撤權並重新整理後，保養及消防入口也消失。最終證據在 `acceptance/fire-maintenance-clean/`。較早兩次分別用起重機作保養設備、未先關閉第二層保養視窗而失敗，保留於 `fire-maintenance-ui/`、`fire-maintenance-pump/`。這組加驗沒有改動產品程式，也未加驗換油畫面的跨部門角色。

## 加驗：換油、幹部與起重機月檢範本

同一 v42 的擴充 `--only specialty-access` 退出碼 0，13.72 秒。換油唯讀主管能看 QR158-03 原單，在未填月份的兩個新增按鈕都不可操作，沒有編修項目、儲存或確認入口；另一個同國部門的設備不在清單。幹部表可查原紀錄但不能變更或儲存；起重機月檢設定只顯示授權設備和參考照片，不能編輯。撤權後，換油、幹部與起重機範本入口消失；舊資料沒有被改寫。這次不修改二進位、也不算入原 20 套。原始結果在 `acceptance/oil-cadre-template-final/`；較早的兩次嚴格定位失敗及撤權未含換油的通過結果亦保留。

## 加驗：v41 更新到 v42、補傳與回復

在同一個測試網址，先以 v41 建立一張帶照片的已簽核日檢，另外在原瀏覽器離線送出一張夜班點檢。停服務後以 v41 備份，再以 v42 驗證備份並還原到另一個目錄。以 v42 啟動原測試資料目錄；舊工作階段失效，未經重新登入不補傳。用原操作員帳號重新登入後，夜班點檢只寫一筆。重送相同請求仍回原 ID，只有一筆回執與一份新增照片，已簽日檢仍保留原 ID、簽核人、時間及原照片。

最後，用 v41 開啟**從更新前備份還原的目錄**，以主管帳號從歷史重新打開原照片。兩邊都是 SQLite schema 28，這不是跨 schema 降版測試；不建議用舊程式去打開已由新版本寫入的資料。主機備份不含瀏覽器待補傳佇列，因此要保留原瀏覽器設定檔。

退出碼 **0**。證據在 `acceptance/upgrade-confirmed/`；兩次早期失敗分別揭露重啟需重新登入，以及一般日檢應驗交易回執而非 `daily_audit`，保留在 `upgrade-initial/`、`upgrade-relogin/`。不算入原 20 套。從 `equipment-inspection/local-server/` 重跑：

```powershell
python -X utf8 -u test-windows-upgrade.py target/windows-test-v41/inspection-local.exe target/windows-test-v42/inspection-local.exe
```
