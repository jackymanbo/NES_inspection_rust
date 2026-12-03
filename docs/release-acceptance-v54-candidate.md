# Windows v54 候選：舊單授權依紀錄部門

- 候選執行檔 SHA-256：`596c579dc6d68c994240c8118cee8a23eb1af438b8d2161308fe6f81fcb84276`。
- 套件與原始證據：`local-server/target/windows-test-v54-candidate-a582908ce88b46a5bf20bb45ab91b0d4/`。SQLite 沿用 schema 30；尚不取代 v53 交付包。
- 指定套件回歸 5/5（退出碼 0），見 `acceptance/targeted/summary.json`：歷史部門、日檢流程、設備及表單管理、保養、專項權限。Rust 測試 13/13 通過。

- 首次整套 **22/23**（退出碼 1）。`acceptance/full-run/access-groups.log` 顯示 Chrome 在登入前等 `/cadre-checklist.css`，導覽 30 秒後逾時；權限斷言未執行，不能歸為權限回歸通過。
- 同一執行檔單跑 `access-groups` 退出碼 0。新啟用每套 `smoke.py` 的獨立 Chrome NetLog 與 Rust `[test-http]`，`acceptance/access-groups-netlog/` 可查該次原始證據。用 `tools/inspect-shell-netlog.py` 核對，四次 `/cadre-checklist.css` 請求都有 Chrome 收到回應及 Rust `status=200 write=true`。這次沒重現首次逾時，不能把兩次結果合併成整套通過。

## 模擬調撥後的實測範圍

測試先透過 v54 HTTP API 建立日檢與保養，再只在隔離 SQLite 測試庫改動設備的現屬部門。v53 可重現原部門從工作區查不到日檢；v54 原部門可以查舊單、讀舊作答照片及以舊單 ID 取參考照片、簽核日檢、更新舊保養單，新部門則被拒絕。追加案例確認新部門可以新建日檢及保養，兩邊工作區只列各自的單據。管理員照片 ZIP 的部門彙整亦改讀日檢、保養紀錄的部門；此測試不代表已驗證調撥後所有 ZIP 組合。

在 `equipment-inspection/local-server` 重跑：

```powershell
python test-historical-department.py `
  target/windows-test-v53/inspection-local.exe  # 預期在移動設備後失敗
python test-historical-department.py `
  target/windows-test-v54-candidate-a582908ce88b46a5bf20bb45ab91b0d4/inspection-local.exe
```

沒有實作設備調撥命令或畫面。照常禁止用一般編輯與設備匯入改變既有設備部門；模擬資料只驗後端的歷史隔離，不代表原部門已能在畫面找到已調撥設備，也不涵蓋生效日、跨期、補登、離線重送或起重機月表規則。
