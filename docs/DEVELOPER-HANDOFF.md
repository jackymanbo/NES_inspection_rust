# 開發交接

## 來源與交付範圍

來源是 `leolin1988/nes` 的 `equipment-inspection`，原工作區 Git 基準為 `eef0c1a6130969191ee2e05a78fe41216a7a1ffb`。此包是含本機異動的獨立快照，不是該 Git SHA 的原樣匯出。舊雲端 TypeScript、Supabase SQL、Git 歷史及正式資料不在交接包。歷史文件若連到舊雲端原始碼，請從原儲存庫對照。`dist/` 保留前端資源，部分舊 JS 隨快照保留做對照；不要把 `dist/index.html` 當成可獨立部署的本機入口。

| 路徑 | 用途 |
| --- | --- |
| `local-server/src/main.rs` | HTTP、API 派送、帳號初始設定、內嵌首頁及靜態資源清單。從此處追查實際送給瀏覽器的 HTML 與檔案。 |
| `local-server/src/migrations/` | SQLite 逐版遷移；交接版 `SCHEMA_VERSION` 為 33。 |
| `local-server/src/` | 日檢、保養、起重機、消防、環境、磅秤等 Rust 模組；也含少量只在本機載入的 JS/CSS。 |
| `dist/` | 原有表單畫面和共用 HTML、CSS、JavaScript、圖片與試算表範本。 |
| `scripts/control.ps1` | BAT 的啟停、首次帳號提示、程序識別與 HTTP 就緒檢查。 |
| `runtime/` | 隨附可執行的 Windows x64 Rust 二進位。 |
| `data/`、`.run/` | 執行時自動建立。前者是 SQLite 與照片，後者是程序狀態和日誌。 |
| `local-server/*.py`、`tools/` | 開發驗收工具。一般使用不用 Python；部分瀏覽器驗收才需要 Playwright。 |

## 編譯、試跑與發布

使用 Windows x64、Rust `stable-x86_64-pc-windows-msvc`、Visual Studio C++ Build Tools 與 Windows SDK。第一次編譯需取得 `Cargo.lock` 所指的相依套件。使用下列指令建置並跑 Rust 測試。

```powershell
cargo +stable-x86_64-pc-windows-msvc test --locked --manifest-path .\local-server\Cargo.toml
cargo +stable-x86_64-pc-windows-msvc build --release --locked --manifest-path .\local-server\Cargo.toml
```

更新執行檔前，停止 BAT 啟動的服務，並保留上一個版本與已驗證的資料備份。

```powershell
.\NES_inspection_rust.bat stop
Copy-Item .\local-server\target\release\inspection-local.exe .\runtime\inspection-local.exe
.\NES_inspection_rust.bat start
```

驗證 BAT 啟停時，先確認本機 `8790` 沒有服務。執行 `python .\scripts\verify-windows-control.py`；它使用暫存資料夾，不會動到交接目錄的 `data/`。測試以安全輸入替身提供四字元密碼，不需手動輸入。

變更功能後，先跑指定案例，再用 Release 執行檔跑完整驗收。Python 驗收程式需要 Python 3.11 以上。瀏覽器用例需要 Python Playwright 與桌面 Chrome；測試使用隔離資料。原版 `local-server/package.ps1` 也能打包開發驗收所需的舊式前景啟動腳本，不會替換本包的 BAT。

```powershell
python -m pip install playwright
.\local-server\package.ps1 -Destination .\local-server\target\handoff-qa
python .\local-server\verify-release.py .\local-server\target\handoff-qa\inspection-local.exe .\local-server\target\handoff-qa-evidence
```

打交接包時排除 `data/`、`.run/`、備份、`local-server/target/`、帳密與快取。更新 `runtime/SHA256SUMS.txt` 並記錄實際重跑結果。不要把舊版結果當成本版本結果。

## 接手後的順序

1. 閱讀[移轉矩陣](migration-matrix.md)與[跨部門調撥規則](equipment-transfer-implementation.md)。原 Windows v65 的 33 套驗收是歷史基線，不是這個交接執行檔的全套驗收。
2. 完成跨部門調撥提交、排程、到期生效與稽核。現有功能只有唯讀預檢和日檢按作業日判定部門的底層實作。現有單據、照片及簽核的部門不能跟著設備目錄變動。
3. 以隔離測資驗證離線待傳、保養／換油跨期和起重機同月銜接。再跑原表單、調撥新增案例、Windows 啟停、備份還原和舊版升級。
4. 真實廠內網、實體平板／印表機、正式資料對帳都還未做。LINE／LINE WORKS 未啟用，原整合來源在舊儲存庫；不要把測試版直接改成對外服務。
