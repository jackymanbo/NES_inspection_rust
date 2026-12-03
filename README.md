# NES_inspection_rust

設備點檢系統 Windows 本機交接版。後端使用 Rust，表單資料存 SQLite，照片存同一台主機的資料夾。前端保留 HTML、CSS、JavaScript。正常開啟不需 Python、Cargo 或 Supabase 帳號。

## 開啟與關閉

1. 把整個資料夾解壓到有寫入權限的位置。不要從 ZIP 預覽直接執行。
2. 雙擊 `NES_inspection_rust.bat`。首次啟動時依序設定 `operator`、`supervisor`、`admin` 的本機測試密碼。至少 4 個字元，最多 72 個 UTF-8 位元組；輸入時不會顯示字元。
3. 啟動成功後會開啟 `http://127.0.0.1:8790/`。管理功能用 `admin` 登入。只關瀏覽器不會停止後端。
4. 再雙擊同一個 BAT 停止服務。也可從命令列傳入 `start`、`stop`、`status`；若首次設定中斷，執行 `NES_inspection_rust.bat setup`，它只補建未建立的帳號。

資料位於根目錄的 `data/`。換版本前先備份；不要只複製 SQLite 而漏掉 `data/photos/`。本包預設不同於舊測試版的 `8787`，不會接手舊版的帳號或資料。其他電腦與平板不能直接連到這個 localhost 網址。

- [操作手冊：啟停、排錯、備份還原](docs/OPERATIONS.md)
- [開發交接：結構、編譯、測試、續做項目](docs/DEVELOPER-HANDOFF.md)
- [表單與功能移轉矩陣](docs/migration-matrix.md)
