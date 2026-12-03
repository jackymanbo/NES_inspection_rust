# 設備點檢系統：Windows 本機測試版

這是獨立的測試服務，不讀正式帳號、不執行舊 SQL、不呼叫 Supabase。使用原本的 HTML 樣式、翻譯及點檢畫面，只載入本階段用得到的腳本。預設資料包含一台測試風機與一張單題表單。後端支援多設備、多題及歷史題目快照；同一設備每個台北日期及班別只允許一筆尚未退回的送審紀錄。支援連線儲存草稿、退回後修正另送、同一請求重試回執。這不是完整系統。可操作項目與測試界線見[移轉矩陣](../docs/migration-matrix.md)。

## 在本機執行

需要 Windows、Rust stable MSVC 工具鏈與 Visual C++ Build Tools。在本目錄執行 `./start.ps1`。首次執行會提示設定 `operator`（現場）和 `supervisor`（主管）兩個測試帳號的密碼。若首次輸入不合規而初始化失敗，使用 `./start.ps1 -Seed` 重試；不會覆寫已建立的帳號。

開啟 `http://127.0.0.1:8787`。用 operator 登入、輸入點檢人姓名、對 TEST-01 填答並附照片、送出；登出後以 supervisor 登入，在簽核頁核准。按 Ctrl+C 停止服務，再啟動並重新登入，從歷史紀錄打開照片。服務只監聽本機，不要把這個測試程式直接開放至內網或公網。

SQLite 預設位於 `local-test-data/inspection-test.sqlite3`，照片在 `local-test-data/photos/`，兩者都不納入 Git。如需另一組獨立測試資料，可在啟動前將 `NES_TEST_DATA` 指向新的空目錄；`NES_TEST_PORT` 可改埠號。執行檔內附前端資源。修改 HTML、JavaScript 或 CSS 後，需重新建置 Rust 執行檔。

## 建置可攜式 Windows 測試包

在本目錄執行 `./package.ps1 -Destination C:\Path\NES-Local-Test`。目標目錄必須不存在，避免覆寫既有測試包或資料。輸出包含執行檔、獨立啟動腳本與 Windows 說明；操作方式見 [Windows 本機測試包](WINDOWS.md)。

## 重跑驗收

先 `cargo +stable-x86_64-pc-windows-msvc build --locked`。在裝有 Playwright 的 Python 環境執行 `python smoke.py`（需本機 Chrome）。測試會建立臨時帳號、目錄與埠號，啟停自己的 Rust 程序；不使用日常測試資料夾。日常點檢主路徑會拒絕與檢查外部網路請求。也可單獨重跑：

- `python smoke.py --daily-workflow`：日檢補登、逐筆與合格批次簽核、答案快照和離線衝突，以及管理員多天正常填報和遺失回應後重試。
- `python smoke.py --catalog`：原設備登錄、表單指派與改版、私有參考照片、照片與歷史紀錄權限、原日常／保養 XLSX 預覽及整批回滾。測試會刻意觸發照片資料庫寫入錯誤，驗證檔案清理。
- `python smoke.py --maintenance`：原年度預防保養、批次、換油、離線衝突及 Chrome PDF。
- `python smoke.py --scrap`：用真實活頁簿驗證廢料及報價的匯入、匯出、單價、淨重、申請單樣式與離線。設定 `NES_SMOKE_EXE` 可對獨立封裝的執行檔重跑。
- `python smoke.py --crane`：原版起重機日檢、月檢、權限、批次、參考照片、PDF 和離線草稿。此測試會刻意觸發一次照片中繼資料錯誤，確認失敗後不留檔。
- `python smoke.py --fire-batch`：原版消防正常批次、異常排除及離線補傳。
- `python smoke.py --environment`：原環境介面的合成版面、配置圖、跨月週進度、PDF、離線批次核准和草稿衝突。
- `python smoke.py --environment-api`：使用獨立測試帳號驗證環境配置圖端點、歷史讀圖、部門隔離及失敗清理。這個指令不測環境操作畫面。

## 尚未涵蓋

首次離線登入、未按儲存的輸入、正式資料移轉、LINE WORKS、內網 HTTPS 與實體列印不在目前的驗收結果內。各表單的離線、授權與移轉進度見[專項表單清單](../docs/migration-specialty.md)。

## 日檢離線測試

先連線登入並開啟設備看板，等瀏覽器完成離線頁面快取。斷線時按「儲存草稿」或「送出」，畫面顯示「待補傳：僅存此裝置」後才可關頁。不能只填內容不儲存。重新連線將自動補傳，也可按「立即補傳」。需人工確認時展開該筆查看原作答及照片；瀏覽器資料若被清除、使用無痕模式或換到另一個裝置，未送達的內容不會跟著移轉。測試版未開放內網，也未以實體平板驗收。

## 磅秤離線與列印測試

連線開過的月份可離線編輯。按「儲存」並見到待補傳提示後才可關頁；同一裝置重新開啟該月份可讀回待傳內容。恢復連線自動補傳；若別人已修改同月，裝置保留未送達內容供核對，不蓋掉主機版本。原表單列印會隱藏待補傳清單，已在桌面 Chrome 產生 PDF，未做實體列印驗收。

## Windows Release acceptance

Run `verify-release.py` from a Python environment with Playwright and desktop Chrome. Pass the independent package executable and a new evidence directory. Keep the packaged `start-local.ps1` next to the executable: the `windows-launcher` suite runs it from another working directory, verifies the requested port and data directory, and checks that first-run accounts survive a restart without more prompts. The runner executes all browser and migration suites against temporary data, records native exit codes and keeps separate raw logs. The `packaged-shell` suite checks each offline asset over local HTTP. The baseline runs with external browser HTTP(S) blocked and the packaged loopback service reachable. `summary.json` records the executable and each suite script by SHA-256 and does not treat a targeted run as a full pass. Repeat `--only SUITE` for a focused rerun, in a separate new directory.

```powershell
python -u .\verify-release.py C:\Test\Package\inspection-local.exe C:\Test\Acceptance-Evidence
```

### Check browser workflows without external HTTP(S)

Set `NES_SMOKE_EXE` to the Windows package executable. Run `test-browser-loopback-only.py` with the same scenario flags as `smoke.py`. With no flag, it runs the baseline. Before each scenario, the wrapper confirms that both HTTP and HTTPS requests to an external test origin fail through a closed proxy. The packaged service on `127.0.0.1` remains reachable. The test changes neither Windows networking nor the Rust process's network permissions.

```powershell
$env:NES_SMOKE_EXE = 'C:\Test\Package\inspection-local.exe'
python -u .\test-browser-loopback-only.py
python -u .\test-browser-loopback-only.py --fire-attachment-offline
```
