# Windows 操作手冊

## 啟停與排錯

從專案根目錄執行。`start` 已開啟時只重新開首頁；`stop` 已關閉時不做任何修改；不帶參數會切換開關。

```bat
NES_inspection_rust.bat start
NES_inspection_rust.bat status
NES_inspection_rust.bat stop
```

- 密碼設定中斷：先確認服務已關閉，執行 `NES_inspection_rust.bat setup`。輸入的是本機測試密碼，既有帳號不重設。4 字元的規則只適用本機初始帳號；應用內新增／重設帳號有另外的密碼規則。
- 沒開瀏覽器：執行 `status`。若顯示 `Running`，手動開 `http://127.0.0.1:8790/`。
- 埠被占用：確認是哪個程式在監聽 `8790`，不要隨意停止別人的程式。BAT 不會殺掉既有程序。
- 啟動錯誤：看 `.run/service.err.log` 及 `.run/service.out.log`；不要傳送密碼或打包整個 `.run/`。若 Windows 信任原則阻止腳本，請先核對交接 ZIP 與執行檔來源，再按組織規範解除已核准檔案的封鎖，不必調低全機原則。
- 正在關閉：等待當前請求完成。BAT 只通知本資料夾啟動的 Rust 程序退出，不會強制終止。停止前先讓瀏覽器的待補傳完成。

## 備份與還原

以下在專案根目錄的 PowerShell 執行。先停止服務。建立 `backups` 父資料夾，但不要先建立本次備份的子資料夾。命令產出 SQLite、照片及校驗清單。

```powershell
.\NES_inspection_rust.bat stop
New-Item -ItemType Directory -Force .\backups | Out-Null
.\runtime\inspection-local.exe backup .\data .\backups\snapshot-01
.\runtime\inspection-local.exe verify-backup .\backups\snapshot-01
.\runtime\inspection-local.exe restore .\backups\snapshot-01 .\restored-data
```

還原到未存在的目錄，先用獨立埠驗證。不要覆蓋唯一一份 `data/`。

在新的 PowerShell 視窗從專案根目錄執行：

```powershell
$env:NES_TEST_DATA = (Resolve-Path .\restored-data).Path
$env:NES_TEST_PORT = '8791'
.\runtime\inspection-local.exe
```

保留原 `data/` 和備份，確認帳號、歷史及照片均正常後，再離線切換資料目錄。備份未加密；不包含瀏覽器尚未補傳的草稿。不將 `.env`、正式資料、資料庫、照片或日誌交接給開發者，除非另有核准的資料交付安排。
