# 預檢舊站 JSON 與照片副本

`preflight-legacy` 只讀取指定的本機檔案，不連線、不匯入、不建立 SQLite，也不會把帳號或密碼雜湊印出來。部分表單的寫入流程另見 [舊站表單離線匯入](legacy-form-import.md)。只在隔離環境檢查經授權取得的副本。若未取得副本，使用合成資料演練。

## 準備輸入

1. 將舊站「資料匯出」下載的 JSON 副本逐國分開。檔案使用 `country_code`、`exported_at`、`tables` 結構，不使用同畫面的 Excel。
2. 將照片副本放到一個獨立目錄，保留 `inspection_reference_photos.object_path` 的相對路徑。不要用簽名連結代替照片，也不要把憑證放進目錄。
3. 從 Windows 測試包目錄執行：

   ```powershell
   .\inspection-local.exe preflight-legacy C:\Migration\TW-export.json C:\Migration\photo-objects
   ```

## 判讀輸出

- `source_sha256` 是輸入 JSON 的指紋；同一副本和相同照片可重跑得到相同結果。`tables` 的 `0` 代表檔案有收錄空表，不等於未匯出該表。
- `missing_export_tables` 是舊站畫面可匯出而這份 JSON 未收錄的表。`missing_supplemental_tables` 是本機功能尚需另查的來源表，例如磅秤、消防日常與附件、跨國帳號及權限群組。缺表會列出，不會偽裝成空表。 其中 `preventive_maintenance_plans` 和 `preventive_maintenance_records` 是舊的獨立保養資料表，預檢會分開顯示缺少、零筆或有資料；它們不等同現行年度保養與換油的 `maintenance_records`，也不會被預檢寫入 SQLite。
- `reference_photo_index` 只檢查照片索引列了哪些檔案、大小及本機 SHA-256；缺檔或大小不符時，仍輸出報告但退出碼非 0。尚未驗證記錄內嵌照片是否完整引用索引、未被引用的照片、圖片實際內容或簽核關聯。
- `crane_department_comparison` 對照起重機歷史紀錄部門與同一份匯出中的設備部門。`different` 表示兩者不同，不代表資料有誤；匯入須保留原紀錄部門。`unresolved` 表示找不到設備或缺部門欄位，需查原資料。缺任一來源表時顯示 `null`，不是零筆。結果只列筆數，不列 ID。
- 舊站下載的帳號表不含密碼雜湊；`accounts_requiring_reset_plan` 是需規劃重設的帳號筆數，不會重設任何帳號。這個工具不接受明文密碼。
- 預檢通過不代表可切換。寫入 SQLite、補充資料／照片完整性、筆數及簽核對帳，需分開驗收。報告內含私有照片物件路徑，請與資料副本一起控管。

來源契約：`dist/admin-improvements.js` 的 `renderDataExport()` 產生 JSON；`backend/admin-tools.ts` 宣告可匯出的表、分頁及帳號欄位。匯出是逐頁查詢，不保證各表是同一交易時間點。
